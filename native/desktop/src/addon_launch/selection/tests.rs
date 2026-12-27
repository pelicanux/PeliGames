use super::*;
use crate::{details_settings::{EntrySettings, ResetSection}, installation::InstallationRequest};
use peligames_addon_kit::{
    fixture,
    manifest::{Capability, Category},
    package,
};
use peligames_core::{
    addon_store::Operation, execution_registry, external_launchers::lutris_fixture,
    launch_profiles::profile_io::universal, library::GameInfo, paths::layout,
};
use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt, path::Path, sync::Arc};

struct Fixture {
    base: tempfile::TempDir,
    host: DesktopServices,
    sources: Sources,
}

impl Fixture {
    fn new() -> Self {
        let base = tempfile::tempdir().unwrap();
        let config = base.path().join("config");
        Self {
            host: DesktopServices::open(config.clone()).unwrap(),
            sources: Sources {
                home: base.path().join("home"),
                peligames_config: config,
            },
            base,
        }
    }
    /// A Windows game registered by the launcher, opened from a folder with spaces.
    fn game(&self) -> LibraryGame {
        let runner = self.base.path().join("runner");
        fs::create_dir_all(&runner).unwrap();
        fs::write(runner.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(runner.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
        let folder = self.base.path().join("games/fixture");
        let executable = self.base.path().join("With Space/game.exe");
        fs::create_dir_all(executable.parent().unwrap()).unwrap();
        fs::write(&executable, b"MZ\x90\0").unwrap();
        let text = |path: &Path| path.to_string_lossy().into_owned();
        self.host
            .add_existing_game(InstallationRequest {
                name: "Fixture Game".into(),
                directory: text(&folder),
                executable: text(&executable),
                proton: text(&runner),
                cover_url: None,
            })
            .unwrap();
        self.host.library().unwrap().remove(0)
    }
    fn external(&self) -> LibraryGame {
        let folder = self.base.path().join("games/External");
        fs::create_dir_all(&folder).unwrap();
        let mut game = LibraryGame::from_info(GameInfo {
            name: "External".into(),
            path: folder.to_string_lossy().into_owned(),
            launcher: "Faugus".into(),
            app_id: Some("fixture".into()),
            cover_url: None,
        });
        game.external_id = Some("Faugus:native:fixture".into());
        game
    }
    fn run(&self, operation: Operation) {
        self.host.addon_operation(operation, Arc::new(|_| {})).unwrap();
    }
    fn install(&self, id: &str, launches: bool) {
        let mut manifest = fixture::manifest(id);
        manifest.category = Some(Category::FrameGeneration);
        if launches {
            manifest.capabilities.push(Capability::NativeLaunch);
        }
        let bytes = fixture::pack(manifest, "#!/bin/sh\n");
        let file = self.base.path().join(format!("{id}.pg"));
        fs::write(&file, &bytes).unwrap();
        self.run(Operation::Import(file, package::digest(&bytes)));
        self.run(Operation::Enable(id.into(), true));
    }
    /// Leaves the game as a version that still used wrapper scripts did.
    fn old_script(&self, id: &str, game: &LibraryGame) -> PathBuf {
        let script = self.host.root().join("components/FrameGeneration/profiles/old-game.sh");
        fs::create_dir_all(script.parent().unwrap()).unwrap();
        let saved = json!({"backend": id, "enabled": true, "overlay_enabled": true});
        fs::write(script.with_extension("json"), saved.to_string()).unwrap();
        let meta = self.host.game_metadata(&self.sources, game).unwrap();
        let old = serde_json::from_value(json!({
            "schema_version": 2,
            "wrappers": [{"program": script, "arguments": "", "enabled": true}],
        }))
        .unwrap();
        self.host.save_launch_settings(&self.sources, game, meta, old).unwrap();
        script
    }
    fn select(&self, id: &str, game: &LibraryGame, enabled: bool) -> Result<(), String> {
        let answer = json!({"enabled": enabled, "data": {"multiplier": 2}});
        self.host.select_addon_launch(id, &self.sources, game, &answer)
    }
    fn context(&self, id: &str, game: &LibraryGame) -> Launch {
        self.host.addon_launch_context(id, &self.sources, game).unwrap()
    }
}

#[test]
fn choices_are_saved_with_the_game_and_only_one_generator_stays_on() {
    let f = Fixture::new();
    f.install("first", true);
    f.install("second", true);
    for game in [f.game(), f.external()] {
        let before = f.context("first", &game);
        assert!(before.supported);
        assert!(before.selection.is_none() && before.competing.is_empty());

        f.select("first", &game, true).unwrap();
        let own = f.context("first", &game).selection.unwrap();
        assert!(own.enabled);
        assert_eq!(own.data["multiplier"], 2);
        assert_eq!(f.context("second", &game).competing, ["first name"]);

        f.select("second", &game, true).unwrap();
        assert!(!f.context("first", &game).selection.unwrap().enabled);
        assert_eq!(f.context("first", &game).competing, ["second name"]);

        f.select("second", &game, false).unwrap();
        let kept = f.context("second", &game).selection.unwrap();
        assert!(!kept.enabled);
        assert_eq!(kept.data["multiplier"], 2);
    }
}

#[test]
fn the_context_describes_the_game_and_the_settings_that_matter() {
    let f = Fixture::new();
    f.install("frames", true);
    let game = f.game();
    let meta = f.host.game_metadata(&f.sources, &game).unwrap();
    let mut advanced = f.host.game_advanced_settings(&f.sources, &game).unwrap();
    advanced.gamescope.enable_limiter = true;
    advanced.gamescope.fps = 60;
    advanced.mangohud_enabled = Some(true);
    advanced.options.insert("gamemode".into(), true);
    f.host.save_launch_settings(&f.sources, &game, meta, advanced).unwrap();
    let launch = f.context("frames", &game);
    assert!(launch.gamescope && launch.monitoring && !launch.flatpak);
    assert_eq!(launch.options, ["gamemode", "mangohud"]);
    assert!(launch.executable.windows);
    assert_eq!(launch.graphics_devices, graphics_devices());
    let folder = f.base.path().join("With Space").canonicalize().unwrap();
    assert_eq!(launch.directory.unwrap().canonicalize().unwrap(), folder);
}

#[test]
fn an_old_script_reaches_the_addon_as_the_choice_it_really_is() {
    let f = Fixture::new();
    f.install("frames", true);
    f.install("other", true);
    for game in [f.game(), f.external()] {
        let script = f.old_script("frames", &game);
        let launch = f.context("frames", &game);
        let own = launch.selection.unwrap();
        assert!(own.enabled);
        assert_eq!(own.data["legacy_profile"], script.to_str().unwrap());
        assert!(launch.competing.is_empty());
        assert_eq!(f.context("other", &game).competing, ["frames name"]);
        // Asking changes nothing; the first choice does, and keeps the overlay of the script.
        let settings = || f.host.game_advanced_settings(&f.sources, &game).unwrap();
        assert_eq!(settings().wrappers.len(), 1);
        f.select("frames", &game, true).unwrap();
        assert!(settings().wrappers.is_empty());
        assert_eq!(settings().overlay_enabled, Some(true));
        assert_eq!(f.context("frames", &game).selection.unwrap().data["multiplier"], 2);
    }
}

#[test]
fn opening_a_game_logs_only_the_old_scripts_that_cannot_be_read() {
    let f = Fixture::new();
    f.install("frames", true);
    let warnings = || {
        let log = fs::read_to_string(layout::join(f.host.root(), "launcher.log"));
        log.unwrap_or_default().matches("perfil antigo que não pôde ser lido").count()
    };
    let open = |game: &LibraryGame| {
        let mut game = game.clone();
        if game.external_id.is_none() {
            return f.host.log_unreadable_scripts(&f.sources.home, &game);
        }
        // The whole route, with a launcher that nothing can open.
        game.info.launcher = "Fixture".into();
        f.host.start_game(&f.sources.home, &game).unwrap_err();
    };
    for (game, before) in [(f.game(), 0), (f.external(), 1)] {
        open(&game);
        let script = f.old_script("frames", &game);
        open(&game);
        assert_eq!(warnings(), before);
        fs::write(script.with_extension("json"), "{").unwrap();
        open(&game);
        assert_eq!(warnings(), before + 1);
        // Choosing again settles it, and the script is not lost.
        f.select("frames", &game, true).unwrap();
        open(&game);
        assert_eq!(warnings(), before + 1);
        let saved = f.host.game_advanced_settings(&f.sources, &game).unwrap();
        assert_eq!(saved.wrappers[0].program, script.to_str().unwrap());
    }
}

#[test]
fn a_screen_with_old_settings_does_not_undo_the_choice_nor_an_addon_with_an_old_name() {
    let f = Fixture::new();
    f.install("frames", true);
    for game in [f.game(), f.external()] {
        let meta = f.host.game_metadata(&f.sources, &game).unwrap();
        // What the details screen read before the add-on saved its choice.
        let mut draft = f.host.game_advanced_settings(&f.sources, &game).unwrap();
        f.select("frames", &game, true).unwrap();
        draft.options.insert("gamemode".into(), true);
        let edited = EntrySettings {
            path: game.id().into(),
            name: "New Name".into(),
            proton: meta.proton.unwrap_or_default(),
            executable: meta.executable.unwrap_or_default(),
            prefix: meta.prefix,
            advanced: Some(draft),
        };
        f.host.configure_details(&f.sources, &game, edited, None).unwrap();
        let launch = f.context("frames", &game);
        assert!(launch.selection.unwrap().enabled);
        assert_eq!(launch.options, ["gamemode"]);
        // The add-on panel still holds the game as it was before the new name.
        f.select("frames", &game, false).unwrap();
        assert!(!f.context("frames", &game).selection.unwrap().enabled);
    }
    assert_eq!(f.host.library().unwrap()[0].info.name, "New Name");
}

#[test]
fn resetting_everything_turns_the_addon_off_for_the_panel_and_the_exported_profile() {
    let f = Fixture::new();
    f.install("frames", true);
    let games = [f.game(), f.external()];
    for game in &games {
        let own = || f.context("frames", game).selection.unwrap();
        let reset = |section| f.host.reset_details(&f.sources, game, section).unwrap();
        f.select("frames", game, true).unwrap();
        reset(ResetSection::Advanced);
        assert!(own().enabled);
        reset(ResetSection::All);
        assert!(!own().enabled);
        assert_eq!(own().data["multiplier"], 2);

        f.select("frames", game, true).unwrap();
        assert!(own().enabled);
        let script = f.old_script("frames", game);
        assert!(own().enabled);
        reset(ResetSection::All);
        assert!(!own().enabled);
        assert_eq!(own().data["legacy_profile"], script.to_str().unwrap());
    }

    let game = &games[0];
    f.select("frames", game, true).unwrap();
    let id = f.host.export_pelirun_profile(&f.sources, game).unwrap().id;
    let profile = f.host.pelirun_root().unwrap().join(format!("profiles/{id}.json"));
    let exported = || {
        let saved: Value = serde_json::from_slice(&fs::read(&profile).unwrap()).unwrap();
        saved["source"]["advanced"]["addon_launch"]["frames"]["enabled"].clone()
    };
    assert_eq!(exported(), true);
    f.host.reset_details(&f.sources, game, ResetSection::All).unwrap();
    assert_eq!(exported(), false);
}

#[test]
fn a_runner_that_needs_a_download_does_not_hold_the_other_games() {
    let f = Fixture::new();
    f.install("frames", true);
    lutris_fixture::configure(&lutris_fixture::register(&f.sources.home));
    let other = f.game();
    let mut lutris = f.external();
    lutris.info.launcher = "Lutris".into();
    lutris.info.app_id = Some("42".into());
    lutris.external_id = Some("Lutris:native:42".into());
    let edited = EntrySettings {
        path: lutris.id().into(),
        name: lutris.info.name.clone(),
        proton: f.base.path().join("runner").to_string_lossy().into_owned(),
        executable: String::new(),
        prefix: None,
        advanced: Some(f.host.game_advanced_settings(&f.sources, &lutris).unwrap()),
    };
    let mut resolved = false;
    f.host
        .configure_details_with(&f.sources, &lutris, edited, None, |_, _| {
            // Another thread chooses for both games while this one would be downloading.
            let (done, chosen) = std::sync::mpsc::channel();
            let (host, sources) = (f.host.clone(), f.sources.clone());
            let games = [other.clone(), lutris.clone()];
            std::thread::spawn(move || {
                let answer = json!({"enabled": true, "data": {}});
                for game in games {
                    let _ = done.send(host.select_addon_launch("frames", &sources, &game, &answer));
                }
            });
            for _ in 0..2 {
                chosen.recv_timeout(std::time::Duration::from_secs(10)).unwrap().unwrap();
            }
            resolved = true;
            Ok("/fixture/umu-run".into())
        })
        .unwrap();
    assert!(resolved);
    // The choice made meanwhile is not lost, and the runner was saved too.
    for game in [&other, &lutris] {
        assert!(f.context("frames", game).selection.unwrap().enabled);
    }
    let meta = f.host.game_metadata(&f.sources, &lutris).unwrap();
    assert!(meta.proton.unwrap().ends_with("/runner"));
}

#[test]
fn a_running_game_an_unknown_game_or_an_addon_without_the_capability_change_nothing() {
    let f = Fixture::new();
    f.install("frames", true);
    f.install("plain", false);
    let game = f.game();
    assert!(f.select("plain", &game, true).is_err());
    assert!(f.select("missing", &game, true).is_err());

    let mut unknown = f.external();
    unknown.external_id = None;
    assert!(!f.context("frames", &unknown).supported);
    assert!(f.select("frames", &unknown, true).is_err());

    let status = execution_registry::ExecutionStatus {
        id: "4b7a4b5e-8f0a-4a53-9d3c-0c4b4d8b2f11".into(),
        path: game.id().into(),
        state: "running".into(),
        log: String::new(),
        error: None,
    };
    let registry = execution_registry::directory_at(f.host.root());
    execution_registry::publish(&registry, &status).unwrap();
    assert!(f.select("frames", &game, true).unwrap_err().contains("Feche o jogo"));
    assert!(f.context("frames", &game).selection.is_none());
}

#[test]
fn exported_profiles_are_rebuilt_only_when_a_launch_addon_changes() {
    let f = Fixture::new();
    let game = f.game();
    f.host.export_pelirun_profile(&f.sources, &game).unwrap();
    let profiles = f.host.pelirun_root().unwrap().join("profiles");
    // A value that a rebuild replaces tells whether one happened.
    let spoil = || {
        let path = profiles.join("fixture-game.json");
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        value["environment"]["SPOILED"] = json!("1");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    };
    let spoiled = || {
        let profile = universal(&profiles, "fixture-game").unwrap().unwrap();
        profile.environment.contains_key("SPOILED")
    };
    spoil();
    f.install("plain", false);
    assert!(spoiled());
    f.install("frames", true);
    assert!(!spoiled());
    spoil();
    f.run(Operation::Enable("frames".into(), false));
    assert!(!spoiled());
    f.run(Operation::Enable("frames".into(), true));
    spoil();
    f.run(Operation::Remove("frames".into()));
    assert!(!spoiled());
}
