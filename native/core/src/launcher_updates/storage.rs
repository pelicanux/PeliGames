//! Folder of the downloaded packages. Errors carry the path after the code shown by the window.
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

pub(super) const PARTIAL: &str = ".part";

pub(super) fn io_error(operation: &str, path: &Path, error: io::Error) -> String {
    format!("download|{operation}: {}: {error}", path.display())
}

/// Whether the folder exists. A link or a file in its place is refused.
fn regular_directory(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Not a regular directory",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn prepare(folder: &Path) -> Result<(), String> {
    match regular_directory(folder) {
        Ok(true) => Ok(()),
        Ok(false) => {
            fs::create_dir_all(folder).map_err(|error| io_error("create directory", folder, error))
        }
        Err(error) => Err(io_error("open directory", folder, error)),
    }
}

/// A new private file. One left by an interrupted download is discarded first.
pub(super) fn create_partial(path: &Path) -> Result<File, String> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(io_error("discard file", path, error));
        }
        _ => {}
    }
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|error| io_error("create file", path, error))
}

/// Removes every package once one of them was installed.
pub fn clear(folder: &Path) -> io::Result<()> {
    if regular_directory(folder)? {
        fs::remove_dir_all(folder)?;
    }
    Ok(())
}

/// Removes packages up to the `current` version and interrupted downloads. Other files stay.
pub fn remove_obsolete(folder: &Path, current: &str) -> io::Result<usize> {
    let current = semver::Version::parse(current)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    if !regular_directory(folder)? {
        return Ok(0);
    }
    let mut removed = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let obsolete = name.ends_with(PARTIAL)
            || package_version(&name).is_some_and(|version| version <= current);
        if obsolete {
            fs::remove_file(entry.path())?;
            removed += 1;
        }
    }
    Ok(removed)
}

/// `PeliGames-<version>-<release>.<arch>.rpm`, `PeliGames_<version>_<arch>.deb` or `.AppImage`.
fn package_version(name: &str) -> Option<semver::Version> {
    let suffix = name.strip_prefix("PeliGames")?;
    let version = if name.ends_with(".rpm") {
        suffix.strip_prefix('-')?.split('-').next()
    } else if name.ends_with(".deb") || name.ends_with(".AppImage") {
        suffix.strip_prefix('_')?.split('_').next()
    } else {
        None
    };
    semver::Version::parse(version?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher_updates::test_support::Folder;

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn cleanup_removes_installed_and_interrupted_packages_only() {
        let folder = Folder::new("obsolete");
        for name in [
            "PeliGames-0.5.5-1.x86_64.rpm",
            "PeliGames_0.6.0_amd64.deb",
            "PeliGames_0.6.1_amd64.deb",
            "PeliGames-0.7.0-1.x86_64.rpm",
            "PeliGames-0.7.0-1.x86_64.rpm.part",
            "PeliGames-x86_64.AppImage",
            "notes.txt",
        ] {
            fs::write(folder.join(name), "").unwrap();
        }
        let current = "0.6.0";
        assert_eq!(remove_obsolete(&folder, current).unwrap(), 3);
        assert_eq!(
            names(&folder),
            [
                "PeliGames-0.7.0-1.x86_64.rpm",
                "PeliGames-x86_64.AppImage",
                "PeliGames_0.6.1_amd64.deb",
                "notes.txt",
            ]
        );
        clear(&folder).unwrap();
        assert!(!folder.exists());
        // Nothing was ever downloaded.
        assert_eq!(remove_obsolete(&folder, current).unwrap(), 0);
        clear(&folder).unwrap();
    }

    #[test]
    fn a_linked_folder_is_never_written_or_emptied() {
        let folder = Folder::new("linked");
        let outside = folder.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("PeliGames_0.1.0_amd64.deb"), "keep").unwrap();
        let link = folder.join("updates");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(prepare(&link).unwrap_err().starts_with("download|"));
        assert!(remove_obsolete(&link, "9.0.0").is_err());
        assert!(clear(&link).is_err());
        assert_eq!(names(&outside), ["PeliGames_0.1.0_amd64.deb"]);
    }
}
