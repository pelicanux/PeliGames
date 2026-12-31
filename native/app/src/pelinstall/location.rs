//! useInstallationLocation: the folder chosen for the game. It is created by the installation.
use peligames_desktop::pelinstall::game_folder_name;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    Default,
    Custom,
}

#[derive(Default)]
pub(super) struct Location {
    /// The default folder and the game folder name it is for.
    default: Option<(String, PathBuf)>,
    custom: Option<String>,
    place: Option<Place>,
    /// Discards a default folder that is found after another choice.
    revision: u64,
}

impl Location {
    pub fn place(&self) -> Option<Place> {
        self.place
    }

    /// The folder to install in. The default folder of another name does not count.
    pub fn directory(&self, name: &str) -> Option<String> {
        match (self.place?, &self.custom, &self.default) {
            (_, Some(custom), _) => Some(custom.clone()),
            (Place::Default, None, Some((folder, path))) if *folder == game_folder_name(name) => {
                Some(path.to_string_lossy().into_owned())
            }
            _ => None,
        }
    }

    pub fn choose(&mut self, folder: String) {
        self.revision += 1;
        self.place = Some(Place::Custom);
        self.custom = Some(folder);
    }

    /// Starts choosing the default folder; `finish_default` receives the returned revision.
    pub fn begin_default(&mut self) -> u64 {
        self.revision += 1;
        self.revision
    }

    pub fn finish_default(&mut self, revision: u64, name: &str, path: PathBuf) {
        if revision == self.revision {
            self.default = Some((game_folder_name(name), path));
            self.custom = None;
            self.place = Some(Place::Default);
        }
    }

    pub fn reset(&mut self) {
        *self = Self { revision: self.revision + 1, ..Self::default() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn a_default_folder_only_serves_its_name() {
        let mut location = Location::default();
        for name in ["One", "Two"] {
            let revision = location.begin_default();
            location.finish_default(revision, name, format!("/g/{name}").into());
            assert_eq!(location.directory(name), Some(format!("/g/{name}")));
            assert_eq!(location.directory("Three"), None);
        }
    }

    #[core::prelude::v1::test]
    fn a_later_choice_wins_over_a_default_folder_that_was_being_found() {
        let mut location = Location::default();
        let revision = location.begin_default();
        location.choose("/mnt/games".into());
        location.finish_default(revision, "One", "/g/One".into());
        assert_eq!(location.directory("One").as_deref(), Some("/mnt/games"));
        assert_eq!(location.place(), Some(Place::Custom));

        location.reset();
        assert_eq!(location.directory("One"), None);
    }
}
