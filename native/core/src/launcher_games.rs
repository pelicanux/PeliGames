//! Games installed by a launcher (EA app, Battle.net…) that is itself in the library: they enter it
//! by themselves, using the folder where the launcher put them.
use crate::{
    game_profiles::{self, ProfileKind},
    game_settings::{SettingsInstalledEntry, SettingsRecord},
    installation_layout,
    installation_records::{self, destinations, with_library_lock},
    installation_registry,
    installation_targets::{Shortcut, StoreGame, shortcut_files, store_games},
    uninstall,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherShortcut {
    pub id: String,
    pub name: String,
    pub executable: Option<String>,
    pub url: Option<String>,
    pub icon: Option<String>,
    pub in_library: bool,
}

/// How the games added by hand use the files of the launcher.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileOptions {
    /// None when they share the folder of the launcher.
    pub kind: Option<ProfileKind>,
    pub overlay: bool,
    pub reflink: bool,
}

fn id_of(shortcut: &Shortcut) -> String {
    shortcut.file.to_string_lossy().into_owned()
}

fn has_shortcut(record: &SettingsRecord, id: &str) -> bool {
    record.entries.iter().any(|entry| entry.shortcut.as_deref() == Some(id))
}

/// Everything that can be opened, with the folder of each game when it is known.
fn offered(record: &SettingsRecord) -> Vec<(Shortcut, Option<PathBuf>)> {
    let prefix = Path::new(&record.prefix);
    let mut stores = store_games(prefix);
    let mut found = Vec::new();
    for item in shortcut_files(prefix) {
        let own = match &record.install_shortcuts {
            Some(list) => list.iter().any(|path| Path::new(path) == item.file),
            None => {
                let target = item.target.as_deref().unwrap_or(Path::new("")).to_string_lossy();
                record.entries.iter().any(|entry| {
                    entry.shortcut.is_none() && entry.executable.eq_ignore_ascii_case(&target)
                })
            }
        };
        if own {
            continue;
        }
        // The same game twice: the one that is in the library already stays.
        if has_shortcut(record, &id_of(&item)) {
            stores.retain(|game| !game.is_opened_by(&item));
        } else if stores.iter().any(|game| game.is_opened_by(&item)) {
            continue;
        }
        let folder = item.icon.as_ref().and_then(|icon| icon.parent()).map(Path::to_path_buf);
        found.push((item, folder));
    }
    found.splice(0..0, stores.into_iter().map(|game| (game.shortcut, Some(game.folder))));
    found
}

fn record_of(index: &Path, path: &str) -> Result<SettingsRecord, String> {
    installation_records::record_of_at(index, path)?
        .map(|(_, record)| record)
        .ok_or_else(|| "Entrada não registrada na biblioteca PeliGames.".into())
}

pub fn shortcuts_at(index: &Path, path: &str) -> Result<Vec<LauncherShortcut>, String> {
    with_library_lock(index, || {
        let Ok(record) = record_of(index, path) else { return Ok(vec![]) };
        // A game has no games of its own.
        if record.entries.iter().any(|entry| {
            entry.path == path && (entry.profile.is_some() || entry.shortcut.is_some())
        }) {
            return Ok(vec![]);
        }
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        Ok(offered(&record)
            .into_iter()
            .map(|(item, _)| LauncherShortcut {
                in_library: has_shortcut(&record, &id_of(&item)),
                id: id_of(&item),
                name: item.label,
                executable: item.target.map(text),
                url: item.url,
                icon: item.icon.map(text),
            })
            .collect())
    })
}

fn program(record: &SettingsRecord, item: Shortcut) -> Result<(String, Vec<String>), String> {
    if let Some(target) = item.target {
        return Ok((target.to_string_lossy().into_owned(), item.arguments));
    }
    let url = item.url.ok_or("Atalho sem destino.")?;
    let start = Path::new(&record.prefix).join("drive_c/windows/system32/start.exe");
    if !start.is_file() {
        return Err("O prefixo não tem o start.exe do Wine.".into());
    }
    Ok((start.to_string_lossy().into_owned(), vec![url]))
}

fn find(record: &SettingsRecord, id: &str) -> Result<(Shortcut, Option<PathBuf>), String> {
    offered(record)
        .into_iter()
        .find(|(item, _)| id_of(item) == id)
        .ok_or_else(|| "Atalho não encontrado no prefixo.".into())
}

pub fn launch_at(index: &Path, path: &str, id: &str) -> Result<(String, Vec<String>), String> {
    with_library_lock(index, || {
        let record = record_of(index, path)?;
        let (item, _) = find(&record, id)?;
        program(&record, item)
    })
}

