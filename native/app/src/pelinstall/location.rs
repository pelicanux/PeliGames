//! useInstallationLocation: the chosen folder and the ones reserved for this window.
use peligames_desktop::pelinstall::game_folder_name;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Default,
    Custom,
}

#[derive(Default)]
pub(super) struct Location {
    /// Created empty by this window, and released unless an installation fills them.
    reservations: BTreeSet<PathBuf>,
    /// The default folder and the game folder name it was reserved for.
    reserved: Option<(String, PathBuf)>,
    custom: Option<String>,
    place: Option<Place>,
    /// Discards a reservation that finishes after another choice.
    revision: u64,
}

/// Folders that no longer belong to the choice.
pub(super) type Release = Vec<PathBuf>;

impl Location {
    pub fn place(&self) -> Option<Place> {
        self.place
    }

    /// The folder to install in. A default folder reserved for another name does not count.
    pub fn directory(&self, name: &str) -> Option<String> {
        match (self.place?, &self.custom, &self.reserved) {
            (_, Some(custom), _) => Some(custom.clone()),
            (Place::Default, None, Some((folder, path))) if *folder == game_folder_name(name) => {
                Some(path.to_string_lossy().into_owned())
            }
            _ => None,
        }
    }

    pub fn choose(&mut self, folder: String) -> Release {
        self.revision += 1;
        self.place = Some(Place::Custom);
        let release = self.release_except(Path::new(&folder));
        self.custom = Some(folder);
        release
    }

    /// Starts choosing the default folder; `finish_default` receives the returned revision.
    pub fn begin_default(&mut self) -> u64 {
        self.revision += 1;
        self.revision
    }

    pub fn finish_default(&mut self, revision: u64, name: &str, path: PathBuf) -> Release {
        if revision != self.revision {
            return vec![path];
        }
        self.reservations.insert(path.clone());
        let release = self.release_except(&path);
        self.reserved = Some((game_folder_name(name), path));
        self.custom = None;
        self.place = Some(Place::Default);
        release
    }

    pub fn track(&mut self, folder: PathBuf) {
        self.reservations.insert(folder);
    }

    pub fn reset(&mut self) -> Release {
        let release = std::mem::take(&mut self.reservations);
        *self = Self {
            revision: self.revision + 1,
            ..Self::default()
        };
        release.into_iter().collect()
    }

    fn release_except(&mut self, kept: &Path) -> Release {
        let (kept, release) = std::mem::take(&mut self.reservations)
            .into_iter()
            .partition(|path| path == kept);
        self.reservations = kept;
        release.into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn a_default_folder_only_serves_the_name_it_was_reserved_for() {
        let mut location = Location::default();
        let revision = location.begin_default();
        assert!(
            location
                .finish_default(revision, "One", "/g/One".into())
                .is_empty()
        );
        assert_eq!(location.directory("One").as_deref(), Some("/g/One"));
        assert_eq!(location.directory("Two"), None);

        let revision = location.begin_default();
        let released = location.finish_default(revision, "Two", "/g/Two".into());
        assert_eq!(released, [PathBuf::from("/g/One")]);
        assert_eq!(location.directory("Two").as_deref(), Some("/g/Two"));
    }

    #[core::prelude::v1::test]
    fn a_later_choice_releases_the_folder_that_was_still_being_reserved() {
        let mut location = Location::default();
        let revision = location.begin_default();
        assert!(location.choose("/mnt/games".into()).is_empty());
        let released = location.finish_default(revision, "One", "/g/One".into());
        assert_eq!(released, [PathBuf::from("/g/One")]);
        assert_eq!(location.directory("One").as_deref(), Some("/mnt/games"));
        assert_eq!(location.place(), Some(Place::Custom));

        location.track("/mnt/games".into());
        assert_eq!(location.reset(), [PathBuf::from("/mnt/games")]);
        assert_eq!(location.directory("One"), None);
    }
}
