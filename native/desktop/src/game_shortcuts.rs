//! The shortcuts of one game of the library, of this launcher or of another one, in each place.
use crate::{
    DesktopServices, external_settings::external_executable, library::LibraryGame,
    pelinstall::ShortcutPlaces, uninstall::shortcut_directories,
};
use peligames_core::desktop_shortcuts;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// What the shortcuts of a game open, as the launcher receives it.
fn identity(game: &LibraryGame) -> String {
    match &game.external_id {
        Some(id) => format!("external:{id}"),
        None => game.id().to_owned(),
    }
}

/// Folders where a shortcut appears in the desktop, and those that make the menu.
fn folders(home: &Path, desktop: bool) -> Vec<PathBuf> {
    let on_desktop = ShortcutPlaces { menu: false, desktop: true }.folders(home);
    let is_desktop =
        |folder: &PathBuf| on_desktop.contains(folder) || *folder == home.join("Desktop");
    shortcut_directories(home).into_iter().filter(|folder| is_desktop(folder) == desktop).collect()
}

impl DesktopServices {
    /// Where this game has a shortcut now.
    pub fn game_shortcuts(
        &self,
        home: &Path,
        game: &LibraryGame,
    ) -> Result<ShortcutPlaces, String> {
        let entry = identity(game);
        let found = |desktop| {
            desktop_shortcuts::find_at(&folders(home, desktop), &entry)
                .map(|files| !files.is_empty())
        };
        Ok(ShortcutPlaces { menu: found(false)?, desktop: found(true)? })
    }

    /// Creates the shortcuts that are missing in `wanted` places and removes them from the others.
    pub fn set_game_shortcuts(
        &self,
        home: &Path,
        game: &LibraryGame,
        wanted: ShortcutPlaces,
    ) -> Result<(), String> {
        let current = self.game_shortcuts(home, game)?;
        let missing = ShortcutPlaces {
            menu: wanted.menu && !current.menu,
            desktop: wanted.desktop && !current.desktop,
        };
        for folder in missing.folders(home) {
            self.create_game_shortcut(game, &folder)?;
        }
        for (desktop, keep) in [(false, wanted.menu), (true, wanted.desktop)] {
            if !keep {
                let entries = BTreeSet::from([identity(game)]);
                desktop_shortcuts::remove_at(&folders(home, desktop), &entries)?;
            }
        }
        Ok(())
    }

    fn create_game_shortcut(&self, game: &LibraryGame, folder: &Path) -> Result<PathBuf, String> {
        if game.external_id.is_none() {
            return self.create_desktop_shortcut(game.id(), Some(folder));
        }
        desktop_shortcuts::write_at(
            folder,
            &game.info.name,
            &identity(game),
            &crate::launch_request::shortcut_launcher()?,
            &self.shortcut_icon(&external_executable(game).unwrap_or_default()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installation::InstallationRequest;
    use std::fs;

    #[test]
    fn each_place_gets_and_loses_its_shortcut_alone() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let home = root.join("home");
        let program = root.join("Game.exe");
        fs::write(&program, "MZ").unwrap();
        let runner = root.join("runner/bin");
        fs::create_dir_all(&runner).unwrap();
        for name in ["wine", "wineserver"] {
            use std::os::unix::fs::PermissionsExt;
            fs::write(runner.join(name), "#!/bin/sh\n").unwrap();
            fs::set_permissions(runner.join(name), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let services = DesktopServices::open(root.join("config")).unwrap();
        let game = services
            .add_existing_game(InstallationRequest {
                name: "Game".into(),
                directory: root.join("game").to_string_lossy().into_owned(),
                executable: program.to_string_lossy().into_owned(),
                proton: root.join("runner").to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap()
            .remove(0);
        let mut other = game.clone();
        other.external_id = Some("steam:1".into());
        let (none, both) =
            (ShortcutPlaces::default(), ShortcutPlaces { menu: true, desktop: true });
        assert_eq!(services.game_shortcuts(&home, &game).unwrap(), none);
        services.set_game_shortcuts(&home, &game, both).unwrap();
        services.set_game_shortcuts(&home, &other, both).unwrap();
        // The test program is not a launcher, so its shortcuts are rewritten as one.
        let current = std::env::current_exe().unwrap();
        for folder in ["Desktop", ".local/share/applications"] {
            for file in fs::read_dir(home.join(folder)).unwrap() {
                let file = file.unwrap().path();
                let text = fs::read_to_string(&file).unwrap();
                let text = text.replace(&*current.to_string_lossy(), "/opt/PeliGames/peligames");
                fs::write(file, text).unwrap();
            }
        }
        // Asking again does not repeat them.
        services.set_game_shortcuts(&home, &game, both).unwrap();
        let files = |folder: &str| fs::read_dir(home.join(folder)).unwrap().count();
        assert_eq!((files("Desktop"), files(".local/share/applications")), (2, 2));

        let menu = ShortcutPlaces { menu: true, desktop: false };
        services.set_game_shortcuts(&home, &game, menu).unwrap();
        assert_eq!(services.game_shortcuts(&home, &game).unwrap(), menu);
        // Out of the library, a shortcut would open nothing.
        services.remove_peligames_library_entry(&home, game.id()).unwrap();
        assert_eq!(services.game_shortcuts(&home, &game).unwrap(), none);
        assert_eq!(services.game_shortcuts(&home, &other).unwrap(), both);
    }
}
