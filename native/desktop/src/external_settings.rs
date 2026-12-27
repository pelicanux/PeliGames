//! Adapts library identities to the external-launcher settings service.
use crate::{
    DesktopServices,
    addon_launch::LOCK,
    details_settings::{AdvancedSettings, EntrySettings, ResetSection},
    library::{LibraryGame, Sources},
};
use peligames_core::{
    external_launchers::DiscoveredExternalGame,
    external_settings::{self, RunnerChange, SavedExternalSettings},
    umu_manager,
};
use std::path::{Path, PathBuf};
pub(crate) fn target(game: &LibraryGame) -> Result<DiscoveredExternalGame, String> {
    Ok(DiscoveredExternalGame {
        name: game.info.name.clone(),
        path: game.id().into(),
        directory: game.directory.clone().unwrap_or_else(|| game.id().into()),
        launcher: game.info.launcher.clone(),
        app_id: game.info.app_id.clone(),
        cover_url: game.info.cover_url.clone(),
        native_linux: game.platform.as_deref() == Some("native"),
        prefix: game.prefix.clone(),
        proton: game.proton.clone(),
        executable: game.executable.clone(),
        external_id: game
            .external_id
            .clone()
            .filter(|v| !v.is_empty())
            .ok_or("Identificação externa indisponível.")?,
        external_store: game.external_store.clone(),
        flatpak: game.flatpak,
    })
}
pub(crate) fn overlay(
    root: &Path,
    reference: &Path,
    game: &mut LibraryGame,
) -> Result<Option<SavedExternalSettings>, String> {
    let Some(id) = game.external_id.as_deref() else {
        return Ok(None);
    };
    let saved = external_settings::load_from(root, reference, id)?;
    if let Some(saved) = &saved {
        if game.info.launcher == "Steam" && !game.flatpak && saved.steam_profile_proton.is_none() {
            game.proton = saved.proton.clone();
        }
        if game.platform.as_deref() != Some("native") {
            if let Some(p) = saved
                .steam_profile_proton
                .as_ref()
                .or(saved.proton.as_ref())
            {
                game.proton = Some(p.clone());
            }
        }
        if let Some(dir) = &saved.directory {
            game.directory = Some(dir.clone());
        }
    }
    Ok(saved)
}
impl DesktopServices {
    /// Saves what a screen edited. Whether the game opens through an add-on is not part of that:
    /// the add-on may have saved it after the screen read the settings.
    pub fn configure_details(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        settings: EntrySettings,
        directory: Option<&str>,
    ) -> Result<LibraryGame, String> {
        self.configure_details_with(sources, game, settings, directory, |base, home| {
            umu_manager::resolve(base, home, &|| false)
        })
    }
    /// `resolve_umu` may download, so it runs before the lock that the other games wait for.
    pub(crate) fn configure_details_with(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        mut settings: EntrySettings,
        directory: Option<&str>,
        resolve_umu: impl FnOnce(&Path, &Path) -> Result<PathBuf, String>,
    ) -> Result<LibraryGame, String> {
        let proton = settings.proton.clone();
        let runner = if game.external_id.is_some() {
            let current = self.game_metadata(sources, game)?.proton.unwrap_or_default();
            external_settings::prepare_runner(
                self.root(),
                &sources.home,
                &target(game)?,
                &settings.advanced.clone().unwrap_or_default(),
                (proton != current).then_some(proton.as_str()),
                resolve_umu,
            )?
        } else {
            RunnerChange::default()
        };
        let _guard = LOCK.lock().map_err(|_| "Launch configuration is busy")?;
        if let Some(advanced) = &mut settings.advanced
            && let Ok(saved) = self.game_advanced_settings(sources, game)
        {
            advanced.addon_launch = saved.addon_launch;
            advanced.legacy_extensions = saved.legacy_extensions;
        }
        if game.external_id.is_none() {
            return self.update_game_settings(settings);
        }
        self.configure_external_details(
            sources,
            game,
            settings.advanced.unwrap_or_default(),
            runner,
            directory,
        )
    }
    pub fn configure_external_details(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        advanced: AdvancedSettings,
        runner: RunnerChange<'_>,
        directory: Option<&str>,
    ) -> Result<LibraryGame, String> {
        let metadata = target(game)?;
        let saved = external_settings::configure(
            self.root(),
            &sources.peligames_config,
            &sources.home,
            &self.pelirun_root()?,
            None,
            &metadata,
            advanced,
            runner,
            directory,
        )?;
        let mut updated = game.clone();
        if let Some(p) = saved.proton {
            updated.proton = Some(p);
        }
        if let Some(directory) = saved.directory {
            updated.directory = Some(directory);
        }
        // Preserve local artwork, favorites, playtime, prefix and executable from the source entry.
        Ok(updated)
    }
    pub fn reset_details(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        section: ResetSection,
    ) -> Result<LibraryGame, String> {
        let _guard = LOCK.lock().map_err(|_| "Launch configuration is busy")?;
        if game.external_id.is_none() {
            return self.reset_game_details(game.id(), section);
        }
        let current = self.game_advanced_settings(sources, game)?;
        self.configure_external_details(
            sources,
            game,
            peligames_core::game_reset::settings(current, section),
            RunnerChange::default(),
            None,
        )
    }
    pub fn create_details_shortcut(
        &self,
        game: &LibraryGame,
        target_dir: Option<&Path>,
    ) -> Result<PathBuf, String> {
        if game.external_id.is_none() {
            return self.create_desktop_shortcut(game.id(), target_dir);
        }
        let desktop = target_dir
            .map(Path::to_path_buf)
            .or_else(dirs::desktop_dir)
            .or_else(|| dirs::home_dir().map(|h| h.join("Desktop")))
            .ok_or("Área de trabalho indisponível.")?;
        let identity = format!(
            "external:{}",
            game.external_id
                .as_deref()
                .ok_or("Identificação externa ausente.")?
        );
        peligames_core::desktop_shortcuts::write_at(
            &desktop,
            &game.info.name,
            &identity,
            &crate::launch_request::shortcut_launcher()?,
            &self.shortcut_icon(&external_executable(game).unwrap_or_default()),
        )
    }
    pub fn run_details_program(
        &self,
        home: &Path,
        game: &LibraryGame,
        executable: &str,
    ) -> Result<Option<crate::execution::ExecutionStatus>, String> {
        if game.external_id.is_none() {
            return self.run_peligames_program(home, game.id(), executable, &[]);
        }
        let (prefix, proton, backend) = resolve_external_prefix_runner(self, home, game)?;
        let prefix = prefix
            .canonicalize()
            .map_err(|_| "Prefixo do jogo indisponível.")?;
        if !prefix.join("drive_c").is_dir() {
            return Err("O prefixo Wine ainda não foi inicializado.".into());
        }
        let executable_path =
            peligames_core::installation_validation::validate_executable(executable)?;
        let wine = peligames_core::installation_validation::native_wine(&proton);
        let mut command = std::process::Command::new(wine.as_deref().unwrap_or(&backend));
        peligames_mod_config::process::host_environment(&mut command);
        let extension = executable_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if extension == "msi" {
            command.arg("msiexec").arg("/i");
        }
        command.arg(&executable_path);
        command.current_dir(
            executable_path
                .parent()
                .ok_or("Diretório do executável indisponível.")?,
        );
        command
            .env("WINEPREFIX", &prefix)
            .env("PROTONPATH", &proton)
            .env("GAMEID", "umu-default")
            .env("STORE", "none")
            .env(
                "PROTON_VERB",
                if peligames_core::execution::prefix_in_use(&prefix) {
                    "runinprefix"
                } else {
                    "waitforexitandrun"
                },
            )
            .env("PROTON_LOG", "0")
            .env_remove("UMU_NO_PROTON")
            .env_remove("UMU_NO_RUNTIME")
            .stdin(std::process::Stdio::null());
        if wine.is_some() {
            peligames_core::installation_validation::wine_environment(&mut command, &proton, &prefix);
        }
        let mut child = command
            .spawn()
            .map_err(|e| format!("Não foi possível abrir o programa: {e}"))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(None)
    }

