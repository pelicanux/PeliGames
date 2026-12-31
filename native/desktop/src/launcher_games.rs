//! Games that a launcher of the library installed: opening them and choosing which ones are shown.
use crate::{
    DesktopServices,
    details_settings::{entry_to_library_game, find_registered_entry, index},
    execution::ExecutionStatus,
    library::LibraryGame,
};
use peligames_core::{
    advanced_settings::AdvancedSettings,
    execution::{ExecutionPaths, prefix_in_use},
    external_launchers::needs_environment,
    game_installation::{launcher_recipes, moved_launcher_program},
    game_profiles::ProfileKind,
    game_settings::SettingsInstalledEntry,
    installation_records,
    launcher_games::{self, LauncherShortcut, ProfileOptions},
};
use std::{collections::BTreeMap, path::Path};

impl DesktopServices {
    /// The launchers that can be installed and already are: the path in the library of each, by
    /// recipe. How it was installed does not matter, only where its program is.
    pub fn installed_launchers(&self) -> Result<BTreeMap<String, String>, String> {
        let recipes = launcher_recipes()?;
        let mut installed = BTreeMap::new();
        for entry in self.installation_records()?.into_iter().flat_map(|record| record.entries) {
            if entry.shortcut.is_some() || entry.prefix.trim().is_empty() {
                continue;
            }
            for recipe in &recipes {
                // An update of the launcher may have moved the program, never renamed it.
                let name = Path::new(&entry.executable).file_name();
                let program = recipe.executable.find(Path::new(&entry.prefix));
                if program.is_some_and(|program| program.file_name() == name) {
                    installed.entry(recipe.id.clone()).or_insert_with(|| entry.path.clone());
                }
            }
        }
        Ok(installed)
    }

    pub fn launcher_shortcuts(&self, path: &str) -> Result<Vec<LauncherShortcut>, String> {
        launcher_games::shortcuts_at(&index(self.root()), path)
    }

    pub fn add_shortcut_to_library(&self, path: &str, id: &str) -> Result<LibraryGame, String> {
        entry_to_library_game(launcher_games::add_at(&index(self.root()), path, id)?)
    }

    pub fn remove_shortcut_from_library(&self, path: &str, id: &str) -> Result<(), String> {
        launcher_games::remove_at(&index(self.root()), path, id)
    }

    pub fn profile_options(&self, path: &str) -> Result<ProfileOptions, String> {
        launcher_games::profile_options_at(&index(self.root()), path)
    }

    pub fn set_profile_kind(
        &self,
        path: &str,
        kind: Option<ProfileKind>,
    ) -> Result<ProfileOptions, String> {
        launcher_games::set_profile_kind_at(&index(self.root()), path, kind)
    }

    pub fn launch_shortcut(
        &self,
        home: &Path,
        path: &str,
        id: &str,
    ) -> Result<Option<ExecutionStatus>, String> {
        let (program, args) = launcher_games::launch_at(&index(self.root()), path, id)?;
        self.run_peligames_program(home, path, &program, &args)
    }

    /// Whether something is running in the prefix, opened here or not.
    pub(crate) fn prefix_active(&self, home: &Path, prefix: &Path) -> Result<bool, String> {
        let same = |path: &str| {
            find_registered_entry(self.root(), path)
                .ok()
                .and_then(|entry| Path::new(&entry.prefix).canonicalize().ok())
                .is_some_and(|active| active == prefix)
        };
        let statuses = self.execution_statuses(home)?;
        Ok(statuses.iter().any(|status| status.active() && same(&status.path))
            || prefix_in_use(prefix))
    }

    /// A launcher and its games share a prefix, so each of them also opens while another is open.
    pub(crate) fn start_registered(
        &self,
        home: &Path,
        paths: &ExecutionPaths,
        path: &str,
    ) -> Result<Option<ExecutionStatus>, String> {
        let entry = find_registered_entry(self.root(), path)?;
        let own_session = self
            .execution_statuses(home)?
            .iter()
            .any(|status| status.active() && status.path == path);
        let launcher = self.launcher_sharing(&entry)?;
        if let Some(launcher) = launcher.filter(|_| !own_session)
            && let Ok(prefix) = Path::new(&entry.prefix).canonicalize()
            && self.prefix_active(home, &prefix)?
        {
            // The launcher that is open starts the game with what it was opened with.
            if entry.path != launcher.path
                && settings(&entry) != settings(&launcher)
                && needs_environment(&entry.advanced, self.root())?
            {
                return Err(format!(
                    "Feche {} antes de abrir este jogo, para que os ajustes dele sejam aplicados.",
                    launcher.name
                ));
            }
            let registered = Path::new(&entry.executable);
            let program = moved_launcher_program(&prefix, registered)
                .map_or(entry.executable.clone(), |moved| moved.to_string_lossy().into_owned());
            self.executions.run_in_prefix(paths, path, &program, &entry.launch_arguments)?;
            return Ok(None);
        }
        self.executions.start_peligames_program(paths, path, None, &[]).map(Some)
    }

