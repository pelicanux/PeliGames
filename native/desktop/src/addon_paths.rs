//! Original executable scoring and remembered destinations, outside the GPUI render pass.
use crate::{
    DesktopServices,
    library::{LibraryGame, Sources},
};
use std::path::{Path, PathBuf};
impl DesktopServices {
    pub fn addon_game_destination(
        &self,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<peligames_core::game_mod_paths::Destination, String> {
        let meta = self.game_metadata(sources, game)?;
        let root = meta
            .directory
            .or_else(|| game.directory.clone())
            .ok_or("Game directory unavailable")?;
        let config = peligames_core::config::read_launcher_config_at(self.root())?;
        let mod_config = peligames_core::config::read_mod_config_at(self.root())?;
        peligames_core::game_mod_paths::resolve(
            self.root(),
            game.external_id.as_deref().unwrap_or(game.id()),
            Path::new(&root),
            meta.executable.as_deref().or(game.executable.as_deref()),
            [&mod_config, &config].into_iter().find_map(|config| {
                config.custom_game_paths.get(game.id()).or_else(|| config.custom_game_paths.get(&game.info.name))
            }).map(String::as_str),
        )
    }
    pub fn dlssnr_menu_shortcuts(
        &self,
        game: &LibraryGame,
        directory: &Path,
    ) -> Result<std::collections::BTreeMap<String, String>, String> {
        let config = peligames_core::config::read_mod_config_at(self.root())?;
        let directory = directory.to_string_lossy();
        Ok(["optiscaler", "reshade"].into_iter().filter_map(|menu| {
            let keys = &config.game_shortcut_keys;
            keys.get(&format!("{}::menu:{menu}", game.id()))
                .or_else(|| keys.get(&format!("{directory}::menu:{menu}")))
                .or_else(|| keys.get(game.id()))
                .or_else(|| keys.get(directory.as_ref()))
                .map(|key| (menu.to_owned(), key.clone()))
        }).collect())
    }

    pub fn save_dlssnr_menu_shortcut(
        &self,
        game: &LibraryGame,
        menu: &str,
        key: &str,
    ) -> Result<(), String> {
        peligames_core::config::save_mod_menu_shortcut_at(self.root(), game.id(), menu, key)
    }

    pub fn save_addon_game_directory(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        destination: &Path,
    ) -> Result<PathBuf, String> {
        let meta = self.game_metadata(sources, game)?;
        let root = meta
            .directory
            .or_else(|| game.directory.clone())
            .ok_or("Game directory unavailable")?;
        let paths = peligames_core::game_mod_paths::save(
            self.root(),
            game.external_id.as_deref().unwrap_or(game.id()),
            Path::new(&root),
            destination,
        )?;
        paths
            .dlss_destination
            .map(PathBuf::from)
            .ok_or("Game directory unavailable".into())
    }
}
