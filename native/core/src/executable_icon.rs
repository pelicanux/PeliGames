//! Read PE icon resources without executing Windows code or loading entire EXEs.
use crate::pe_resources::{ICON, ICON_GROUP, Pe, invalid, u16_at, u32_at};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Cursor, Write},
    path::{Path, PathBuf},
};
fn decode_icon(group: &[u8], data: &[u8]) -> io::Result<ico::IconImage> {
    // Reject oversized compressed-image/DIB headers before decoder allocation.
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        let dimensions = data.get(16..24).ok_or_else(invalid)?;
        let width = u32::from_be_bytes(dimensions[..4].try_into().unwrap());
        let height = u32::from_be_bytes(dimensions[4..].try_into().unwrap());
        if width == 0 || height == 0 || width > 256 || height > 256 {
            return Err(invalid());
        }
    } else {
        let width = u32_at(data, 4)?;
        let height = u32_at(data, 8)?;
        if width == 0 || height == 0 || width > 256 || height > 512 {
            return Err(invalid());
        }
    }
    // Convert one GRPICONDIRENTRY + RT_ICON to a standard single-image ICO.
    let mut bytes = vec![0, 0, 1, 0, 1, 0];
    bytes.extend_from_slice(&group[..8]);
    bytes.extend_from_slice(&(data.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&22u32.to_le_bytes());
    bytes.extend_from_slice(data);
    let directory = ico::IconDir::read(Cursor::new(bytes))?;
    directory.entries().first().ok_or_else(invalid)?.decode()
}
/// Returns the main icon of a Windows executable as PNG bytes.
pub fn extract_png(executable: &Path) -> io::Result<Vec<u8>> {
    let mut pe = Pe::open(executable)?;
    let groups = pe.entries_of(ICON_GROUP)?;
    let icons = pe.entries_of(ICON)?;
    let mut attempts = 0;
    // Use the first usable icon group, the application's main icon. Keep its
    // largest decodable variant rather than unrelated toolbar icons.
    for (_, group_dir) in groups.into_iter().take(32) {
        if group_dir & 0x80000000 == 0 {
            continue;
        }
        let languages = match pe.directory(group_dir & 0x7fffffff) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for (language, group_data) in languages.into_iter().take(16) {
            let group = match pe.data(group_data) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if group.len() < 6 {
                continue;
            }
            if u16_at(&group, 0)? != 0 || u16_at(&group, 2)? != 1 {
                continue;
            }
            let count = usize::from(u16_at(&group, 4)?);
            if count == 0 || count > 256 || group.len() < 6 + count * 14 {
                continue;
            }
            let mut items: Vec<_> = group[6..6 + count * 14].chunks_exact(14).collect();
            items.sort_by_key(|item| {
                std::cmp::Reverse((
                    (if item[0] == 0 {
                        256
                    } else {
                        u32::from(item[0])
                    }) * (if item[1] == 0 {
                        256
                    } else {
                        u32::from(item[1])
                    }),
                    u16::from_le_bytes([item[6], item[7]]),
                ))
            });
            for item in items {
                let id = u32::from(u16_at(item, 12)?);
                let Some((_, icon_dir)) = icons
                    .iter()
                    .find(|(key, offset)| *key == id && offset & 0x80000000 != 0)
                else {
                    continue;
                };
                let mut variants = match pe.directory(icon_dir & 0x7fffffff) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                variants.sort_by_key(|(lang, _)| *lang != language);
                for (_, offset) in variants.into_iter().take(16) {
                    attempts += 1;
                    if attempts > 128 {
                        return Err(invalid());
                    }
                    let data = match pe.data(offset) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    let image = match decode_icon(item, &data) {
                        Ok(v) => v,
                        Err(_) => continue,
                    };
                    if image.width() > 256 || image.height() > 256 {
                        continue;
                    }
                    let mut png = Vec::new();
                    {
                        let mut encoder =
                            png::Encoder::new(&mut png, image.width(), image.height());
                        encoder.set_color(png::ColorType::Rgba);
                        encoder.set_depth(png::BitDepth::Eight);
                        encoder
                            .write_header()?
                            .write_image_data(image.rgba_data())?;
                    }
                    return Ok(png);
                }
            }
        }
    }
    Err(invalid())
}

/// Icon given to executables without a readable icon resource.
const FALLBACK_ICON: &[u8] = include_bytes!("../../app/assets/shell/peligames.svg");

