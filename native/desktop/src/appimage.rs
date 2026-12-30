//! Installs and removes the AppImage of this launcher, and keeps its menu entries current.
use crate::DesktopServices;
use peligames_core::{
    appimage::{self, Layout, Removal},
    pelinstall,
};
pub use peligames_core::pelinstall::AppImageStatus;
use std::{
    fs::OpenOptions,
    path::{Path, PathBuf},
};

const ICON: &[u8] = include_bytes!("../../app/assets/shell/peligames-icon.svg");

/// Why the launcher is not removed while games, installations or downloads need it.
pub const WORK_IN_PROGRESS: &str =
    "Encerre os jogos e aguarde as instalações e downloads antes de continuar.";

impl DesktopServices {
    pub fn appimage_status(&self) -> Result<AppImageStatus, String> {
        pelinstall::appimage_status()
    }

    /// Installs the AppImage this launcher was opened from and starts the installed copy, which
    /// waits for this process to end.
    pub fn install_appimage(&self, home: &Path) -> Result<(), String> {
        let result = (|| {
            let image =
                pelinstall::running_appimage().ok_or("O PeliGames não está rodando como AppImage.")?;
            let start = |command: &Path| {
                crate::startup::start_updated(command).map_err(|error| {
                    format!(
                        "PeliGames instalado em {}, mas não foi possível abri-lo: {error}",
                        command.display()
                    )
                })
            };
            let layout = Layout::of_user(self.root())?;
            let command = appimage::install(&image, &layout, ICON, &start)?;
            // The AppImage file is gone: the games' shortcuts now start the installed command.
            self.redirect_program_shortcuts(home, &command);
            Ok(())
        })();
        self.log_result("Instalação do AppImage", &result);
        result
    }

    /// What removing this launcher deletes. Its data and the games stay.
    pub fn appimage_removal(&self) -> Result<Vec<PathBuf>, String> {
        self.this_removal().map(|removal| removal.paths().to_vec())
    }

    /// Removes the paths the person confirmed as soon as this process ends.
    pub fn remove_appimage(&self, home: &Path, confirmed: &[PathBuf]) -> Result<(), String> {
        let result = (|| {
            self.refuse_while_playing(home, WORK_IN_PROGRESS)?;
            if appimage::other_instance_running()? {
                return Err("Feche as outras janelas e instâncias do PeliGames/Pelinstall antes de continuar.".into());
            }
            let removal = self.this_removal()?;
            if removal.paths() != confirmed {
                return Err("Os caminhos mudaram. Abra a confirmação novamente para revisar a lista atualizada.".into());
            }
            let log = OpenOptions::new()
                .append(true)
                .create(true)
                .open(self.launcher_log_path())
                .map_err(|error| error.to_string())?;
            removal.start(std::process::id(), log)
        })();
        self.log_result("Remoção do AppImage", &result);
        result
    }

    /// The menu belongs to the installed copy: it renews its own entries, and an AppImage that is
    /// only opened clears the ones an earlier version left behind.
    pub(crate) fn refresh_menu_in_background(&self) {
        let services = self.clone();
        std::thread::spawn(move || {
            let result = Layout::of_user(services.root()).and_then(|layout| {
                if pelinstall::running_installed() {
                    appimage::register(&layout, ICON)
                } else {
                    appimage::remove_loose_entries(&layout);
                    Ok(())
                }
            });
            if let Err(error) = result {
                services.log_launcher("ERROR", &format!("Atalhos do menu: {error}"));
            }
        });
    }

    fn this_removal(&self) -> Result<Removal, String> {
        Removal::of_this_launcher(&Layout::of_user(self.root())?)
    }
}
