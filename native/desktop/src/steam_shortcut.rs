//! The launcher in the Steam library.
use crate::{DesktopServices, launch_request::shortcut_launcher};
use peligames_core::steam_shortcut;
pub use peligames_core::steam_shortcut::{COVER, Presence, Status};
use std::path::Path;

impl DesktopServices {
    pub fn steam_shortcut(&self, home: &Path) -> Result<Status, String> {
        steam_shortcut::status(home, &shortcut_launcher()?)
    }

    /// Closes and opens Steam again when it is open, so it blocks for some seconds.
    pub fn add_to_steam(&self, home: &Path) -> Result<(), String> {
        let result = shortcut_launcher().and_then(|command| steam_shortcut::add(home, &command));
        self.log_result("Atalho do PeliGames na Steam", &result);
        result
    }

    pub fn remove_from_steam(&self, home: &Path) -> Result<(), String> {
        let result = steam_shortcut::remove(home);
        self.log_result("Remoção do atalho do PeliGames na Steam", &result);
        result
    }
}
