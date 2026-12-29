//! Platforms already found, so that opening the library does not search the folder of every game.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

/// What decides the platform of a game. Steam rewrites the manifest when it installs, updates or
/// changes the compatibility tool of a game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Evidence {
    folder: Duration,
    manifest: Option<Duration>,
    app_id: Option<String>,
    executable: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct Found {
    #[serde(flatten)]
    evidence: Evidence,
    platform: String,
}

pub(crate) struct PlatformMemory {
    file: PathBuf,
    known: BTreeMap<String, Found>,
    /// Only the games of this search are kept.
    seen: BTreeMap<String, Found>,
    changed: bool,
}

fn modified(path: &Path) -> Option<Duration> {
    fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
}

/// Manifest of a game that is inside `steamapps/common`.
pub(crate) fn steam_manifest(path: &Path, app_id: &str) -> Option<PathBuf> {
    let common = path.parent().filter(|parent| parent.ends_with("common"))?;
    Some(common.parent()?.join(format!("appmanifest_{app_id}.acf")))
}

impl PlatformMemory {
    pub(crate) fn open(root: &Path) -> Self {
        let file = peligames_core::paths::layout::join(root, "library/platforms.json");
        let known = fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            file,
            known,
            seen: BTreeMap::new(),
            changed: false,
        }
    }
    /// The platform found before, while the game is the same, or what `detect` finds now.
    pub(crate) fn platform(
        &mut self,
        path: &str,
        app_id: Option<&str>,
        executable: Option<&str>,
        detect: impl FnOnce() -> Option<String>,
    ) -> Option<String> {
        let folder = Path::new(path);
        let Some(changed) = modified(folder) else {
            return detect();
        };
        let evidence = Evidence {
            folder: changed,
            manifest: app_id
                .and_then(|id| steam_manifest(folder, id))
                .and_then(|manifest| modified(&manifest)),
            app_id: app_id.map(str::to_owned),
            executable: executable.map(str::to_owned),
        };
        let found = match self.known.remove(path) {
            Some(found) if found.evidence == evidence => found,
            _ => {
                self.changed = true;
                Found {
                    evidence,
                    platform: detect()?,
                }
            }
        };
        let platform = found.platform.clone();
        self.seen.insert(path.to_owned(), found);
        Some(platform)
    }
    pub(crate) fn save(self) -> Result<(), String> {
        if !self.changed && self.known.is_empty() {
            return Ok(());
        }
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string(&self.seen).map_err(|e| e.to_string())?;
        peligames_mod_config::write_atomic(&self.file, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_game_is_searched_again_only_when_it_changes() {
        let root = std::env::temp_dir().join(format!("peligames-platforms-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let game = root.join("steamapps/common/Game");
        fs::create_dir_all(&game).unwrap();
        let manifest = root.join("steamapps/appmanifest_10.acf");
        fs::write(&manifest, "first").unwrap();
        let path = game.to_string_lossy().into_owned();
        let look = |answer: Option<&str>| {
            let mut searched = false;
            let mut memory = PlatformMemory::open(&root);
            let platform = memory.platform(&path, Some("10"), None, || {
                searched = true;
                answer.map(str::to_owned)
            });
            memory.save().unwrap();
            (platform, searched)
        };
        let native = Some("native".to_owned());
        let proton = Some("proton".to_owned());
        assert_eq!(look(None), (None, true), "still downloading");
        assert_eq!(look(Some("native")), (native.clone(), true));
        assert_eq!(look(Some("proton")), (native, false));
        let later = std::time::SystemTime::now() + Duration::from_secs(5);
        fs::File::open(&manifest).unwrap().set_modified(later).unwrap();
        assert_eq!(look(Some("proton")), (proton.clone(), true), "Steam changed the game");
        fs::File::open(&game).unwrap().set_modified(later).unwrap();
        assert_eq!(look(Some("proton")), (proton.clone(), true), "the folder changed");
        assert_eq!(look(None), (proton, false));
        fs::remove_dir_all(&game).unwrap();
        assert_eq!(look(None), (None, true), "removed");
        fs::remove_dir_all(root).unwrap();
    }
}
