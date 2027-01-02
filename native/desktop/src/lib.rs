//! Typed in-process services. JSON is only a storage/external protocol detail.
mod addon_launch;
mod addon_paths;
pub mod appimage;
pub mod artwork_thumbnails;
pub mod addons;
pub mod background;
pub mod chosen_image;
pub mod color;
pub mod copies;
pub mod cover_actions;
pub mod details_workspace;
pub mod execution;
mod external_settings;
pub mod steam_setup;
pub mod winetricks;
mod wine_tool_launch;
pub mod full_screen;
pub mod gamepad;
pub mod installation;
pub mod interface;
pub mod kept_picture;
mod launch_profiles;
pub mod launch_request;
mod launcher_games;
mod game_shortcuts;
pub mod library;
pub mod nav_hover;
pub mod openbattlenet;
pub mod openrgb;
pub mod pelinstall;
pub mod picture_colors;
pub mod preferences;
pub mod dock;
pub mod profile;
pub mod proton;
pub mod sidebar;
pub mod sidebar_motion;
pub mod startup;
pub mod steam_shortcut;
pub mod tooltip;

pub use peligames_core::external_launchers::keeps_runner;
pub use peligames_core::process_identity;
pub use peligames_core::{
    achievement_sound, achievements, config, game_logs, library::GameInfo, navigation_sound, neon_wave, opening, paths,
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

#[derive(Clone)]
pub struct DesktopServices {
    root: Arc<PathBuf>,
    addon_manager: Arc<peligames_core::addon_store::Manager>,
    executions: Arc<peligames_core::execution::ExecutionManager>,
    direct_log_capture: Arc<AtomicBool>,
}
impl DesktopServices {
    pub fn open(root: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        Ok(Self {
            addon_manager: Arc::new(
                peligames_core::addon_store::Manager::new(
                    root.clone(),
                    peligames_core::addon_store::ADDON_HOST_VERSION.into(),
                )
                .with_launcher(launch_request::shortcut_launcher().ok()),
            ),
            root: Arc::new(root),
            executions: Arc::new(peligames_core::execution::ExecutionManager::new()),
            direct_log_capture: Arc::new(AtomicBool::new(false)),
        })
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn artwork_thumbnail_cache_dir(&self) -> PathBuf {
        artwork_thumbnails::directory(self.root())
    }
    /// Keeps the copies of the artwork, which are made again when needed, within a size.
    pub fn prune_artwork_thumbnails(&self) {
        const LIMIT: u64 = 96 * 1024 * 1024;
        if let Err(error) = artwork_thumbnails::prune(&self.artwork_thumbnail_cache_dir(), LIMIT) {
            self.log_launcher("ERROR", &format!("Cópias das capas não limpas: {error}"));
        }
    }
    pub fn preferences(&self) -> Result<preferences::Preferences, String> {
        preferences::read(self.root())
    }
    pub fn save_preferences(&self, value: &preferences::Preferences) -> Result<(), String> {
        preferences::save(self.root(), value)
    }
    pub fn library(&self) -> Result<Vec<library::LibraryGame>, String> {
        library::read(self.root())
    }
    pub fn favorite_library_game(&self, id: &str) -> Result<Vec<library::LibraryGame>, String> {
        library::favorite(self.root(), id)
    }
    pub fn library_activity(
        &self,
        home: &std::path::Path,
    ) -> Result<Vec<library::LibraryGame>, String> {
        let mut games = self.library()?;
        library::refresh_activity(home, self.root(), &mut games);
        Ok(games)
    }
    pub fn discover_library(
        &self,
        sources: &library::Sources,
    ) -> Result<library::Snapshot, String> {
        let started = std::time::Instant::now();
        let result = library::discover(sources, self.root());
        match &result {
            Ok(snapshot) => {
                let missing_covers = snapshot
                    .games
                    .iter()
                    .filter(|game| game.info.cover_url.is_none())
                    .count();
                self.log_launcher(
                    "INFO",
                    &format!(
                        "Biblioteca carregada em {:.1} s: {} jogos ({missing_covers} sem capa)",
                        started.elapsed().as_secs_f64(),
                        snapshot.games.len()
                    ),
                );
            }
            Err(error) => {
                self.log_launcher("ERROR", &format!("Falha ao carregar biblioteca: {error}"));
            }
        }
        result
    }
    pub fn library_activity_from_sources(
        &self,
        sources: &library::Sources,
    ) -> Result<Vec<library::LibraryGame>, String> {
        let mut games = self.library()?;
        library::refresh_activity(&sources.home, &sources.peligames_config, &mut games);
        if sources.peligames_config != self.root() {
            library::refresh_activity(&sources.home, self.root(), &mut games);
        }
        Ok(games)
    }
    pub fn scan_library(&self, home: &Path) -> Result<Vec<library::LibraryGame>, String> {
        self.log_launcher(
            "INFO",
            "Varredura de jogos iniciada (Steam, Heroic e pastas manuais)",
        );
        let result = library::scan(home, self.root());
        match &result {
            Ok(games) => {
                self.log_launcher(
                    "INFO",
                    &format!("Varredura concluída: {} jogos", games.len()),
                );
            }
            Err(error) => {
                self.log_launcher("ERROR", &format!("Falha na varredura de jogos: {error}"));
            }
        }
        result
    }
    pub fn validate_existing_game(
        &self,
        request: &peligames_core::installation_validation::InstallationRequest,
    ) -> Result<peligames_core::installation_validation::ValidatedInstallation, String> {
        peligames_core::installation_validation::validate_add(request)
    }
    pub fn add_library_entry(
        &self,
        game: library::LibraryGame,
    ) -> Result<Vec<library::LibraryGame>, String> {
        let name = game.info.name.clone();
        let id = game.id().to_owned();
        let result = library::add(self.root(), game);
        self.log_result(&format!("Adição à biblioteca ({name}, {id})"), &result);
        result
    }
    pub fn remove_library_entry(&self, id: &str) -> Result<Vec<library::LibraryGame>, String> {
        let result = library::remove(self.root(), id);
        self.log_result(&format!("Remoção da biblioteca ({id})"), &result);
        result
    }
}

#[cfg(test)]
mod tests;

pub mod connections;

pub mod details_settings;

pub mod maintenance;

pub mod monitoring;

pub mod library_overrides;

pub mod library_recovery;

pub mod game_details;

pub mod game_overlay;

pub mod credits;
pub mod launcher_updates;
pub mod matrix;
pub mod notifications;
pub mod uninstall;
pub mod window_size;

mod banners;

mod platform_memory;

pub mod reports;

pub mod storage;
