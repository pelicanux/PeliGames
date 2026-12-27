//! What the overlay panel of a game shows besides the saved options.
use crate::{
    DesktopServices,
    library::{LibraryGame, Sources},
};
pub use peligames_core::game_overlay::{Level, Session};
pub use peligames_core::release_features::enabled as published;
use peligames_core::{advanced_settings::executable_on_path, external_settings, game_overlay};
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    /// The game never got its own choice and still uses the one of an older version.
    pub inherited: bool,
    /// Why the overlay cannot be turned on in this game.
    pub unavailable: Option<String>,
    /// Whether this game can have an unfocused FPS limit at all.
    pub limiter_supported: bool,
    /// Why the unfocused FPS limit, which MangoHud applies, cannot be turned on.
    pub limiter_missing: Option<String>,
    pub shortcut: String,
    pub last_session: Option<Session>,
}

impl DesktopServices {
    pub fn overlay_status(&self, sources: &Sources, game: &LibraryGame) -> Status {
        let metadata = self.game_metadata(sources, game).unwrap_or_default();
        let directory = metadata.directory.as_deref().unwrap_or(game.id());
        let directory = Path::new(directory);
        let steam = external_settings::steam::flatpak_directory(&sources.home);
        let unavailable = if game.flatpak && game.info.launcher == "Steam" && steam.is_none() {
            Some("Abra a Steam Flatpak uma vez antes de ativar o overlay.".into())
        } else {
            let sandboxed = !game_overlay::reaches_launcher(&game.info.launcher, game.flatpak);
            game_overlay::check_game(directory, metadata.executable.as_deref(), sandboxed).err()
        };
        let roots: Vec<_> = std::iter::once(self.root().to_path_buf())
            .chain(steam)
            .collect();
        let settings = self.game_advanced_settings(sources, game).unwrap_or_default();
        Status {
            inherited: game_overlay::inherited(&settings, self.root()),
            unavailable,
            limiter_supported: game_overlay::limits_unfocused_fps(game.flatpak),
            limiter_missing: executable_on_path("mangohud").err(),
            shortcut: game_overlay::shortcut_label(self.root()),
            last_session: game_overlay::last_session(&roots, directory),
        }
    }
}

/// Date and time of a session on this computer's clock.
pub fn started_at(session: &Session, language: &str) -> String {
    let timestamp = session.started as libc::time_t;
    let mut time: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&timestamp, &mut time) }.is_null() {
        return String::new();
    }
    let date = crate::connections::verification_date(session.started * 1000, language);
    format!("{date} {:02}:{:02}", time.tm_hour, time.tm_min)
}