fn cache_icon(directory: &Path, bytes: &[u8], extension: &str, label: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(directory)?;
    let identity = format!("{:x}", Sha256::digest(bytes));
    let target = crate::paths::names::allocate(directory, label, &identity)
        .map_err(io::Error::other)?
        .with_extension(extension);
    let temp = directory.join(format!("executable-icon-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        fs::rename(&temp, &target)?;
        Ok(target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

/// Stores the icon shown by a desktop shortcut of `executable` in `directory`.
/// An executable without a readable icon gets the PeliGames logo.
pub fn shortcut_icon_at(executable: &Path, directory: &Path) -> io::Result<PathBuf> {
    match extract_png(executable) {
        Ok(png) => cache_icon(
            directory,
            &png,
            "png",
            executable
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or("executable-icon"),
        ),
        Err(_) => cache_icon(directory, FALLBACK_ICON, "svg", "peligames-icon"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pe_resources::fixture::{data_entry, directory, program};

    const PIXELS: [u8; 16] = [
        255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 0, 128,
    ];

    fn png_2x2() -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, 2, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&PIXELS)
                .unwrap();
        }
        bytes
    }

    /// A PE32 file whose only section is a resource tree with one icon group.
    fn executable_with_icon(icon: &[u8]) -> Vec<u8> {
        const SUBDIRECTORY: u32 = 0x80000000;
        let mut resources = Vec::new();
        resources.extend(directory(&[
            (3, SUBDIRECTORY | 32),
            (14, SUBDIRECTORY | 56),
        ]));
        resources.extend(directory(&[(1, SUBDIRECTORY | 80)]));
        resources.extend(directory(&[(1, SUBDIRECTORY | 104)]));
        resources.extend(directory(&[(1033, 128)]));
        resources.extend(directory(&[(1033, 144)]));
        resources.extend(data_entry(180, icon.len()));
        resources.extend(data_entry(160, 20));
        // GRPICONDIR with one 2x2, 32-bit entry that points at icon id 1.
        resources.extend_from_slice(&[0, 0, 1, 0, 1, 0, 2, 2, 0, 0, 1, 0, 32, 0]);
        resources.extend_from_slice(&(icon.len() as u32).to_le_bytes());
        resources.extend_from_slice(&1u16.to_le_bytes());
        assert_eq!(resources.len(), 180);
        resources.extend_from_slice(icon);

        program(&resources)
    }

    fn workspace(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "peligames-executable-icon-{label}-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn main_icon_of_an_executable_is_extracted_as_png() {
        let root = workspace("extract");
        let executable = root.join("Game.exe");
        fs::write(&executable, executable_with_icon(&png_2x2())).unwrap();

        let png = extract_png(&executable).unwrap();
        let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((frame.width, frame.height), (2, 2));
        assert_eq!(&pixels[..frame.buffer_size()], &PIXELS);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn shortcut_icon_is_stored_once_under_the_executable_name() {
        let root = workspace("shortcut");
        let executable = root.join("Game.exe");
        fs::write(&executable, executable_with_icon(&png_2x2())).unwrap();
        let icons = root.join("icons/executables");

        let icon = shortcut_icon_at(&executable, &icons).unwrap();
        assert_eq!(icon.parent(), Some(icons.as_path()));
        assert_eq!(icon.file_name().and_then(|v| v.to_str()), Some("game.png"));
        assert_eq!(fs::read(&icon).unwrap(), extract_png(&executable).unwrap());
        assert_eq!(shortcut_icon_at(&executable, &icons).unwrap(), icon);
        let leftovers = fs::read_dir(&icons)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "tmp"))
            .count();
        assert_eq!(leftovers, 0);

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn executable_without_icon_gets_the_peligames_logo() {
        let root = workspace("fallback");
        let icons = root.join("icons");
        for (name, bytes) in [
            ("native-game", b"\x7fELF not a windows program".to_vec()),
            ("Broken.exe", executable_with_icon(b"not an image")),
        ] {
            let executable = root.join(name);
            fs::write(&executable, bytes).unwrap();
            let icon = shortcut_icon_at(&executable, &icons).unwrap();
            assert_eq!(icon.extension().and_then(|v| v.to_str()), Some("svg"));
            assert_eq!(fs::read(&icon).unwrap(), FALLBACK_ICON);
        }
        assert!(shortcut_icon_at(&root.join("missing.exe"), &icons).is_ok());

        fs::remove_dir_all(root).unwrap();
    }
}
