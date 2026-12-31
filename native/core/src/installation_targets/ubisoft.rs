//! Games of Ubisoft Connect, from the list of installations it keeps in the registry.
use super::{
    Shortcut, read,
    stores::{self, Registry, StoreGame, folder},
};
use std::path::{Path, PathBuf};

/// A game that is still coming has another first byte in it.
const STATE: &str = "uplay_install.state";
const READY: u8 = 0x0a;

pub(super) fn launcher(prefix: &Path) -> Option<PathBuf> {
    stores::launcher(prefix, "ubisoft-connect")
}

pub(super) fn games(prefix: &Path, program: &Path, registry: &Registry) -> Vec<StoreGame> {
    let names: Vec<_> = registry
        .values("DisplayName")
        .filter_map(|(section, name)| {
            let key = section.rsplit('\\').next()?.to_ascii_lowercase();
            Some((key.strip_prefix("uplay install ")?.to_owned(), name))
        })
        .collect();
    let mut games: Vec<StoreGame> = Vec::new();
    for (section, value) in registry.values("InstallDir") {
        let lower = section.to_ascii_lowercase();
        let Some((_, id)) = lower.rsplit_once("\\\\ubisoft\\\\launcher\\\\installs\\\\") else {
            continue;
        };
        if id.is_empty() || !id.bytes().all(|byte| byte.is_ascii_digit()) {
            continue;
        }
        let Some(folder) = folder(prefix, &value) else { continue };
        let state = read(&folder.join(STATE), 1024 * 1024);
        if state.is_some_and(|state| state.first() != Some(&READY))
            || games.iter().any(|game| game.folder == folder)
        {
            continue;
        }
        let name = names.iter().find(|(key, _)| key == id).map(|(_, name)| name.clone());
        games.push(StoreGame {
            shortcut: Shortcut {
                // The registry has no file for each game.
                file: prefix.join("ubisoft-connect").join(id),
                label: name.filter(|name| !name.trim().is_empty()).unwrap_or_else(|| {
                    folder.file_name().unwrap_or_default().to_string_lossy().into_owned()
                }),
                target: Some(program.into()),
                arguments: vec![format!("uplay://launch/{id}/0")],
                url: None,
                icon: None,
            },
            folder,
            mark: format!("uplay://launch/{id}/"),
        });
    }
    games
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_the_games_that_finished_installing() {
        let root = std::env::temp_dir().join(format!("peligames-ubi-{}", uuid::Uuid::new_v4()));
        for (name, state) in [("Rayman", READY), ("Coming", 1)] {
            let folder = root.join("drive_c/games").join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(STATE), [state, 2]).unwrap();
        }
        let install = |id: u32, name: &str| {
            format!(
                "[Software\\\\Wow6432Node\\\\Ubisoft\\\\Launcher\\\\Installs\\\\{id}] 1\n\"InstallDir\"=\"C:/games/{name}/\"\n"
            )
        };
        let text = install(410, "Rayman")
            + &install(5, "Coming")
            + &install(6, "Gone")
            + "[Software\\\\Microsoft\\\\Windows\\\\CurrentVersion\\\\Uninstall\\\\Uplay Install 410] 1\n\"DisplayName\"=\"Rayman Legends\"\n";
        let found = games(&root, Path::new("/u/UbisoftConnect.exe"), &Registry::of(&text));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].shortcut.label, "Rayman Legends");
        assert_eq!(found[0].shortcut.arguments, ["uplay://launch/410/0"]);
        fs::remove_dir_all(root).unwrap();
    }
}