fn options(record: &SettingsRecord) -> ProfileOptions {
    ProfileOptions {
        kind: record.separate_games.then_some(record.profile_kind),
        overlay: game_profiles::overlay_available(),
        reflink: game_profiles::reflink_available(Path::new(&record.prefix))
            && game_profiles::reflink_available(Path::new(&record.directory)),
    }
}

pub fn profile_options_at(index: &Path, path: &str) -> Result<ProfileOptions, String> {
    with_library_lock(index, || Ok(options(&record_of(index, path)?)))
}

pub fn set_profile_kind_at(
    index: &Path,
    path: &str,
    kind: Option<ProfileKind>,
) -> Result<ProfileOptions, String> {
    with_library_lock(index, || {
        let mut record = record_of(index, path)?;
        record.separate_games = kind.is_some();
        record.profile_kind = kind.unwrap_or(record.profile_kind);
        installation_registry::store(index, &record)?;
        Ok(options(&record))
    })
}

/// The entry of a game, with a profile of its own when `kind` says how to make it.
fn entry(
    record: &SettingsRecord,
    launcher: &SettingsInstalledEntry,
    (item, folder): (Shortcut, Option<PathBuf>),
    kind: Option<ProfileKind>,
) -> Result<SettingsInstalledEntry, String> {
    let (id, name) = (id_of(&item), item.label.clone());
    let (executable, arguments) = program(record, item)?;
    let prefix = Path::new(&record.prefix);
    let profile = match kind {
        Some(kind) => {
            let folder = installation_layout::profiles_dir(Path::new(&record.directory), prefix)?;
            Some(game_profiles::create(prefix, &folder, kind, &name)?)
        }
        None => None,
    };
    let own = |value: &str| match &profile {
        Some(profile) => profile.translate(value),
        None => value.to_owned(),
    };
    let directory = folder
        .or_else(|| Path::new(&executable).parent().map(Path::to_path_buf))
        .unwrap_or_default();
    Ok(SettingsInstalledEntry {
        discovery_source: Some("Atalho do launcher".into()),
        recommended: false,
        shortcut: Some(id),
        launch_arguments: arguments.iter().map(|argument| own(argument)).collect(),
        advanced: launcher.advanced.clone(),
        name,
        path: format!("peligames:{}", uuid::Uuid::new_v4()),
        directory: own(&directory.to_string_lossy()),
        executable: own(&executable),
        prefix: match &profile {
            Some(profile) => profile.prefix().to_string_lossy().into_owned(),
            None => launcher.prefix.clone(),
        },
        proton: launcher.proton.clone(),
        cover_url: None,
        launcher: "PeliGames".into(),
        profile,
    })
}

pub fn add_at(index: &Path, path: &str, id: &str) -> Result<SettingsInstalledEntry, String> {
    with_library_lock(index, || {
        let mut record = record_of(index, path)?;
        let existing = record.entries.iter().find(|entry| entry.shortcut.as_deref() == Some(id));
        if let Some(existing) = existing {
            return Ok(existing.clone());
        }
        let launcher = record
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        let kind = record.separate_games.then_some(record.profile_kind);
        let added = entry(&record, launcher, find(&record, id)?, kind)?;
        record.entries.push(added.clone());
        record.remember_launcher_game(id);
        installation_registry::store(index, &record)?;
        Ok(added)
    })
}

pub fn remove_at(index: &Path, path: &str, id: &str) -> Result<(), String> {
    with_library_lock(index, || {
        uninstall::remove_shortcut_from_library_at::<
            crate::advanced_settings::AdvancedSettings,
            ProfileKind,
        >(index, path, id)
    })
}

/// What the launchers did since the last time.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Names of the games that came.
    pub added: Vec<String>,
    /// Entries of the games that were uninstalled.
    pub removed: BTreeSet<String>,
}

/// Brings the games that the launchers of the library installed, and takes out those that they
/// uninstalled. One that the person removed does not come back.
pub fn register_installed_at(index: &Path) -> Result<Changes, String> {
    let mut all = Changes::default();
    for directory in destinations(index)? {
        let root = Path::new(&directory);
        // The library itself tells of a record that cannot be read. A copy keeps what it has.
        let Ok(Some(mut record)) = installation_registry::peek::<SettingsRecord>(index, root)
        else {
            continue;
        };
        if root.join("copy.json").exists() {
            continue;
        }
        let games = store_games(Path::new(&record.prefix));
        if update(&mut record, &games).is_none() {
            continue;
        }
        // Again with the library locked: it may have changed.
        let changes = with_library_lock(index, || {
            let Some(mut record) = installation_registry::read::<SettingsRecord>(index, root)?
            else {
                return Ok(Changes::default());
            };
            let changes = update(&mut record, &games);
            if changes.is_some() {
                installation_registry::store(index, &record)?;
            }
            Ok(changes.unwrap_or_default())
        })?;
        all.added.extend(changes.added);
        all.removed.extend(changes.removed);
    }
    Ok(all)
}