    /// The launcher whose prefix this entry shares with others, itself included.
    fn launcher_sharing(
        &self,
        entry: &SettingsInstalledEntry,
    ) -> Result<Option<SettingsInstalledEntry>, String> {
        let record = installation_records::record_of_at::<
            AdvancedSettings,
            crate::installation::GameProfile,
            ProfileKind,
        >(&index(self.root()), &entry.path)?;
        let Some((_, record)) = record else { return Ok(None) };
        let entries: Vec<_> =
            record.entries.into_iter().filter(|other| other.prefix == entry.prefix).collect();
        if !entries.iter().any(|other| other.shortcut.is_some()) {
            return Ok(None);
        }
        Ok(entries.into_iter().find(|other| other.shortcut.is_none()))
    }
}

fn settings(entry: &SettingsInstalledEntry) -> Option<serde_json::Value> {
    serde_json::to_value(&entry.advanced).ok()
}

#[cfg(test)]
mod tests {
    use crate::{
        DesktopServices, installation::InstallationRequest, library::Sources,
        uninstall::UninstallTarget,
    };
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::Path,
        time::{Duration, Instant},
    };

    fn wait(until: impl Fn() -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end {
            if until() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        false
    }

    #[test]
    fn a_game_of_a_launcher_arrives_opens_beside_it_and_only_leaves_the_library() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path().canonicalize().unwrap();
        let (home, app, opened) = (root.join("home"), root.join("config"), root.join("opened"));
        let runner = root.join("runner");
        fs::create_dir_all(runner.join("bin")).unwrap();
        fs::create_dir_all(&home).unwrap();
        let wine = runner.join("bin/wine");
        fs::write(&wine, format!("#!/bin/sh\necho \"$@\" >> '{}'\nsleep 3\n", opened.display()))
            .unwrap();
        fs::set_permissions(&wine, fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(runner.join("bin/wineserver"), fs::Permissions::from_mode(0o755))
            .unwrap();
        let program = root.join("Epic.exe");
        fs::write(&program, "MZ").unwrap();
        let services = DesktopServices::open(app.clone()).unwrap();
        services.set_direct_log_capture(true);
        let launcher = services
            .add_existing_game(InstallationRequest {
                name: "Epic".into(),
                directory: root.join("Epic").to_string_lossy().into_owned(),
                executable: program.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap()
            .remove(0);
        let sources = Sources { home: home.clone(), peligames_config: app };
        let prefix = Path::new(launcher.prefix.as_deref().unwrap());
        let folder = prefix.join("drive_c/Games/Control");
        let record = prefix.join("drive_c/ProgramData/Epic/EpicGamesLauncher/Data/Manifests");
        let system = prefix.join("drive_c/windows/system32");
        for path in [&folder, &record, &system] {
            fs::create_dir_all(path).unwrap();
        }
        fs::write(system.join("start.exe"), "MZ").unwrap();
        fs::write(folder.join("Control.exe"), "MZ").unwrap();
        assert!(services.discover_library(&sources).unwrap().added.is_empty());
        fs::write(
            record.join("1.item"),
            r#"{"DisplayName":"Control","AppName":"Calluna","InstallLocation":"C:\\Games\\Control","LaunchExecutable":"Control.exe"}"#,
        )
        .unwrap();
        let found = services.discover_library(&sources).unwrap();
        assert_eq!(found.added, ["Control"]);
        let game = found.games.iter().find(|game| game.info.name == "Control").unwrap();
        assert_eq!(game.directory.as_deref(), folder.to_str());
        assert_eq!(game.category, None);

        // What the launcher installed is not the launcher.
        assert!(services.installed_launchers().unwrap().is_empty());
        let ubisoft = prefix.join("drive_c/Program Files (x86)/Ubisoft/Ubisoft Game Launcher");
        fs::create_dir_all(&ubisoft).unwrap();
        let ubisoft = ubisoft.join("UbisoftConnect.exe");
        fs::write(&ubisoft, "MZ").unwrap();
        assert!(services.installed_launchers().unwrap().is_empty());

        // The game opens while the launcher is open, in the same prefix.
        let lines = |text: &str| fs::read_to_string(&opened).unwrap_or_default().contains(text);
        services.start_game(&home, &launcher).unwrap().expect("a session");
        assert!(wait(|| lines("Epic.exe")));
        assert!(services.start_game(&home, game).unwrap().is_none());
        assert!(wait(|| lines("com.epicgames.launcher://apps/Calluna")));
        // What only its own command can carry needs the launcher closed.
        let mut settings = services.game_advanced_settings(&sources, game).unwrap();
        settings.launch_options = Some("DXVK_HUD=1 %command%".into());
        let update = crate::details_settings::EntrySettings {
            advanced: Some(settings),
            prefix: None,
            path: game.id().into(),
            name: "Control".into(),
            proton: runner.to_string_lossy().into_owned(),
            executable: game.executable.clone().unwrap(),
        };
        services.update_game_settings(update).unwrap();
        assert!(services.start_game(&home, game).unwrap_err().contains("Epic"));
        assert!(wait(|| services.execution_statuses(&home).unwrap().iter().all(|s| !s.active())));

        let target = services.uninstall_target(game).unwrap();
        assert!(matches!(target, UninstallTarget::PeliGames { library_only: true, .. }));
        let target = services.uninstall_target(&launcher).unwrap();
        assert!(matches!(target, UninstallTarget::PeliGames { library_only: false, .. }));
        fs::remove_file(record.join("1.item")).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        let left = services.discover_library(&sources).unwrap().games;
        assert_eq!(left.iter().map(|g| g.info.name.as_str()).collect::<Vec<_>>(), ["Epic"]);
    }
}
