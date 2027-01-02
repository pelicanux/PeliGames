//! Whether a game opens through an integration, saved with the rest of the game's launch settings.
use super::LOCK;
use crate::{
    DesktopServices,
    library::{LibraryGame, Sources},
};
use peligames_addon_kit::native_ui::{GraphicsDevice, Launch};
#[cfg(not(test))]
use peligames_core::gpu;
use peligames_core::{addon_launch, advanced_settings::AdvancedSettings, mangohud_config, steam};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// Games that only exist in the library have no launch settings to change.
fn supported(game: &LibraryGame) -> bool {
    game.external_id.is_some() || game.info.launcher == "PeliGames"
}

/// Detecting devices runs a system tool, and add-on screens can ask several times a second.
#[cfg(not(test))]
fn graphics_devices() -> Vec<GraphicsDevice> {
    static DEVICES: std::sync::OnceLock<Vec<GraphicsDevice>> = std::sync::OnceLock::new();
    DEVICES
        .get_or_init(|| {
            gpu::detect()
                .unwrap_or_default()
                .into_iter()
                .map(|gpu| GraphicsDevice {
                    name: gpu.model,
                    pci_address: gpu.pci_address,
                })
                .collect()
        })
        .clone()
}

/// The tests do not depend on the devices of the computer that runs them.
#[cfg(test)]
fn graphics_devices() -> Vec<GraphicsDevice> {
    vec![GraphicsDevice { name: "Fixture GPU".into(), pci_address: "0000:03:00.0".into() }]
}

impl DesktopServices {
    /// Add-ons that take part in launches now. An unreadable store has none to offer.
    pub(crate) fn launch_integrations(&self) -> BTreeMap<String, String> {
        addon_launch::store(self.root())
            .read()
            .map(|state| addon_launch::integrations(&state))
            .unwrap_or_default()
    }

    /// Saves the `selection` that the add-on answered with. Rules about which add-ons may choose live in the core.
    pub fn select_addon_launch(
        &self,
        addon_id: &str,
        sources: &Sources,
        game: &LibraryGame,
        selection: &Value,
    ) -> Result<(), String> {
        let choice = addon_launch::choice(selection)?;
        if !supported(game) {
            return Err("O PeliGames não controla a inicialização deste jogo.".into());
        }
        self.change_addon_launch(sources, game, |advanced| {
            addon_launch::select(advanced, self.root(), addon_id, choice)
        })
    }

    /// Turns off what would run together with `addon_id`, which lives in the files of the game.
    /// Answers the names; when they cannot be turned off, also why.
    pub fn turn_off_competing_launch(
        &self,
        addon_id: &str,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<Vec<String>, (Vec<String>, String)> {
        if !supported(game) {
            return Ok(vec![]);
        }
        let launch = self.addon_launch_context(addon_id, sources, game);
        let names = launch.map_err(|error| (vec![], error))?.competing;
        if !names.is_empty() {
            let changed = self.change_addon_launch(sources, game, |advanced| {
                addon_launch::turn_off_competing(advanced, self.root(), addon_id).map(drop)
            });
            changed.map_err(|error| (names.clone(), error))?;
        }
        Ok(names)
    }

    fn change_addon_launch(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        change: impl FnOnce(&mut AdvancedSettings) -> Result<(), String>,
    ) -> Result<(), String> {
        let _guard = LOCK.lock().map_err(|_| "Launch configuration is busy")?;
        let running = self
            .execution_statuses(&sources.home)?
            .iter()
            .any(|status| status.active() && status.path == game.id());
        if running {
            return Err("Feche o jogo antes de mudar a inicialização.".into());
        }
        let meta = self.game_metadata(sources, game)?;
        if meta.copy.reserved() {
            return Err("Use a cópia gravável desta instalação.".into());
        }
        let mut advanced = self.game_advanced_settings(sources, game)?;
        change(&mut advanced)?;
        self.save_launch_settings(sources, game, meta, advanced)?;
        Ok(())
    }

    /// Leaves in the launcher log why a game opens without the add-on it used to have.
    pub(crate) fn log_unreadable_scripts(&self, home: &Path, game: &LibraryGame) {
        if !supported(game) {
            return;
        }
        let sources = Sources {
            home: home.to_path_buf(),
            peligames_config: home.join(".config/PeliGames"),
        };
        let Ok(settings) = self.game_advanced_settings(&sources, game) else {
            return;
        };
        for script in addon_launch::unreadable_scripts(&settings, self.root()) {
            if script.enabled {
                self.log_launcher(
                    "WARN",
                    &format!(
                        "{} vai abrir sem o add-on de um perfil antigo que não pôde ser lido: {}",
                        game.info.name, script.program
                    ),
                );
            }
        }
    }

    /// What an add-on that takes part in launches may know about this game.
    pub fn addon_launch_context(
        &self,
        addon_id: &str,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<Launch, String> {
        let meta = self.game_metadata(sources, game)?;
        let mut settings = self.game_advanced_settings(sources, game)?;
        // Shown as the game really opens: an old script counts as the choice of its add-on.
        addon_launch::migrate(&mut settings, self.root());
        let state = addon_launch::store(self.root()).read()?;
        let monitoring = mangohud_config::global_enabled_at(&self.monitoring_directory()?).unwrap_or(false);
        let facts = addon_launch::facts(&settings, monitoring);
        // The game's own folder still helps when no executable was found in it.
        let found = self.addon_game_destination(sources, game).ok();
        let (folder, resolved) = found.map_or((None, None), |found| {
            (Some(found.dlss_destination.unwrap_or(found.root)), found.executable)
        });
        let executable = resolved
            .or(meta.executable)
            .or_else(|| game.executable.clone())
            .map(PathBuf::from);
        Ok(Launch {
            supported: supported(game) && !meta.copy.reserved(),
            selection: addon_launch::selection(&settings, addon_id),
            directory: folder.or(meta.directory).map(PathBuf::from),
            flatpak: game.flatpak,
            gamescope: facts.gamescope,
            monitoring: facts.monitoring,
            options: facts.options,
            competing: addon_launch::competing(&settings, &state, addon_id),
            executable: executable
                .map(|path| addon_launch::executable(&path))
                .unwrap_or_default(),
            graphics_devices: graphics_devices(),
            steam_libraries: steam::steam_libraries(&sources.home),
        })
    }
}

#[cfg(test)]
mod tests;