    pub fn launch_details_wine_tool(
        &self,
        home: &Path,
        game: &LibraryGame,
        action: &str,
    ) -> Result<(), String> {
        if game.external_id.is_none() {
            return self.launch_wine_tool(home, game.id(), action);
        }
        if !matches!(
            action,
            "winecfg" | "regedit" | "explorer" | "uninstaller" | "winetricks-gui"
        ) {
            return Err("Ferramenta Wine inválida.".into());
        }
        let (prefix, proton, backend) = resolve_external_prefix_runner(self, home, game)?;
        peligames_core::game_settings::validate_winetricks_runner(&proton, action)?;
        let command = peligames_core::game_settings::prepare_wine_tool_command(
            &backend,
            &proton,
            &prefix,
            action,
            &[],
            peligames_core::execution::prefix_in_use(&prefix),
        );
        crate::wine_tool_launch::launch(command, &prefix, action)
    }
}

/// The program whose icon stands for an external game: the one its launcher reports, or the
/// likeliest in the installation folder when the launcher, such as Steam, names none.
fn external_executable(game: &LibraryGame) -> Option<PathBuf> {
    let directory = game.directory.as_deref().map(Path::new);
    if let Some(executable) = game.executable.as_deref().map(Path::new) {
        return Some(match directory {
            Some(directory) if executable.is_relative() => directory.join(executable),
            _ => executable.to_path_buf(),
        });
    }
    peligames_core::game_installation::likely_game_executable(directory?, &game.info.name)
}

