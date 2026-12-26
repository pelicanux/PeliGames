//! Convert the backend's installation output into the launch profile it requires.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub(super) fn bits(executable: &Path) -> Option<&'static str> {
    let mut file = File::open(executable).ok()?;
    let mut dos = [0; 64];
    file.read_exact(&mut dos).ok()?;
    if &dos[..2] != b"MZ" {
        return None;
    }
    let offset = u32::from_le_bytes(dos[60..64].try_into().ok()?);
    file.seek(SeekFrom::Start(offset.into())).ok()?;
    let mut pe = [0; 6];
    file.read_exact(&mut pe).ok()?;
    match &pe {
        b"PE\0\0\x4c\x01" => Some("32"),
        b"PE\0\0\x64\x86" => Some("64"),
        _ => None,
    }
}

pub(super) fn options(output: &str, route: &str) -> String {
    let mut lines = output.lines().map(str::trim);
    let alternative = lines.find(|line| {
        line.starts_with("To use CC_SILVER_AARDWOLD_INT4_MIXED in game, use this line instead (")
    });
    if alternative.is_some() {
        if let Some(line) = lines.next().filter(|line| {
            line.ends_with("%command%")
                && line
                    .split_whitespace()
                    .any(|part| part.starts_with("VK_INSTANCE_LAYERS="))
                && line.contains("VK_LAYER_DLSSNR_int4")
        }) {
            return line.into();
        }
    }
    if let Some(line) = output.lines().find_map(|line| {
        line.trim()
            .strip_prefix("Steam launch options:")
            .map(str::trim)
            .filter(|line| line.ends_with("%command%"))
    }) {
        return line.into();
    }
    let overrides = match route {
        "vulkan" | "dx9" => "winevulkan=n,b;vulkan-1=n,b",
        _ => "dxgi=n,b",
    };
    format!("WINEDLLOVERRIDES=\"{overrides}\" %command%")
}
