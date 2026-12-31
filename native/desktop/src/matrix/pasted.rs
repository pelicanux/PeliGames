//! Pictures of the clipboard, which become files to be sent as any other.
use crate::DesktopServices;
use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    time::Duration,
};

/// Long enough for what is being written to be sent.
const KEPT: Duration = Duration::from_secs(2 * 24 * 60 * 60);

impl DesktopServices {
    pub fn keep_pasted_picture(&self, bytes: &[u8], extension: &str) -> Result<PathBuf, String> {
        let folder =
            peligames_core::paths::layout::join(self.root(), "cache/community/pasted");
        forget_old(&folder, KEPT);
        keep(&folder, bytes, extension).map_err(|error| error.to_string())
    }
}

fn keep(folder: &Path, bytes: &[u8], extension: &str) -> std::io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let mut number = 1;
    loop {
        let path = folder.join(format!("imagem-colada-{number}.{extension}"));
        match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => return file.write_all(bytes).map(|()| path),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
        }
    }
}

fn forget_old(folder: &Path, kept: Duration) {
    for file in fs::read_dir(folder).into_iter().flatten().flatten() {
        let changed = file.metadata().and_then(|data| data.modified()).ok();
        if changed.and_then(|at| at.elapsed().ok()).is_some_and(|age| age >= kept) {
            let _ = fs::remove_file(file.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_picture_has_its_file_until_it_is_old() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("pasted");
        let first = keep(&folder, b"one", "png").unwrap();
        let second = keep(&folder, b"two", "png").unwrap();
        assert_ne!(first, second);
        assert_eq!((fs::read(&first).unwrap(), fs::read(&second).unwrap()), (b"one".into(), b"two".into()));
        forget_old(&folder, KEPT);
        assert!(first.exists());
        forget_old(&folder, Duration::ZERO);
        assert!(!first.exists() && !second.exists());
    }
}
