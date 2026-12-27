//! Commands for people who write add-ons. The launcher and the services do not use them.
pub mod build;
pub mod check;
mod locate;
pub mod new;
mod notices;

use peligames_addon_kit::Result;
use std::{fs, path::PathBuf};

/// The page of the add-on in the Hub, at the root of the package.
const STORE_PAGE: &str = "store.json";

pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Temporary directory removed when the command ends.
struct Scratch(PathBuf);
impl Scratch {
    fn new(purpose: &str) -> Result<Self> {
        let parent = std::env::temp_dir()
            .canonicalize()
            .map_err(|e| format!("Temporary directory: {e}"))?;
        for number in 1..=1000 {
            let path = parent.join(format!(
                "peligames-addon-{purpose}-{}-{number}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
        Err("Too many temporary directories left by earlier runs".into())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
