//! The folder of an installation. It is only created when the installation starts, and does not
//! stay when nothing was installed in it.
use crate::{game_installation::prefix_executables, installation_layout, installation_targets};
use std::{
    collections::BTreeSet,
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    Missing,
    Empty,
    InUse,
}

/// What an installer leaves in a prefix. A game can be on another disk, with only its record here.
#[derive(Default)]
struct Programs {
    executables: BTreeSet<PathBuf>,
    records: BTreeSet<String>,
}

pub struct Destination {
    directory: PathBuf,
    before: Before,
    identity: (u64, u64),
    /// What the runner itself put in the prefix, known only once the installer starts.
    runner: Option<Programs>,
}

impl Destination {
    /// Creates `directory`, or takes it as it is.
    pub fn prepare(directory: &Path) -> Result<Self, String> {
        let before = match fs::symlink_metadata(directory) {
            Err(_) => Before::Missing,
            Ok(data) if data.is_dir() && is_empty(directory) => Before::Empty,
            Ok(_) => Before::InUse,
        };
        installation_layout::claim(directory)?;
        let identity = identity(directory).ok_or("Não foi possível preparar o destino.")?;
        Ok(Self { directory: directory.into(), before, identity, runner: None })
    }

    /// The runner has prepared the prefix, and what comes next is of the installer.
    pub fn installer_starts(&mut self) -> BTreeSet<PathBuf> {
        let programs = self.programs();
        let executables = programs.executables.clone();
        self.runner = Some(programs);
        executables
    }

    /// The folder had nothing before, and still has nothing of an installer.
    pub fn unused(&self) -> bool {
        self.before != Before::InUse
            && self.runner.as_ref().is_none_or(|runner| {
                let now = self.programs();
                now.executables.is_subset(&runner.executables)
                    && now.records.is_subset(&runner.records)
            })
    }

    /// An installation that failed without installing anything leaves the disk as it was.
    pub fn conclude<T>(self, result: Result<T, String>) -> Result<T, String> {
        if result.is_err()
            && self.unused()
            && identity(&self.directory) == Some(self.identity)
            && installation_layout::owned(&self.directory)
        {
            let _ = fs::remove_dir_all(&self.directory);
            if self.before == Before::Empty {
                let _ = fs::create_dir(&self.directory);
            }
        }
        result
    }

    fn programs(&self) -> Programs {
        let prefix = installation_layout::prefix_for(&self.directory);
        let mut executables = prefix_executables(&prefix);
        if prefix != self.directory {
            executables.extend(prefix_executables(&self.directory));
        }
        Programs { executables, records: installation_targets::uninstallers(&prefix) }
    }
}

pub(crate) fn is_empty(directory: &Path) -> bool {
    fs::read_dir(directory).is_ok_and(|mut entries| entries.next().is_none())
}

/// The same path can become another folder while an installer runs.
fn identity(directory: &Path) -> Option<(u64, u64)> {
    let data = fs::symlink_metadata(directory).ok()?;
    data.is_dir().then(|| (data.dev(), data.ino()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failed(destination: Destination) {
        assert!(destination.conclude::<()>(Err("failed".into())).is_err());
    }

    #[test]
    fn only_a_folder_without_anything_goes_away() {
        let root = std::env::temp_dir().join(format!("peligames-destination-{}", uuid::Uuid::new_v4()));
        let game = root.join("Game");
        failed(Destination::prepare(&game).unwrap());
        assert!(!game.exists());

        fs::create_dir(&game).unwrap();
        failed(Destination::prepare(&game).unwrap());
        assert!(is_empty(&game));

        // The programs of the runner are not of a game.
        let program = |name: &str| {
            let folder = installation_layout::prefix_for(&game).join("drive_c/Programs");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(name), "MZ").unwrap();
        };
        let mut destination = Destination::prepare(&game).unwrap();
        program("runner.exe");
        destination.installer_starts();
        assert!(destination.unused());
        // The game was installed on another disk.
        let registry = installation_layout::prefix_for(&game).join("system.reg");
        let record = "[Software\\\\Microsoft\\\\Windows\\\\CurrentVersion\\\\Uninstall\\\\Game] 17\n";
        fs::write(&registry, record).unwrap();
        assert!(!destination.unused());
        fs::remove_file(registry).unwrap();
        program("game.exe");
        failed(destination);
        assert!(!is_empty(&game));

        // What was there before is never removed.
        failed(Destination::prepare(&game).unwrap());
        assert!(!is_empty(&game));
        fs::remove_dir_all(root).unwrap();
    }
}
