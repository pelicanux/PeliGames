//! Desktop uninstall service delegating to `peligames_core::uninstall` within an explicit root.
use super::{DesktopServices, installation, library::LibraryGame};
pub use peligames_core::uninstall::UninstallOptions;
use peligames_core::{installation_records, installation_registry, paths};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
mod cleanup;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UninstallTarget {
    PeliGames {
        path: String,
        name: String,
        prefix: String,
        /// A game that only its launcher can uninstall: here it just leaves the library.
        library_only: bool,
    },
    Steam {
        app_id: String,
    },
}

/// The prefix of the entry, and whether it belongs to the launcher that installed the game.
fn prefix_in_records(root: &Path, path: &str) -> Result<Option<(String, bool)>, String> {
    let index = paths::layout::join(root, "installed-destinations.json");
    for directory in installation_records::destinations(&index)? {
        let Some(record) =
            installation_registry::peek::<installation::Record>(&index, Path::new(&directory))?
        else {
            continue;
        };
        if let Some(entry) = record.entries.iter().find(|entry| entry.path == path) {
            let shared = entry.shortcut.is_some() && entry.profile.is_none();
            return Ok(Some((entry.prefix.clone(), shared)));
        }
        if directory == path {
            return Ok(Some((record.prefix, false)));
        }
    }
    Ok(None)
}

/// Whether only the launcher that installed the game can uninstall it.
fn library_only(root: &Path, path: &str) -> bool {
    prefix_in_records(root, path).ok().flatten().is_some_and(|(_, shared)| shared)
}

pub fn target_for_game(root: &Path, game: &LibraryGame) -> Result<UninstallTarget, String> {
    match game.info.launcher.as_str() {
        "PeliGames" => {
            let path = game.id().to_string();
            let (prefix, library_only) = prefix_in_records(root, &path)?.unwrap_or_default();
            Ok(UninstallTarget::PeliGames {
                path,
                name: game.info.name.clone(),
                prefix,
                library_only,
            })
        }
        "Steam" => {
            let app_id = game
                .info
                .app_id
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .ok_or_else(|| "AppID Steam indisponível.".to_string())?
                .to_string();
            Ok(UninstallTarget::Steam { app_id })
        }
        other => Err(format!("Desinstalação indisponível para {other}.")),
    }
}

/// Folders that may hold shortcuts. The desktop configured in the session only counts for the
/// real home, so an isolated profile never reaches it.
pub(crate) fn shortcut_directories(home: &Path) -> Vec<PathBuf> {
    let mut shortcuts = peligames_core::desktop_shortcuts::directories(home);
    if dirs::home_dir().as_deref() == Some(home) {
        shortcuts.extend(dirs::desktop_dir());
        shortcuts.extend(dirs::data_local_dir().map(|directory| directory.join("applications")));
        shortcuts.sort();
        shortcuts.dedup();
    }
    shortcuts
}

pub struct UninstallResult {
    pub games: Vec<LibraryGame>,
    /// Workspace keys that can be cleared when the user chose to remove settings.
    pub cleared_workspaces: BTreeSet<String>,
    pub warnings: Vec<String>,
}

/// The entry and its shortcuts, which would open nothing without it.
pub fn remove_peligames_entry(
    root: &Path,
    home: &Path,
    path: &str,
) -> Result<Vec<LibraryGame>, String> {
    let index = paths::layout::join(root, "installed-destinations.json");
    peligames_core::uninstall::remove_entry_at::<installation::Settings, installation::ProfileKind>(
        &index, path,
    )?;
    let entries = BTreeSet::from([path.to_owned()]);
    peligames_core::desktop_shortcuts::remove_at(&shortcut_directories(home), &entries)?;
    super::library::prune_ids(root, &entries)?;
    super::library::read(root)
}

pub fn uninstall_peligames(
    root: &Path,
    home: &Path,
    path: &str,
    options: UninstallOptions,
) -> Result<UninstallResult, String> {
    let index = paths::layout::join(root, "installed-destinations.json");
    let logs_base = paths::layout::join(root, "game-logs");
    let shortcuts = shortcut_directories(home);
    let inventory = options
        .remove_settings
        .then(|| cleanup::Inventory::read(root))
        .transpose()?;
    let removed = peligames_core::uninstall::uninstall_at::<
        installation::Settings,
        installation::ProfileKind,
    >(
        &index,
        &logs_base,
        path,
        &shortcuts,
        options,
        peligames_core::execution::prefix_in_use,
    )?;
    let cache = super::library::prune_ids(root, &removed.entries)?;
    let (cleared_workspaces, warnings) = match inventory {
        Some(inventory) => {
            let warnings = inventory.clean(root, &removed, &shortcuts, cache);
            (
                removed
                    .entries
                    .iter()
                    .map(|id| format!("PeliGames:{id}"))
                    .collect(),
                warnings,
            )
        }
        None => (BTreeSet::new(), Vec::new()),
    };
    Ok(UninstallResult {
        games: super::library::read(root)?,
        cleared_workspaces,
        warnings,
    })
}

impl DesktopServices {
    pub fn uninstall_target(&self, game: &LibraryGame) -> Result<UninstallTarget, String> {
        target_for_game(self.root(), game)
    }

    pub fn only_leaves_the_library(&self, path: &str) -> bool {
        library_only(self.root(), path)
    }

