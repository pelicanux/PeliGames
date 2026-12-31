//! Real installation registrations; JSON metadata stays on disk, not in a GUI IPC bridge.
mod artwork;
pub use artwork::{DraftArtwork, GameSuggestion};
use super::{DesktopServices, GameInfo, library::LibraryGame};
use peligames_core::{
    game_installation, installation_paths, installation_records as records,
    installation_registry as registry, paths,
};
pub use peligames_core::{
    game_installation::{
        DownloadedInstaller, DropImportMode, DroppedExecutableCandidate, InstallationOutcome, LauncherDependency,
        LauncherInstallRequest, LauncherRecipe, LauncherStep,
    },
    game_profiles::{GameProfile, ProfileKind},
    game_title,
    installation_validation::{
        InstallationRequest, WINDOWS_INSTALLER_EXTENSIONS, WINDOWS_PROGRAM_EXTENSIONS,
        validate_executable as validate_windows_installer, validate_windows_program,
    },
    runners::InstalledProton,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

/// Where the games go by default, in the home folder.
pub(crate) const LIBRARY: &str = "Games/PeliGames";
/// Preserve fields whose owning feature has not been ported; never erase them.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Settings(pub BTreeMap<String, serde_json::Value>);
pub type Entry = records::InstalledEntry<Settings, GameProfile>;
pub type Record = records::InstallationRecord<Settings, GameProfile, ProfileKind>;
pub(crate) fn index(root: &Path) -> PathBuf {
    paths::layout::join(root, "installed-destinations.json")
}
pub(crate) fn view(entry: Entry) -> LibraryGame {
    // The game of a launcher opens with the program of the launcher.
    let is_launcher = entry.shortcut.is_none()
        && [&entry.prefix, &entry.directory].into_iter().any(|folder| {
            game_installation::is_launcher_prefix(Path::new(folder), Some(&entry.executable))
        });
    LibraryGame {
        info: GameInfo {
            name: entry.name,
            path: entry.path,
            app_id: None,
            cover_url: entry.cover_url.clone(),
            launcher: entry.launcher,
        },
        favorite: false,
        minutes: 0,
        last_played: 0,
        automatic_cover_url: entry.cover_url,
        banner_url: None,
        executable: Some(entry.executable.clone()),
        platform: if !entry.prefix.trim().is_empty()
            || !entry.proton.trim().is_empty()
            || ["exe", "msi", "bat"].contains(
                &std::path::Path::new(&entry.executable)
                    .extension()
                    .and_then(|v| v.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .as_str(),
            ) {
            Some("proton".into())
        } else {
            super::library::detect_game_platform(
                Path::new(&entry.directory),
                None,
                Some(&entry.executable),
            )
        },
        category: is_launcher.then(|| "Launchers".into()),
        external_id: None,
        external_store: None,
        flatpak: false,
        prefix: (!entry.prefix.trim().is_empty()).then_some(entry.prefix),
        proton: (!entry.proton.trim().is_empty()).then_some(entry.proton),
        directory: (!entry.directory.trim().is_empty()).then_some(entry.directory),
    }
}

pub(crate) fn entries_and_hidden(root: &Path) -> Result<(Vec<LibraryGame>, BTreeSet<String>), String> {
    let index = index(root);
    let mut entries = Vec::new();
    let mut hidden = BTreeSet::new();
    for directory in records::destinations(&index)? {
        if let Some(record) = registry::read::<Record>(&index, Path::new(&directory))? {
            hidden.extend(record.overrides.into_iter()
                .filter(|entry| entry.prefix.is_some() && entry.executable.is_empty())
                .map(|entry| entry.source));
            entries.extend(record.entries.into_iter().map(view));
        }
    }
    Ok((entries, hidden))
}

pub struct ExecutableCandidate {
    pub id: String,
    pub executable: String,
    pub source: Option<String>,
    pub recommended: bool,
}
impl DesktopServices {
    pub fn installation_runners(&self, home: &Path) -> Result<Vec<InstalledProton>, String> {
        let data = home.join(".local/share");
        let paths = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        peligames_core::runners::scan(
            home,
            &data,
            self.runner_root(),
            self.preferences()?.scan_steam_protons,
            paths,
        )
    }
    /// Where the game called `name` goes when no other folder is chosen. It is created only by
    /// the installation.
    pub fn default_installation_folder(&self, home: &Path, name: &str) -> Result<PathBuf, String> {
        installation_paths::free_directory(
            &home.join(LIBRARY),
            &installation_paths::folder_name(name),
            false,
        )
    }
    /// The same for a launcher. What was left of an installation that did not reach the library is
    /// taken up again.
    pub fn default_launcher_folder(&self, home: &Path, recipe: &LauncherRecipe) -> Result<PathBuf, String> {
        let left = home.join(LIBRARY).join(installation_paths::folder_name(&recipe.name));
        if game_installation::unfinished_launcher(&left, &recipe.id) {
            return Ok(left);
        }
        self.default_installation_folder(home, &recipe.name)
    }
    pub fn add_existing_game(
        &self,
        request: InstallationRequest,
    ) -> Result<Vec<LibraryGame>, String> {
        let _: Entry = records::add_at::<Settings, GameProfile, ProfileKind>(
            &index(self.root()),
            request,
        )?;
        self.library()
    }
    pub fn launcher_recipes(&self) -> Result<Vec<LauncherRecipe>, String> {
        game_installation::launcher_recipes()
    }
    pub fn install_game(
        &self,
        home: &Path,
        request: InstallationRequest,
        cancel: Arc<AtomicBool>,
    ) -> Result<(InstallationOutcome, Vec<LibraryGame>), String> {
        self.refuse_while_playing(home, "Encerre o jogo ou programa antes de instalar.")?;
        let outcome = self.run_installer(home, request, &cancel)?;
        if let Some(error) = outcome.library_error {
            return Err(error);
        }
        if outcome.entries == 0 {
            return Err(game_installation::NO_EXECUTABLE.into());
        }
        Ok((outcome, self.library()?))
    }
    pub(crate) fn run_installer(
        &self,
        home: &Path,
        request: InstallationRequest,
        cancel: &AtomicBool,
    ) -> Result<InstallationOutcome, String> {
        game_installation::run_installer_at::<Settings, GameProfile, ProfileKind>(
            &index(self.root()),
            &self.execution_paths(home),
            request,
            cancel,
        )
    }
    pub fn installation_executables(&self, directory: &Path) -> Result<Vec<ExecutableCandidate>, String> {
        let Some(record) = registry::read::<Record>(&index(self.root()), directory)? else {
            return Err("O registro da instalação não foi encontrado.".into());
        };
        Ok(record.entries.into_iter().map(|entry| ExecutableCandidate {
            id: entry.path,
            executable: entry.executable,
            source: entry.discovery_source,
            recommended: entry.recommended,
        }).collect())
    }
    pub fn install_launcher(
        &self,
        home: &Path,
        request: LauncherInstallRequest,
        cancel: Arc<AtomicBool>,
        tell: &dyn Fn(LauncherStep),
    ) -> Result<(InstallationOutcome, Vec<LibraryGame>), String> {
        self.refuse_while_playing(home, "Encerre o jogo ou programa antes de instalar.")?;
        let paths = self.execution_paths(home);
        let runtime = crate::proton::runtime()?;
        let outcome =
            game_installation::install_launcher::<Settings, GameProfile, ProfileKind>(
                &index(self.root()),
                &paths,
                request,
                &cancel,
                runtime,
                tell,
            )?;
        Ok((outcome, self.library()?))
    }
    pub fn inspect_dropped_path(
        &self,
        path: &Path,
        custom_name: &str,
        mode: DropImportMode,
    ) -> Result<Vec<DroppedExecutableCandidate>, String> {
        game_installation::inspect_dropped_executables(path, custom_name, mode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    #[test]
    fn real_registration_is_idempotent_and_recovers_its_portable_copy() {
        let root = std::env::temp_dir().join(format!(
            "peligames-registration-test-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("external-game.exe");
        std::fs::write(&exe, b"MZfixture").unwrap();
        let runner = root.join("GE-fixture");
        std::fs::create_dir(&runner).unwrap();
        std::fs::write(runner.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(
            runner.join("proton"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let service = DesktopServices::open(root.join("config/PeliGames")).unwrap();
        let destination = root.join("game-prefix");
        let request = InstallationRequest {
            name: "Fixture game".into(),
            directory: destination.to_string_lossy().into_owned(),
            executable: exe.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            cover_url: None,
        };
        let first = service.add_existing_game(request.clone()).unwrap();
        let duplicate_directory = root.join("GAME-PREFIX");
        let duplicate = InstallationRequest {
            name: "  FIXTURE GAME  ".into(),
            directory: duplicate_directory.to_string_lossy().into_owned(),
            ..request.clone()
        };
        let error = service.add_existing_game(duplicate).err().unwrap();
        assert!(error.contains("Fixture game"));
        assert!(!duplicate_directory.exists());
        assert_eq!(first.len(), 1);
        assert!(first[0].id().starts_with("peligames:"));
        assert!(destination.join("installation.json").is_file());
        assert_eq!(
            service.add_existing_game(request).unwrap()[0].id(),
            first[0].id()
        );
        std::fs::remove_file(destination.join("installation.json")).unwrap();
        assert_eq!(service.library().unwrap().len(), 1);
        assert!(destination.join("installation.json").is_file());
        assert!(
            !destination.join("drive_c").exists(),
            "registration must not execute Wine"
        );
        let manifest: Record =
            serde_json::from_slice(&std::fs::read(destination.join("installation.json")).unwrap())
                .unwrap();
        assert_eq!(manifest.entries.len(), 1);
        assert_eq!(manifest.overrides.len(), 1);
        assert_eq!(std::fs::read(&exe).unwrap(), b"MZfixture");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn installer_recommends_an_executable_and_keeps_hidden_choices_recoverable() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let service = DesktopServices::open(root.path().join("config/PeliGames")).unwrap();
        let runner = root.path().join("runner");
        std::fs::create_dir_all(runner.join("bin")).unwrap();
        std::fs::write(
            runner.join("bin/wine"),
            r#"#!/bin/sh
set -eu
[ "$1" = wineboot ] && exit 0
mkdir -p "$WINEPREFIX/drive_c/Program Files/7-Zip"
cd "$WINEPREFIX/drive_c/Program Files/7-Zip"
printf 'MZmain' > 7zFM.exe
printf 'MZ' > 7zG.exe
printf 'MZ' > 7z.exe
cat > "$WINEPREFIX/system.reg" <<'REG'
[Software\\Microsoft\\Windows\\CurrentVersion\\App Paths\\7zFM.exe]
@="C:\\Program Files\\7-Zip\\7zFM.exe"
REG
"#,
        )
        .unwrap();
        std::fs::write(runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n").unwrap();
        for bin in [runner.join("bin/wine"), runner.join("bin/wineserver")] {
            std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        let destination = root.path().join("7-Zip");
        peligames_core::installation_layout::claim(&destination).unwrap();
        let old_program = destination.join("old.exe");
        std::fs::write(&old_program, b"MZ").unwrap();
        let installer = root.path().join("setup.exe");
        std::fs::write(&installer, b"MZinstaller").unwrap();
        let (outcome, library) = service
            .install_game(
                &home,
                InstallationRequest {
                    name: "7-Zip".into(),
                    directory: destination.to_string_lossy().into_owned(),
                    executable: installer.to_string_lossy().into_owned(),
                    proton: runner.to_string_lossy().into_owned(),
                    cover_url: None,
                },
                Arc::new(AtomicBool::new(false)),
            )
            .unwrap();

        assert_eq!(outcome.entries, 3);
        let choices = service.installation_executables(&destination).unwrap();
        assert_eq!(choices.iter().filter(|entry| entry.recommended).count(), 1);
        let main = &choices[0];
        assert!(main.executable.ends_with("/7zFM.exe"));
        assert_eq!(main.source.as_deref(), Some("Registro: App Paths"));
        let alternative = choices.iter().find(|entry| entry.executable.ends_with("/7zG.exe")).unwrap();

        // The normal library cache already contains the three entries.
        crate::library::save(service.root(), &library).unwrap();
        service.choose_executable(&main.id).unwrap();
        assert_eq!(service.library().unwrap().iter().map(|game| game.id()).collect::<Vec<_>>(), vec![main.id.as_str()]);
        assert_eq!(service.executable_choices(&main.id).unwrap().len(), 3);
        assert!(choices.iter().all(|entry| Path::new(&entry.executable).is_file()));
        assert!(old_program.is_file());

        service.choose_executable(&alternative.id).unwrap();
        assert_eq!(service.library().unwrap().iter().map(|game| game.id()).collect::<Vec<_>>(), vec![alternative.id.as_str()]);
        assert_eq!(service.executable_choices(&alternative.id).unwrap().len(), 3);
    }

    #[test]
    fn nothing_is_installed_while_a_game_runs() {
        use peligames_core::execution_registry;
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let service = DesktopServices::open(root.path().join("config/PeliGames")).unwrap();
        let sessions = service.execution_paths(&home).registry;
        let id = "00000000-0000-4000-8000-000000000001";
        execution_registry::publish(
            &sessions,
            &peligames_core::execution::ExecutionStatus {
                id: id.into(),
                path: "peligames:/games/Playing.exe".into(),
                state: "running".into(),
                log: String::new(),
                error: None,
            },
        )
        .unwrap();
        let directory = root.path().join("Games/New");
        let install = || {
            let directory = directory.to_string_lossy().into_owned();
            let game = service.install_game(
                &home,
                InstallationRequest {
                    name: "New".into(),
                    directory: directory.clone(),
                    executable: "/missing/setup.exe".into(),
                    proton: "/missing".into(),
                    cover_url: None,
                },
                Arc::default(),
            );
            let launcher = service.install_launcher(
                &home,
                LauncherInstallRequest {
                    recipe_id: "ea-app".into(),
                    directory,
                    proton: "/missing".into(),
                    dependencies: Vec::new(),
                    installer_override: None,
                },
                Arc::default(),
                &|_| {},
            );
            [game.err().unwrap(), launcher.err().unwrap()]
        };
        let refusal = "Encerre o jogo ou programa antes de instalar.";
        assert_eq!(install(), [refusal, refusal]);
        assert!(!directory.exists());
        // After the game ends, only the missing files stop these requests.
        execution_registry::finish(&sessions, id);
        assert!(install().iter().all(|error| error != refusal));
    }

    #[test]
    fn desktop_installer_and_launcher_tag_library_categories() {
        let root = std::env::temp_dir().join(format!(
            "peligames-desktop-installer-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let service = DesktopServices::open(root.join("config/PeliGames")).unwrap();
        let runner = root.join("GE-fixture");
        std::fs::create_dir_all(runner.join("bin")).unwrap();
        std::fs::write(
            runner.join("bin/wine"),
            r#"#!/bin/sh
[ "$1" = wineboot ] && exit 0
case "$1" in
  *EAappInstaller.exe) program="Program Files/Electronic Arts/EA Desktop/EA Desktop/EALauncher.exe" ;;
  *) program=App/PlayTarget.exe ;;
esac
mkdir -p "$(dirname "$WINEPREFIX/drive_c/$program")"
printf 'MZ' > "$WINEPREFIX/drive_c/$program"
"#,
        )
        .unwrap();
        std::fs::write(runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n").unwrap();
        for bin in [runner.join("bin/wine"), runner.join("bin/wineserver")] {
            std::fs::set_permissions(bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let installer = root.join("setup.exe");
        std::fs::write(&installer, b"MZinstaller").unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let (game_out, lib1) = service
            .install_game(
                &home,
                InstallationRequest {
                    name: "Installed Game".into(),
                    directory: root.join("Games/Installed").to_string_lossy().into_owned(),
                    executable: installer.to_string_lossy().into_owned(),
                    proton: runner.to_string_lossy().into_owned(),
                    cover_url: None,
                },
                cancel.clone(),
            )
            .unwrap();
        assert!(game_out.executable.ends_with("PlayTarget.exe"));
        assert_eq!(lib1.len(), 1);
        assert_eq!(lib1[0].category, None);

        let installer = root.join("EAappInstaller.exe");
        std::fs::write(&installer, b"MZinstaller").unwrap();
        let steps = std::cell::RefCell::new(Vec::new());
        let (_, lib2) = service
            .install_launcher(
                &home,
                LauncherInstallRequest {
                    recipe_id: "ea-app".into(),
                    directory: root.join("Games/EA").to_string_lossy().into_owned(),
                    proton: runner.to_string_lossy().into_owned(),
                    dependencies: Vec::new(),
                    installer_override: Some(DownloadedInstaller { path: installer, ..Default::default() }),
                },
                cancel,
                &|step| steps.borrow_mut().push(step),
            )
            .unwrap();
        assert_eq!(steps.into_inner(), [LauncherStep::Preparing, LauncherStep::Setup]);
        assert_eq!(lib2.len(), 2);
        let ea = lib2.iter().find(|g| g.info.name == "EA app").unwrap();
        assert_eq!(ea.category.as_deref(), Some("Launchers"));
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod integrity_tests {
    use super::*;
    #[test]
    fn unknown_metadata_survives_registry_recovery() {
        let root = std::env::temp_dir().join(format!(
            "peligames-record-fields-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join("prefix")).unwrap();
        let directory = root.join("prefix").to_string_lossy().into_owned();
        let document = serde_json::json!({"name":"Metadata fixture","directory":directory,"prefix":directory,"proton":"/fixture/runner","installer":"","cover_url":null,"entries":[{"name":"Game","path":"peligames:fixture","directory":"/fixture","executable":"/fixture/game.exe","prefix":directory,"proton":"/fixture/runner","cover_url":null,"launcher":"PeliGames","advanced":{"schema_version":2,"future_setting":{"keep":true}},"profile":null}],"overrides":[],"baseline":[],"profile_kind":"overlay"});
        let record: Record = serde_json::from_value(document).unwrap();
        let index = index(&root.join("config/PeliGames"));
        registry::store(&index, &record).unwrap();
        std::fs::remove_file(root.join("prefix/installation.json")).unwrap();
        let read = registry::read::<Record>(&index, &root.join("prefix"))
            .unwrap()
            .unwrap();
        assert_eq!(read.entries[0].advanced.0["future_setting"]["keep"], true);
        std::fs::remove_dir_all(root).unwrap();
    }
}