/// None when nothing in the record changed.
fn update(record: &mut SettingsRecord, games: &[StoreGame]) -> Option<Changes> {
    let mut changes = Changes::default();
    let mut changed = false;
    for id in record.entries.iter().filter_map(|entry| entry.shortcut.clone()).collect::<Vec<_>>() {
        if !record.launcher_games.contains(&id) {
            record.launcher_games.push(id);
            changed = true;
        }
    }
    let gone = uninstalled(record, games);
    if !gone.is_empty() {
        let leaves = |entry: &SettingsInstalledEntry| {
            entry.shortcut.as_ref().is_some_and(|id| gone.contains(id))
        };
        changes.removed =
            record.entries.iter().filter(|entry| leaves(entry)).map(|e| e.path.clone()).collect();
        record.entries.retain(|entry| !leaves(entry));
        record.overrides.retain(|item| !changes.removed.contains(&item.source));
        // Installed again, it comes back.
        record.launcher_games.retain(|id| !gone.contains(id));
        changed = true;
    }
    let launcher = record.entries.iter().find(|entry| entry.shortcut.is_none()).cloned();
    let new: Vec<_> = games
        .iter()
        .filter(|game| !record.launcher_games.contains(&id_of(&game.shortcut)))
        .collect();
    if let Some(launcher) = launcher.filter(|_| !new.is_empty()) {
        let files = shortcut_files(Path::new(&record.prefix));
        for game in new {
            let id = id_of(&game.shortcut);
            let known = files.iter().any(|file| {
                record.launcher_games.contains(&id_of(file)) && game.is_opened_by(file)
            }) || record.entries.iter().any(|entry| {
                entry.shortcut.is_none() && Path::new(&entry.executable).starts_with(&game.folder)
            });
            if !known {
                let item = (game.shortcut.clone(), Some(game.folder.clone()));
                let Ok(entry) = entry(record, &launcher, item, None) else { continue };
                changes.added.push(entry.name.clone());
                record.entries.push(entry);
            }
            record.launcher_games.push(id);
            changed = true;
        }
    }
    changed.then_some(changes)
}