    pub fn remove_peligames_library_entry(
        &self,
        home: &Path,
        path: &str,
    ) -> Result<Vec<LibraryGame>, String> {
        remove_peligames_entry(self.root(), home, path)
    }

    pub fn uninstall_peligames_entry(
        &self,
        home: &Path,
        path: &str,
        options: UninstallOptions,
    ) -> Result<UninstallResult, String> {
        uninstall_peligames(self.root(), home, path, options)
    }

    pub fn request_steam_uninstall(&self, app_id: &str) -> Result<(), String> {
        peligames_core::uninstall::request_steam_uninstall(app_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use peligames_core::installation_validation::InstallationRequest;
    use std::fs;

    #[test]
    fn desktop_uninstall_removes_registered_game_inside_isolated_root() {
        use std::os::unix::fs::PermissionsExt;
        let base = std::env::temp_dir().join(format!(
            "peligames-desktop-uninstall-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        let services = DesktopServices::open(base.join("profile")).unwrap();
        let home = base.join("home");
        let runner = base.join("proton");
        let game_dir = base.join("games/uninst");
        let exe = base.join("external.exe");
        fs::create_dir_all(&runner).unwrap();
        fs::write(runner.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(runner.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(&exe, b"MZ\x90\0").unwrap();

        services
            .add_existing_game(InstallationRequest {
                name: "Uninstall Test".into(),
                directory: game_dir.to_string_lossy().into_owned(),
                executable: exe.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap();
        let games = services.library().unwrap();
        let target = services.uninstall_target(&games[0]).unwrap();
        let UninstallTarget::PeliGames { path, prefix, .. } = target else {
            panic!("expected PeliGames target");
        };
        assert_eq!(Path::new(&prefix), game_dir.canonicalize().unwrap());

        let remaining_after_entry_remove = services.remove_peligames_library_entry(&home, &path).unwrap();
        assert!(remaining_after_entry_remove.is_empty());
        assert!(game_dir.exists());

        services
            .add_existing_game(InstallationRequest {
                name: "Uninstall Test 2".into(),
                directory: base.join("games/uninst2").to_string_lossy().into_owned(),
                executable: exe.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap();
        let games2 = services.library().unwrap();
        let UninstallTarget::PeliGames { path: path2, .. } =
            services.uninstall_target(&games2[0]).unwrap()
        else {
            panic!("expected PeliGames target");
        };
        let user_cover = base.join("user-cover.png");
        fs::write(&user_cover, b"\x89PNG\r\n\x1a\nfixture").unwrap();
        crate::library_overrides::change_cover(services.root(), &games2[0], &user_cover).unwrap();
        let cover = services
            .library()
            .unwrap()
            .remove(0)
            .info
            .cover_url
            .unwrap();
        let cover = std::path::PathBuf::from(cover);
        let thumbnail_root = services.artwork_thumbnail_cache_dir();
        fs::create_dir_all(&thumbnail_root).unwrap();
        let thumbnail = thumbnail_root
            .join(crate::artwork_thumbnails::cache_filename(&cover, 320, 480, false).unwrap());
        fs::write(&thumbnail, "generated thumbnail").unwrap();

        let icons = paths::layout::join(services.root(), "icons/executables");
        let own_icon = icons.join("game-icon.png");
        let shared_icon = icons.join("shared-icon.png");
        fs::create_dir_all(&icons).unwrap();
        for icon in [&own_icon, &shared_icon] {
            fs::write(icon, b"generated icon").unwrap();
            fs::write(icon.with_extension("identity"), "a".repeat(64)).unwrap();
        }
        let desktop = home.join("Desktop");
        for (entry, icon) in [
            (path2.as_str(), &own_icon),
            (path2.as_str(), &shared_icon),
            ("peligames:other-game", &shared_icon),
        ] {
            peligames_core::desktop_shortcuts::write_at(
                &desktop,
                "Game",
                entry,
                Path::new("/usr/bin/peligames"),
                icon.to_str().unwrap(),
            )
            .unwrap();
        }

        let played = paths::layout::join(services.root(), "playtime.json");
        for id in [path2.as_str(), "peligames:other-game"] {
            peligames_core::playtime::record_at(
                &played,
                id,
                std::time::UNIX_EPOCH,
                std::time::Duration::from_secs(60),
            )
            .unwrap();
        }

        let remaining = services
            .uninstall_peligames_entry(&home, &path2, UninstallOptions::default())
            .unwrap();
        assert!(remaining.games.is_empty());
        assert!(remaining.warnings.is_empty(), "{:?}", remaining.warnings);
        assert!(
            remaining
                .cleared_workspaces
                .contains(&format!("PeliGames:{path2}"))
        );
        assert!(!base.join("games/uninst2").exists());
        assert!(user_cover.is_file());
        assert!(!cover.exists());
        assert!(!cover.with_extension("identity").exists());
        assert!(!thumbnail.exists());
        assert!(!own_icon.exists());
        assert!(shared_icon.is_file());
        assert!(shared_icon.with_extension("identity").is_file());
        let records = peligames_core::playtime::read_at(&played);
        assert!(!records.contains_key(&path2));
        assert!(records.contains_key("peligames:other-game"));
        fs::remove_dir_all(base).unwrap();
    }
}
