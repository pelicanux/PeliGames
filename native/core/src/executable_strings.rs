//! The texts that a Windows program carries about itself (`VS_VERSIONINFO`).
use crate::pe_resources::{Pe, VERSION};
use std::path::Path;

/// `wLength`, `wValueLength` and `wType`, before the name of each text.
const HEADER: usize = 3;
/// A longer text is not a name.
const LONGEST: usize = 256;

pub(crate) struct Strings(Vec<u16>);

impl Strings {
    pub fn read(executable: &Path) -> Option<Self> {
        let block = Pe::open(executable)
            .and_then(|mut pe| pe.first_of(VERSION))
            .ok()?;
        let words = block
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]));
        Some(Self(words.collect()))
    }

    pub fn get(&self, name: &str) -> Option<String> {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        let at = self.0.windows(name.len()).position(|words| words == name)?;
        let length = usize::from(*self.0.get(at.checked_sub(HEADER)? + 1)?);
        // The value begins at a multiple of four bytes.
        let start = (at + name.len()).next_multiple_of(2);
        let value = self.0.get(start..)?;
        let value = &value[..length.min(LONGEST).min(value.len())];
        let end = value
            .iter()
            .position(|word| *word == 0)
            .unwrap_or(value.len());
        let text = String::from_utf16_lossy(&value[..end]).trim().to_owned();
        (!text.is_empty()).then_some(text)
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    use crate::pe_resources::{VERSION, fixture::*};

    /// A program that tells these texts about itself.
    pub fn program_with(texts: &[(&str, &str)]) -> Vec<u8> {
        let mut block: Vec<u16> = vec![0; 20];
        for (name, value) in texts {
            block.extend([0, value.encode_utf16().count() as u16 + 1, 1]);
            for text in [name, value] {
                block.extend(text.encode_utf16().chain([0]));
                block.resize(block.len().next_multiple_of(2), 0);
            }
        }
        let block: Vec<u8> = block.into_iter().flat_map(u16::to_le_bytes).collect();
        const SUBDIRECTORY: u32 = 0x80000000;
        let mut resources = directory(&[(VERSION, SUBDIRECTORY | 24)]);
        resources.extend(directory(&[(1, SUBDIRECTORY | 48)]));
        resources.extend(directory(&[(1033, 72)]));
        resources.extend(data_entry(88, block.len()));
        resources.extend(block);
        program(&resources)
    }
}
