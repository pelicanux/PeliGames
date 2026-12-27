//! Apply service-owned launch requirements using the same game identity as the details screen.
mod selection;

use crate::{
    DesktopServices,
    details_settings::{EntrySettings, find_registered_entry},
    game_details::Metadata,
    library::{LibraryGame, Sources},
};
use peligames_core::{advanced_settings::AdvancedSettings, launch_profiles, paths};
use std::{collections::BTreeMap, fs, path::Path, sync::Mutex};
/// Held from reading the launch settings of a game until saving them.
pub(crate) static LOCK: Mutex<()> = Mutex::new(());
fn record_path(root: &Path, addon_id: &str) -> Result<std::path::PathBuf, String> {
    peligames_addon_kit::manifest::identifier(addon_id)?;
    Ok(paths::layout::join(
        root,
        format!(
            "{}/{addon_id}/launch-options.json",
            paths::layout::ADDON_COMPONENTS
        ),
    ))
}

impl DesktopServices {
    pub fn synchronize_addon_launch(
        &self,
        addon_id: &str,
        sources: &Sources,
        game: &LibraryGame,
        directory: &Path,
        line: Option<&str>,
    ) -> Result<(), String> {
        let _guard = LOCK.lock().map_err(|_| "Launch configuration is busy")?;
        let meta = self.game_metadata(sources, game)?;
        if meta.copy.reserved() {
            return Err("Use the installation's writable copy".into());
        }
        let mut advanced = self.game_advanced_settings(sources, game)?;
        let record_path = record_path(self.root(), addon_id)?;
        let mut records: BTreeMap<String, String> = match fs::read(&record_path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if addon_id == "optiscaler" {
                    let legacy = paths::layout::join(self.root(), "Mod/DLSSNR/launch-options.json");
                    match fs::read(&legacy) {
                        Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_default(),
                        Err(_) => BTreeMap::new(),
                    }
                } else {
                    BTreeMap::new()
                }
            }
            Err(e) => return Err(e.to_string()),
        };
        let key = directory
            .canonicalize()
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .into_owned();
        let legacy_line = if addon_id == "dlssnr-mochizuki" && !records.contains_key(&key) {
            let legacy = paths::layout::join(self.root(), "Mod/DLSSNR/launch-options.json");
            match fs::read(&legacy) {
                Ok(bytes) => serde_json::from_slice::<BTreeMap<String, String>>(&bytes)
                    .map_err(|e| e.to_string())?.remove(&key),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.to_string()),
            }
        } else {
            None
        };
        let steam = game.info.launcher == "Steam" && game.external_id.is_some();
        advanced.launch_options = launch_profiles::merge_mod_options(
            advanced.launch_options.as_deref(),
            records.get(&key).map(String::as_str).or(legacy_line.as_deref()),
            if steam { None } else { line },
        )?;
        let updated = self.save_launch_settings(sources, game, meta, advanced)?;
        if steam {
            peligames_core::external_settings::steam::set_mod_options(
                &sources.home,
                &self.pelirun_root()?,
                &crate::external_settings::target(&updated)?,
                line,
            )?;
        }
        match line {
            Some(line) => {
                records.insert(key, line.into());
            }
            None => {
                records.remove(&key);
            }
        }
        fs::create_dir_all(record_path.parent().ok_or("Missing mod storage")?)
            .map_err(|e| e.to_string())?;
        peligames_mod_config::write_atomic_bytes(
            &record_path,
            &serde_json::to_vec_pretty(&records).map_err(|e| e.to_string())?,
            0o600,
        )
    }

    /// Saves only the launch settings, keeping everything else the game has. `game` may be an old
    /// copy, so its name is not the one to keep.
    fn save_launch_settings(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        meta: Metadata,
        advanced: AdvancedSettings,
    ) -> Result<LibraryGame, String> {
        if game.external_id.is_some() {
            return self.configure_external_details(sources, game, advanced, Default::default(), None);
        }
        self.update_game_settings(EntrySettings {
            path: game.id().into(),
            name: find_registered_entry(self.root(), game.id())?.name,
            proton: meta.proton.unwrap_or_default(),
            executable: meta
                .executable
                .or_else(|| game.executable.clone())
                .ok_or("Game executable unavailable")?,
            prefix: meta.prefix,
            advanced: Some(advanced),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::record_path;
    use std::path::Path;

    #[test]
    fn each_addon_gets_its_own_launch_options_file() {
        let root = Path::new("/tmp/pg-root");
        let opt = record_path(root, "optiscaler").unwrap();
        let anr = record_path(root, "anr").unwrap();
        let nexus = record_path(root, "nexus").unwrap();
        assert_ne!(opt, anr);
        assert_ne!(opt, nexus);
        assert_eq!(opt, Path::new("/tmp/pg-root/components/addons/optiscaler/launch-options.json"));
        assert_eq!(anr, Path::new("/tmp/pg-root/components/addons/anr/launch-options.json"));
        assert!(record_path(root, "../bad").is_err());
    }
}
