//! Steam installation roots shared by both hosts.
use std::path::{Path, PathBuf};
pub fn roots(home: &Path, flatpak: bool) -> Vec<PathBuf> {
    let paths: &[&str] = if flatpak {
        &[
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
            ".var/app/com.valvesoftware.Steam/data/Steam",
        ]
    } else {
        &[".local/share/Steam", ".steam/steam", ".steam/root"]
    };
    paths.iter().map(|p| home.join(p)).collect()
}