/// Games in the library that the launcher took out of its prefix. A folder missing anywhere else
/// may be in a disk that is not mounted.
fn uninstalled(record: &SettingsRecord, games: &[StoreGame]) -> Vec<String> {
    let Ok(prefix) = Path::new(&record.prefix).canonicalize() else { return Vec::new() };
    record
        .entries
        .iter()
        .filter(|entry| entry.profile.is_none())
        .filter(|entry| {
            let folder = Path::new(&entry.directory);
            folder.starts_with(prefix.join("drive_c")) && !folder.exists()
        })
        .filter_map(|entry| entry.shortcut.clone())
        .filter(|id| !games.iter().any(|game| id_of(&game.shortcut) == *id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        advanced_settings::AdvancedSettings, game_profiles::GameProfile, game_settings,
        installation_targets::battle_net, installation_validation::InstallationRequest,
    };
    use std::fs;

    struct Library {
        root: PathBuf,
        index: PathBuf,
        launcher: SettingsInstalledEntry,
    }

    impl Library {
        fn new() -> Self {
            let root = std::env::temp_dir()
                .join(format!("peligames-launcher-games-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&root).unwrap();
            let root = root.canonicalize().unwrap();
            let program = root.join("Battle.net.exe");
            fs::write(&program, "MZ").unwrap();
            let proton = root.join("proton-ge");
            fs::create_dir_all(&proton).unwrap();
            fs::write(proton.join("proton"), "UMU_USE_STEAM").unwrap();
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(proton.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
            let index = root.join("installed-destinations.json");
            let launcher =
                installation_records::add_at::<AdvancedSettings, GameProfile, ProfileKind>(
                    &index,
                    InstallationRequest {
                        name: "Battle.net".into(),
                        directory: root.join("Battle.net").to_string_lossy().into_owned(),
                        executable: program.to_string_lossy().into_owned(),
                        proton: proton.to_string_lossy().into_owned(),
                        cover_url: None,
                    },
                )
                .unwrap();
            battle_net::tests::fixture(Path::new(&launcher.prefix));
            Self { root, index, launcher }
        }

        fn entries(&self) -> Vec<SettingsInstalledEntry> {
            record_of(&self.index, &self.launcher.path).unwrap().entries
        }

        fn game(&self, name: &str) -> Option<SettingsInstalledEntry> {
            self.entries().into_iter().find(|entry| entry.name == name)
        }
    }

    impl Drop for Library {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn the_games_of_a_launcher_enter_the_library_once() {
        let library = Library::new();
        let added = register_installed_at(&library.index).unwrap().added;
        assert_eq!(added, ["Diablo IV", "Hearthstone", "Warcraft II: Remastered"]);
        assert_eq!(register_installed_at(&library.index).unwrap(), Changes::default());
        let game = library.game("Diablo IV").unwrap();
        assert!(game.profile.is_none());
        assert!(game.directory.ends_with("Diablo IV"), "{}", game.directory);
        assert_eq!(game.prefix, library.launcher.prefix);
        assert_eq!(game.launch_arguments, ["--exec=launch Fen"]);
        let offered = shortcuts_at(&library.index, &library.launcher.path).unwrap();
        assert!(offered.len() == 3 && offered.iter().all(|item| item.in_library));
        assert!(shortcuts_at(&library.index, &game.path).unwrap().is_empty());
        let id = game.shortcut.unwrap();
        let (program, arguments) = launch_at(&library.index, &library.launcher.path, &id).unwrap();
        assert!(program.ends_with("Battle.net.exe"));
        assert_eq!(arguments, ["--exec=launch Fen"]);
    }

    #[test]
    fn removing_or_uninstalling_a_game_keeps_the_launcher() {
        let library = Library::new();
        register_installed_at(&library.index).unwrap();
        let (diablo, hearthstone) =
            (library.game("Diablo IV").unwrap(), library.game("Hearthstone").unwrap());
        uninstall::remove_entry_at::<AdvancedSettings, ProfileKind>(&library.index, &diablo.path)
            .unwrap();
        // Even asking for everything to go.
        let removed = uninstall::uninstall_at::<AdvancedSettings, ProfileKind>(
            &library.index,
            &library.root.join("logs"),
            &hearthstone.path,
            &[],
            uninstall::UninstallOptions { remove_prefix: true, remove_settings: true },
            |_| false,
        )
        .unwrap();
        assert_eq!(removed.entries.len(), 1);
        for folder in [&diablo.directory, &hearthstone.directory, &library.launcher.prefix] {
            assert!(Path::new(folder).is_dir(), "{folder}");
        }
        assert_eq!(register_installed_at(&library.index).unwrap(), Changes::default(), "no return");
        let names: Vec<_> = library.entries().into_iter().map(|entry| entry.name).collect();
        assert_eq!(names, ["Battle.net", "Warcraft II: Remastered"]);
        // Asked for by hand, it does.
        let id = diablo.shortcut.unwrap();
        add_at(&library.index, &library.launcher.path, &id).unwrap();
        assert!(library.game("Diablo IV").unwrap().profile.is_none());
    }

    #[test]
    fn a_game_that_the_launcher_uninstalled_leaves_and_may_return() {
        let library = Library::new();
        register_installed_at(&library.index).unwrap();
        let folder = PathBuf::from(library.game("Diablo IV").unwrap().directory);
        let away = library.root.join("away");
        fs::rename(&folder, &away).unwrap();
        let changes = register_installed_at(&library.index).unwrap();
        assert!(changes.added.is_empty() && changes.removed.len() == 1);
        assert!(library.game("Diablo IV").is_none());
        assert_eq!(library.entries().len(), 3);
        fs::rename(&away, &folder).unwrap();
        assert_eq!(register_installed_at(&library.index).unwrap().added, ["Diablo IV"]);
    }

    #[test]
    fn changing_the_options_keeps_the_folder_and_the_way_to_open() {
        let library = Library::new();
        register_installed_at(&library.index).unwrap();
        let game = library.game("Diablo IV").unwrap();
        let updated = game_settings::update_settings_at(
            &library.index,
            game_settings::EntrySettings {
                advanced: None,
                prefix: None,
                path: game.path.clone(),
                name: "Diablo".into(),
                proton: game.proton.clone(),
                executable: game.executable.clone(),
            },
            |_| false,
        )
        .unwrap();
        assert_eq!(updated.name, "Diablo");
        assert_eq!(updated.directory, game.directory);
        assert_eq!(updated.launch_arguments, game.launch_arguments);
    }

    #[test]
    fn a_profile_of_its_own_is_a_choice() {
        let library = Library::new();
        let path = &library.launcher.path;
        assert_eq!(profile_options_at(&library.index, path).unwrap().kind, None);
        let chosen = set_profile_kind_at(&library.index, path, Some(ProfileKind::Reflink)).unwrap();
        assert_eq!(chosen.kind, Some(ProfileKind::Reflink));
        assert_eq!(set_profile_kind_at(&library.index, path, None).unwrap().kind, None);
    }
}
