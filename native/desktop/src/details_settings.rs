//! Thin desktop facade for per-game Performance, Options, Advanced, Executable choices, Wine tools, Shortcuts, and Reset.

use crate::{
    DesktopServices,
    installation::{self, Entry},
    library::{LibraryGame, Sources},
};
pub use peligames_core::{
    advanced_settings::{
        AdvancedSettings, GamescopeSettings, LaunchWrapper, OptionChoice, OptionSpec,
        catalog as advanced_option_catalog, valid_dll_overrides,
    },
    game_profiles::ProfileKind,
    game_reset::Section as ResetSection,
    game_settings::{EntrySettings, LauncherShortcut, ProfileOptions, SettingsInstalledEntry},
    launch_profiles::Export as PeliRunExport,
};
use peligames_core::{
    executable_icon, execution, game_settings, installation_records, installation_validation, paths, umu_manager,
    uninstall,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub fn validate_prefix_path(value: &str) -> Result<PathBuf, String> {
    uninstall::resolve_prefix(value, true)
}

pub fn validate_executable_path(value: &str) -> Result<PathBuf, String> {
    installation_validation::validate_executable(value)
}

fn index(root: &Path) -> PathBuf {
    paths::layout::join(root, "installed-destinations.json")
}

fn entry_to_library_game(entry: SettingsInstalledEntry) -> Result<LibraryGame, String> {
    let raw: Entry =
        serde_json::from_value(serde_json::to_value(entry).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    Ok(installation::view(raw))
}

fn find_registered_entry(root: &Path, path: &str) -> Result<SettingsInstalledEntry, String> {
    let idx = index(root);
    let Some((_, record)) = installation_records::record_of_at::<
        AdvancedSettings,
        installation::GameProfile,
        ProfileKind,
    >(&idx, path)?
    else {
        return Err("Entrada não registrada na biblioteca PeliGames.".into());
    };
    record
        .entries
        .into_iter()
        .find(|entry| entry.path == path)
        .ok_or_else(|| "Entrada não registrada na biblioteca PeliGames.".into())
}

impl DesktopServices {
    pub fn game_advanced_settings(
        &self,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<AdvancedSettings, String> {
        let meta = self.game_metadata(sources, game)?;
        if meta.advanced.is_null() {
            return Ok(AdvancedSettings::default());
        }
        serde_json::from_value(meta.advanced).map_err(|e| format!("Configurações inválidas: {e}"))
    }

    pub fn update_game_settings(&self, settings: EntrySettings) -> Result<LibraryGame, String> {
        let idx = index(self.root());
        let updated =
            game_settings::update_settings_at(&idx, settings, execution::prefix_in_use)?;
        entry_to_library_game(updated)
    }

    pub fn runner_capabilities(&self, proton: &Path) -> BTreeMap<String, String> {
        AdvancedSettings::runner_issues(proton)
    }

    pub fn executable_choices(&self, path: &str) -> Result<Vec<LibraryGame>, String> {
        let idx = index(self.root());
        game_settings::executable_choices_at(&idx, path)?
            .into_iter()
            .map(entry_to_library_game)
            .collect()
    }

    pub fn choose_executable(&self, path: &str) -> Result<LibraryGame, String> {
        let idx = index(self.root());
        let chosen = game_settings::choose_executable_at(&idx, path)?;
        entry_to_library_game(chosen)
    }

    pub fn reset_game_details(
        &self,
        path: &str,
        section: ResetSection,
    ) -> Result<LibraryGame, String> {
        let idx = index(self.root());
        let entry = game_settings::reset_peligames_settings_at(
            &idx,
            path,
            section,
            execution::prefix_in_use,
        )?;
        entry_to_library_game(entry)
    }

    pub fn launcher_shortcuts(&self, path: &str) -> Result<Vec<LauncherShortcut>, String> {
        game_settings::launcher_shortcuts_at(&index(self.root()), path)
    }

    pub fn add_shortcut_to_library(
        &self,
        path: &str,
        id: &str,
    ) -> Result<LibraryGame, String> {
        let entry = game_settings::add_shortcut_to_library_at(&index(self.root()), path, id)?;
        entry_to_library_game(entry)
    }

    pub fn remove_shortcut_from_library(&self, path: &str, id: &str) -> Result<(), String> {
        game_settings::remove_shortcut_from_library_at(&index(self.root()), path, id)
    }

    pub fn profile_options(&self, path: &str) -> Result<ProfileOptions, String> {
        game_settings::profile_options_at(&index(self.root()), path)
    }

    pub fn set_profile_kind(
        &self,
        path: &str,
        kind: ProfileKind,
    ) -> Result<ProfileOptions, String> {
        game_settings::set_profile_kind_at(&index(self.root()), path, kind)
    }

    pub fn run_peligames_program(
        &self,
        home: &Path,
        path: &str,
        executable: &str,
        args: &[String],
    ) -> Result<Option<crate::execution::ExecutionStatus>, String> {
        let entry = find_registered_entry(self.root(), path)?;
        let prefix_path = PathBuf::from(&entry.prefix)
            .canonicalize()
            .map_err(|_| "Prefixo do jogo indisponível.")?;
        if !prefix_path.join("drive_c").is_dir() {
            return Err("O prefixo Wine ainda não foi inicializado.".into());
        }
        let exec_paths = self.execution_paths(home);
        let active_same_prefix = self
            .execution_statuses(home)?
            .into_iter()
            .filter(|status| status.active())
            .any(|status| {
                find_registered_entry(self.root(), &status.path)
                    .ok()
                    .and_then(|active_entry| Path::new(&active_entry.prefix).canonicalize().ok())
                    .is_some_and(|active_prefix| active_prefix == prefix_path)
            });
        if active_same_prefix || execution::prefix_in_use(&prefix_path) {
            self.executions
                .run_in_prefix(&exec_paths, path, executable, args)?;
            Ok(None)
        } else {
            self.executions
                .start_peligames_program(&exec_paths, path, Some(executable), args)
                .map(Some)
        }
    }

    pub fn launch_shortcut(
        &self,
        home: &Path,
        path: &str,
        id: &str,
    ) -> Result<Option<crate::execution::ExecutionStatus>, String> {
        let (program, args) = game_settings::shortcut_launch_at(&index(self.root()), path, id)?;
        self.run_peligames_program(home, path, &program, &args)
    }

    pub(crate) fn registered_wine_prefix(&self, path: &str) -> Result<(PathBuf, PathBuf), String> {
        let idx = index(self.root());
        let entry = find_registered_entry(self.root(), path)?;
        let roots = installation_records::destinations(&idx)?;
        let prefix = Path::new(&entry.prefix);
        uninstall::ensure_no_copy_dependents_at::<AdvancedSettings, ProfileKind>(
            &idx, &roots, prefix,
        )?;
        let proton = installation_validation::validate_proton(&entry.proton)?;
        Ok((prefix.to_path_buf(), proton))
    }

    pub fn launch_wine_tool(
        &self,
        home: &Path,
        path: &str,
        action: &str,
    ) -> Result<(), String> {
        if !matches!(
            action,
            "winecfg" | "regedit" | "explorer" | "uninstaller" | "winetricks-gui"
        ) {
            return Err("Ferramenta Wine inválida.".into());
        }
        let (prefix, proton) = self.registered_wine_prefix(path)?;
        let prefix = prefix.as_path();
        game_settings::validate_winetricks_runner(&proton, action)?;
        let exec_paths = self.execution_paths(home);
        let umu = installation_validation::runner_backend_with(&proton.to_string_lossy(), || {
            umu_manager::resolve(&exec_paths.umu_runners, &exec_paths.home, &|| false)
        })?;
        std::fs::create_dir_all(prefix).map_err(|e| e.to_string())?;
        let join = execution::prefix_in_use(prefix);
        let command =
            game_settings::prepare_wine_tool_command(&umu, &proton, prefix, action, &[], join);
        crate::wine_tool_launch::launch(command, prefix, action)
    }

    /// Icon of a desktop shortcut that starts `executable`: the program's own icon, or the
    /// PeliGames logo when it has none; the theme's game icon only if neither can be stored.
    pub(crate) fn shortcut_icon(&self, executable: &Path) -> String {
        executable_icon::shortcut_icon_at(
            executable,
            &paths::layout::join(self.root(), "icons/executables"),
        )
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "applications-games".into())
    }

    pub fn create_desktop_shortcut(
        &self,
        path: &str,
        target_dir: Option<&Path>,
    ) -> Result<PathBuf, String> {
        let entry = find_registered_entry(self.root(), path)?;
        let desktop = target_dir
            .map(Path::to_path_buf)
            .or_else(dirs::desktop_dir)
            .or_else(|| dirs::home_dir().map(|home| home.join("Desktop")))
            .ok_or("Área de trabalho indisponível.")?;
        let launcher = crate::launch_request::shortcut_launcher()?;
        let icon = self.shortcut_icon(Path::new(&entry.executable));
        game_settings::write_desktop_shortcut_at(
            &desktop,
            &entry.name,
            &entry.path,
            &launcher,
            &icon,
        )
    }

    pub fn export_pelirun_profile(
        &self,
        name: &str,
        installation_path: &Path,
        advanced: &AdvancedSettings,
    ) -> Result<PeliRunExport, String> {
        peligames_core::launch_profiles::export_launch_profile(name, installation_path, advanced)
    }

    pub fn export_pelirun_profile_in(
        &self,
        root: &Path,
        helper_bytes: Option<&[u8]>,
        name: &str,
        installation_path: &Path,
        advanced: &AdvancedSettings,
    ) -> Result<PeliRunExport, String> {
        peligames_core::launch_profiles::export_launch_profile_at(
            root,
            helper_bytes,
            name,
            installation_path,
            advanced,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installation::InstallationRequest;
    use std::fs;

    fn mz_exe(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"MZ").unwrap();
    }

    #[test]
    fn desktop_settings_reset_executable_choice_and_shortcut_work() {
        let root = std::env::temp_dir().join(format!(
            "peligames-desktop-settings-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let app = root.join("app");
        let home = root.join("home");
        let runner = root.join("wine");
        fs::create_dir_all(runner.join("bin")).unwrap();
        fs::write(runner.join("bin/wine"), b"#!/bin/sh\nexit 0\n").unwrap();
        fs::write(runner.join("bin/wineserver"), b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(runner.join("bin/wine"), fs::Permissions::from_mode(0o755))
                .unwrap();
            fs::set_permissions(
                runner.join("bin/wineserver"),
                fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }
        let exe1 = root.join("bin/Game.exe");
        let exe2 = root.join("bin/Alt.exe");
        mz_exe(&exe1);
        mz_exe(&exe2);

        let services = DesktopServices::open(app.clone()).unwrap();
        let added = services
            .add_existing_game(InstallationRequest {
                directory: root.join("dest").to_string_lossy().into_owned(),
                executable: exe1.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                name: "Test Title".into(),
                cover_url: None,
            })
            .unwrap();
        let game = added
            .into_iter()
            .find(|g| g.info.name == "Test Title")
            .unwrap();
        let sources = Sources {
            home: home.clone(),
            peligames_config: app,
        };
        let mut settings = services.game_advanced_settings(&sources, &game).unwrap();
        settings.mangohud_fps_limit = Some(120);
        settings.launch_options = Some("DXVK_HUD=1 %command%".into());

        let updated = services
            .update_game_settings(EntrySettings {
                path: game.id().to_string(),
                name: "Updated Title".into(),
                proton: runner.to_string_lossy().into_owned(),
                executable: exe2.to_string_lossy().into_owned(),
                prefix: None,
                advanced: Some(settings),
            })
            .unwrap();
        assert_eq!(updated.info.name, "Updated Title");
        let saved = services.game_advanced_settings(&sources, &updated).unwrap();
        assert_eq!(saved.mangohud_fps_limit, Some(120));
        assert_eq!(saved.launch_options.as_deref(), Some("DXVK_HUD=1 %command%"));

        let reset = services
            .reset_game_details(updated.id(), ResetSection::Overlay)
            .unwrap();
        let after_reset = services.game_advanced_settings(&sources, &reset).unwrap();
        assert_eq!(after_reset.mangohud_fps_limit, Some(120));
        assert_eq!(
            after_reset.launch_options.as_deref(),
            Some("DXVK_HUD=1 %command%")
        );

        let choices = services.executable_choices(updated.id()).unwrap();
        assert_eq!(choices.len(), 1);
        let chosen = services.choose_executable(updated.id()).unwrap();
        assert_eq!(chosen.id(), updated.id());

        let desktop_dir = root.join("Desktop");
        let shortcut = services
            .create_desktop_shortcut(updated.id(), Some(&desktop_dir))
            .unwrap();
        assert!(shortcut.is_file());
        // The fixture executable has no icon resource, so the shortcut shows the PeliGames logo
        // stored in the profile under test, never the generic theme icon.
        let icon_line = fs::read_to_string(&shortcut)
            .unwrap()
            .lines()
            .find_map(|line| line.strip_prefix("Icon=").map(str::to_owned))
            .unwrap();
        let icon = PathBuf::from(icon_line);
        assert!(icon.starts_with(services.root()), "{icon:?}");
        assert!(icon.is_file());

        let tool_err = services
            .run_peligames_program(&home, updated.id(), exe1.to_str().unwrap(), &[])
            .unwrap_err();
        assert!(tool_err.contains("não foi inicializado"), "{tool_err}");

        let prefix_dir = PathBuf::from(updated.prefix.as_deref().unwrap());
        fs::create_dir_all(prefix_dir.join("drive_c")).unwrap();
        services.set_direct_log_capture(true);
        // The FPS limit is applied by a host tool that this fixture does not provide.
        let mut advanced = services.game_advanced_settings(&sources, &updated).unwrap();
        advanced.mangohud_fps_limit = None;
        services
            .update_game_settings(EntrySettings {
                path: updated.id().to_string(),
                name: "Updated Title".into(),
                proton: runner.to_string_lossy().into_owned(),
                executable: exe2.to_string_lossy().into_owned(),
                prefix: None,
                advanced: Some(advanced),
            })
            .unwrap();
        let status = services
            .run_peligames_program(&home, updated.id(), exe1.to_str().unwrap(), &[])
            .unwrap()
            .expect("should start a tracked session when prefix is idle");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if services
                .execution_statuses(&home)
                .unwrap()
                .iter()
                .find(|s| s.id == status.id)
                .is_some_and(|s| !s.active())
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }

        let _ = fs::remove_dir_all(&root);
    }
}
