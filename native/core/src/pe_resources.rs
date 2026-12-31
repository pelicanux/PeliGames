//! Reads the resources of a Windows program without running it or loading it whole.
//! Format reference: Microsoft PE/COFF resource directory specification.
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};
const MAX_READ: usize = 32 * 1024 * 1024;
const MAX_DATA: usize = 4 * 1024 * 1024;
pub(crate) const ICON: u32 = 3;
pub(crate) const ICON_GROUP: u32 = 14;
pub(crate) const VERSION: u32 = 16;
const SUBDIRECTORY: u32 = 0x80000000;

pub(crate) fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid PE resource")
}
pub(crate) fn u16_at(b: &[u8], o: usize) -> io::Result<u16> {
    Ok(u16::from_le_bytes(
        b.get(o..o.checked_add(2).ok_or_else(invalid)?)
            .ok_or_else(invalid)?
            .try_into()
            .unwrap(),
    ))
}
pub(crate) fn u32_at(b: &[u8], o: usize) -> io::Result<u32> {
    Ok(u32::from_le_bytes(
        b.get(o..o.checked_add(4).ok_or_else(invalid)?)
            .ok_or_else(invalid)?
            .try_into()
            .unwrap(),
    ))
}
struct Section {
    rva: u32,
    size: u32,
    offset: u32,
}
pub(crate) struct Pe {
    file: fs::File,
    len: u64,
    budget: usize,
    sections: Vec<Section>,
    resource_rva: u32,
    resource_size: u32,
}
impl Pe {
    fn read(&mut self, offset: u64, size: usize) -> io::Result<Vec<u8>> {
        if size > self.budget || offset.checked_add(size as u64).ok_or_else(invalid)? > self.len {
            return Err(invalid());
        }
        self.budget -= size;
        self.file.seek(SeekFrom::Start(offset))?;
        let mut bytes = vec![0; size];
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    fn rva(&mut self, rva: u32, size: usize) -> io::Result<Vec<u8>> {
        let offset = self
            .sections
            .iter()
            .find_map(|section| {
                let delta = rva.checked_sub(section.rva)?;
                if u64::from(delta) + size as u64 > u64::from(section.size) {
                    return None;
                }
                Some(u64::from(section.offset) + u64::from(delta))
            })
            .ok_or_else(invalid)?;
        self.read(offset, size)
    }
    fn resource(&mut self, offset: u32, size: usize) -> io::Result<Vec<u8>> {
        if u64::from(offset) + size as u64 > u64::from(self.resource_size) {
            return Err(invalid());
        }
        self.rva(
            self.resource_rva.checked_add(offset).ok_or_else(invalid)?,
            size,
        )
    }
    pub(crate) fn directory(&mut self, offset: u32) -> io::Result<Vec<(u32, u32)>> {
        let header = self.resource(offset, 16)?;
        let count = usize::from(u16_at(&header, 12)?) + usize::from(u16_at(&header, 14)?);
        if count > 4096 {
            return Err(invalid());
        }
        let bytes = self.resource(offset.checked_add(16).ok_or_else(invalid)?, count * 8)?;
        (0..count)
            .map(|n| Ok((u32_at(&bytes, n * 8)?, u32_at(&bytes, n * 8 + 4)?)))
            .collect()
    }
    /// The resources of one kind, by their id. Each one leads to its languages.
    pub(crate) fn entries_of(&mut self, kind: u32) -> io::Result<Vec<(u32, u32)>> {
        let kinds = self.directory(0)?;
        let found = kinds
            .into_iter()
            .find(|(id, offset)| *id == kind && offset & SUBDIRECTORY != 0);
        self.directory(found.ok_or_else(invalid)?.1 & !SUBDIRECTORY)
    }
    /// The first resource of one kind, in its first language.
    pub(crate) fn first_of(&mut self, kind: u32) -> io::Result<Vec<u8>> {
        let (_, languages) = *self.entries_of(kind)?.first().ok_or_else(invalid)?;
        let (_, data) = *self
            .directory(languages & !SUBDIRECTORY)?
            .first()
            .ok_or_else(invalid)?;
        self.data(data)
    }
    pub(crate) fn data(&mut self, offset: u32) -> io::Result<Vec<u8>> {
        if offset & SUBDIRECTORY != 0 {
            return Err(invalid());
        }
        let bytes = self.resource(offset, 16)?;
        let size = u32_at(&bytes, 4)? as usize;
        if size == 0 || size > MAX_DATA {
            return Err(invalid());
        }
        self.rva(u32_at(&bytes, 0)?, size)
    }
    pub(crate) fn open(path: &Path) -> io::Result<Self> {
        let file = fs::File::open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(invalid());
        }
        let mut pe = Self {
            file,
            len: metadata.len(),
            budget: MAX_READ,
            sections: vec![],
            resource_rva: 0,
            resource_size: 0,
        };
        let dos = pe.read(0, 64)?;
        if &dos[..2] != b"MZ" {
            return Err(invalid());
        }
        let position = u64::from(u32_at(&dos, 60)?);
        let header = pe.read(position, 24)?;
        if &header[..4] != b"PE\0\0" {
            return Err(invalid());
        }
        let count = usize::from(u16_at(&header, 6)?);
        let optional_size = usize::from(u16_at(&header, 20)?);
        if count == 0 || count > 96 || optional_size > 4096 {
            return Err(invalid());
        }
        let optional = pe.read(position + 24, optional_size)?;
        let directories = match u16_at(&optional, 0)? {
            0x10b => 96,
            0x20b => 112,
            _ => return Err(invalid()),
        };
        if u32_at(&optional, directories - 4)? < 3 {
            return Err(invalid());
        }
        pe.resource_rva = u32_at(&optional, directories + 16)?;
        pe.resource_size = u32_at(&optional, directories + 20)?;
        if pe.resource_rva == 0 || pe.resource_size < 16 {
            return Err(invalid());
        }
        let sections = pe.read(position + 24 + optional_size as u64, count * 40)?;
        for section in sections.chunks_exact(40) {
            pe.sections.push(Section {
                rva: u32_at(section, 12)?,
                size: u32_at(section, 16)?,
                offset: u32_at(section, 20)?,
            });
        }
        Ok(pe)
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    const RESOURCE_RVA: u32 = 0x1000;
    const RESOURCE_OFFSET: usize = 0x200;

    /// A PE32 file whose only section is `resources`.
    pub fn program(resources: &[u8]) -> Vec<u8> {
        let mut file = vec![0; RESOURCE_OFFSET];
        file[..2].copy_from_slice(b"MZ");
        file[60..64].copy_from_slice(&64u32.to_le_bytes());
        file[64..68].copy_from_slice(b"PE\0\0");
        file[70..72].copy_from_slice(&1u16.to_le_bytes());
        file[84..86].copy_from_slice(&224u16.to_le_bytes());
        let optional = 88;
        file[optional..optional + 2].copy_from_slice(&0x10bu16.to_le_bytes());
        file[optional + 92..optional + 96].copy_from_slice(&16u32.to_le_bytes());
        file[optional + 112..optional + 116].copy_from_slice(&RESOURCE_RVA.to_le_bytes());
        file[optional + 116..optional + 120]
            .copy_from_slice(&(resources.len() as u32).to_le_bytes());
        let section = optional + 224;
        file[section + 12..section + 16].copy_from_slice(&RESOURCE_RVA.to_le_bytes());
        file[section + 16..section + 20].copy_from_slice(&(resources.len() as u32).to_le_bytes());
        file[section + 20..section + 24].copy_from_slice(&(RESOURCE_OFFSET as u32).to_le_bytes());
        file.extend_from_slice(resources);
        file
    }

    pub fn directory(entries: &[(u32, u32)]) -> Vec<u8> {
        let mut bytes = vec![0; 16];
        bytes[14..16].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        for (id, offset) in entries {
            bytes.extend_from_slice(&id.to_le_bytes());
            bytes.extend_from_slice(&offset.to_le_bytes());
        }
        bytes
    }

    pub fn data_entry(offset: u32, size: usize) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(RESOURCE_RVA + offset).to_le_bytes());
        bytes.extend_from_slice(&(size as u32).to_le_bytes());
        bytes.extend_from_slice(&[0; 8]);
        bytes
    }
}