fn resolve_external_prefix_runner(
    services: &DesktopServices,
    home: &Path,
    game: &LibraryGame,
) -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let (prefix, proton) = resolve_external_wine_prefix(services, home, game)?;
    let paths = services.execution_paths(home);
    let backend = peligames_core::installation_validation::runner_backend_with(&proton.to_string_lossy(), || {
        peligames_core::umu_manager::resolve(&paths.umu_runners, home, &|| false)
    })?;
    Ok((prefix, proton, backend))
}

pub(crate) fn resolve_external_wine_prefix(
    services: &DesktopServices,
    home: &Path,
    game: &LibraryGame,
) -> Result<(PathBuf, PathBuf), String> {
    let mut game = game.clone();
    let saved = overlay(services.root(), &home.join(".config/PeliGames"), &mut game)?;
    if game.info.launcher == "Steam"
        && saved
            .as_ref()
            .and_then(|s| s.steam_profile_proton.as_ref())
            .is_none()
        && let Some((proton, _)) = game.info.app_id.as_deref().and_then(|id| {
            external_settings::steam::selected_proton(home, game.flatpak, id)
        })
    {
        game.proton = proton;
    }
    if game.platform.as_deref() == Some("native") {
        return Err("Este jogo usa a versão nativa de Linux.".into());
    }
    let prefix = PathBuf::from(
        game.prefix
            .ok_or("Prefixo indisponível no launcher de origem.")?,
    );
    if !prefix.is_absolute() || !prefix.is_dir() {
        return Err("Prefixo indisponível no launcher de origem.".into());
    }
    let runner = game
        .proton
        .ok_or("Selecione uma versão do Proton para usar estas ferramentas.")?;
    let proton = peligames_core::installation_validation::validate_proton(&runner)?;
    Ok((prefix, proton))
}

#[cfg(test)]
mod tests {
    use super::*;
    use peligames_core::{external_settings, library::GameInfo};
    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn external_details_save_reload_and_reset_without_installation_registration() {
        let root = std::env::temp_dir().join(format!(
            "peligames-external-desktop-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(root.join("game")).unwrap();
        let _cleanup = Fixture(root.clone());
        let services = DesktopServices::open(root.join("config")).unwrap();
        let sources = Sources {
            home: root.join("home"),
            peligames_config: root.join("config"),
        };
        let mut game = LibraryGame::from_info(GameInfo {
            name: "Original title".into(),
            path: root.join("game").to_string_lossy().into_owned(),
            launcher: "Faugus".into(),
            app_id: Some("fixture".into()),
            cover_url: Some("original-cover".into()),
        });
        game.external_id = Some("Faugus:native:fixture".into());
        game.favorite = true;
        game.banner_url = Some("original-banner".into());
        game.platform = Some("windows".into());
        game.executable = Some("source.exe".into());
        let mut advanced = AdvancedSettings::default();
        advanced.launch_options = Some("FIXTURE=active".into());
        let updated = services
            .configure_details(
                &sources,
                &game,
                EntrySettings {
                    path: game.id().into(),
                    name: "must not rename".into(),
                    proton: String::new(),
                    executable: "must not replace".into(),
                    prefix: None,
                    advanced: Some(advanced),
                },
                Some(root.join("game").to_str().unwrap()),
            )
            .unwrap();
        assert_eq!(updated.info.name, game.info.name);
        assert_eq!(updated.executable, game.executable);
        assert_eq!(updated.info.cover_url, game.info.cover_url);
        assert_eq!(updated.banner_url, game.banner_url);
        assert!(updated.favorite);
        let metadata = services.game_metadata(&sources, &updated).unwrap();
        assert_eq!(
            metadata.directory.as_deref(),
            Some(root.join("game").to_str().unwrap())
        );
        assert_eq!(
            services
                .game_advanced_settings(&sources, &updated)
                .unwrap()
                .launch_options
                .as_deref(),
            Some("FIXTURE=active")
        );
        services
            .reset_details(&sources, &updated, ResetSection::Options)
            .unwrap();
        assert!(
            services
                .game_advanced_settings(&sources, &updated)
                .unwrap()
                .launch_options
                .is_none()
        );
        assert!(
            !peligames_core::paths::layout::join(services.root(), "installed-destinations.json")
                .exists()
        );
        assert!(
            external_settings::load_from(
                services.root(),
                services.root(),
                game.external_id.as_deref().unwrap()
            )
            .unwrap()
            .is_some()
        );
    }
}
