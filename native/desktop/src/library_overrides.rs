//! Local library choices. Imported original installations remain read-only.
use crate::library::{LibraryGame, local_artwork_path};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::Mutex,
};
static WRITE: Mutex<()> = Mutex::new(());
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Overrides {
    pub covers: BTreeMap<String, Cover>,
    pub removed: BTreeSet<String>,
}
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Cover {
    pub custom: Option<String>,
    pub automatic: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub previous: BTreeSet<String>,
}
fn key(game: &LibraryGame) -> String {
    format!("{}:{}", game.info.launcher, game.id())
}
fn file(root: &Path) -> std::path::PathBuf {
    peligames_core::paths::layout::join(root, "game-overrides.json")
}
impl Overrides {
    pub fn read(root: &Path) -> Result<Self, String> {
        match std::fs::read(file(root)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }
    fn save(&self, root: &Path) -> Result<(), String> {
        peligames_mod_config::write_atomic(
            &file(root),
            &serde_json::to_string_pretty(self).map_err(|e| e.to_string())?,
        )
    }
    pub fn apply(&self, games: &mut Vec<LibraryGame>) {
        games.retain(|g| !self.removed.contains(&key(g)));
        for game in games {
            if let Some(saved) = self.covers.get(&key(game)) {
                game.automatic_cover_url = saved.automatic.clone();
                game.info.cover_url = saved.custom.clone().or_else(|| saved.automatic.clone());
            }
        }
    }
    pub fn explicit_cover(&self, game: &LibraryGame) -> bool {
        self.covers.contains_key(&key(game))
    }
}
pub(crate) fn remove_peligames_artwork(
    root: &Path,
    entries: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let _guard = WRITE.lock().map_err(|error| error.to_string())?;
    let mut state = Overrides::read(root)?;
    let mut removed = Vec::new();
    let mut changed = false;
    for entry in entries {
        let key = format!("PeliGames:{entry}");
        if let Some(cover) = state.covers.remove(&key) {
            removed.extend(cover.custom.into_iter().chain(cover.automatic));
            removed.extend(cover.previous);
            changed = true;
        }
        changed |= state.removed.remove(&key);
    }
    if changed {
        state.save(root)?;
    }
    Ok(removed)
}

pub fn change_cover(root: &Path, game: &LibraryGame, source: &Path) -> Result<(), String> {
    let directory = peligames_core::paths::layout::join(root, "covers");
    let saved = peligames_core::artwork::import_local(directory, source, &game.info.name)?;
    let _guard = WRITE.lock().map_err(|e| e.to_string())?;
    let mut state = Overrides::read(root)?;
    let automatic = state
        .covers
        .get(&key(game))
        .and_then(|v| v.automatic.clone())
        .or_else(|| game.automatic_cover_url.clone());
    let mut previous = state
        .covers
        .remove(&key(game))
        .map_or_else(BTreeSet::new, |old| {
            let mut previous = old.previous;
            previous.extend(old.custom);
            previous
        });
    previous.remove(&saved);
    state.covers.insert(
        key(game),
        Cover {
            custom: Some(saved),
            automatic,
            previous,
        },
    );
    state.save(root)
}
pub fn reset_cover(root: &Path, game: &LibraryGame) -> Result<(), String> {
    let _guard = WRITE.lock().map_err(|e| e.to_string())?;
    let mut state = Overrides::read(root)?;
    let automatic = state
        .covers
        .get(&key(game))
        .and_then(|v| v.automatic.clone())
        .or_else(|| game.automatic_cover_url.clone())
        .filter(|s| local_artwork_path(s).is_some() || s.starts_with("https://"))
        .or_else(|| {
            game.info
                .app_id
                .as_ref()
                .filter(|_| game.info.launcher == "Steam")
                .map(|id| {
                    format!("https://steamcdn-a.akamaihd.net/steam/apps/{id}/library_600x900.jpg")
                })
        });
    let previous = state
        .covers
        .remove(&key(game))
        .map_or_else(BTreeSet::new, |old| {
            let mut previous = old.previous;
            previous.extend(old.custom);
            previous
        });
    state.covers.insert(
        key(game),
        Cover {
            custom: None,
            automatic,
            previous,
        },
    );
    state.save(root)
}
pub fn hide(root: &Path, game: &LibraryGame) -> Result<(), String> {
    if !matches!(
        game.info.launcher.as_str(),
        "PeliGames" | "Manual" | "Custom"
    ) {
        return Err("Esta entrada deve ser gerenciada pelo launcher de origem.".into());
    }
    let _guard = WRITE.lock().map_err(|e| e.to_string())?;
    let mut state = Overrides::read(root)?;
    state.removed.insert(key(game));
    state.save(root)
}
pub fn restore(root: &Path, game: &LibraryGame) -> Result<(), String> {
    let _guard = WRITE.lock().map_err(|e| e.to_string())?;
    let mut state = Overrides::read(root)?;
    if state.removed.remove(&key(game)) {
        state.save(root)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_cover_reset_and_hiding_preserve_source_files_across_reopening() {
        let root =
            std::env::temp_dir().join(format!("peligames-context-store-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let gamefile = root.join("Game.exe");
        std::fs::write(&gamefile, b"game").unwrap();
        let source = root.join("custom.png");
        std::fs::write(&source, b"\x89PNG\r\n\x1a\nfixture").unwrap();
        let host = crate::DesktopServices::open(root.join("config")).unwrap();
        let game = LibraryGame {
            automatic_cover_url: Some("https://shared.akamai.steamstatic.com/auto.jpg".into()),
            ..LibraryGame::from_info(crate::GameInfo {
                name: "Fixture".into(),
                path: gamefile.to_string_lossy().into_owned(),
                app_id: None,
                cover_url: Some("https://shared.akamai.steamstatic.com/auto.jpg".into()),
                launcher: "PeliGames".into(),
            })
        };
        host.add_library_entry(game.clone()).unwrap();
        change_cover(host.root(), &game, &source).unwrap();
        let custom = host.library().unwrap().remove(0);
        let copy = std::path::PathBuf::from(custom.info.cover_url.clone().unwrap());
        assert!(copy.starts_with(host.root()));
        assert_eq!(
            std::fs::read(&copy).unwrap(),
            std::fs::read(&source).unwrap()
        );
        reset_cover(host.root(), &custom).unwrap();
        assert_eq!(
            host.library().unwrap()[0].info.cover_url,
            game.automatic_cover_url
        );
        hide(host.root(), &game).unwrap();
        assert!(host.library().unwrap().is_empty());
        assert!(
            host.scan_library(&root.join("empty-home"))
                .unwrap()
                .is_empty()
        );
        host.add_library_entry(game.clone()).unwrap();
        assert_eq!(host.library().unwrap().len(), 1);
        assert_eq!(std::fs::read(&gamefile).unwrap(), b"game");
        assert!(copy.is_file() && source.is_file());
        let mut steam = game;
        steam.info.launcher = "Steam".into();
        assert!(hide(host.root(), &steam).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}
