use super::*;
use crate::{details_settings::EntrySettings, installation::InstallationRequest};
use peligames_addon_kit::{
    manifest::{Capability, Manifest},
    package,
};
use peligames_core::{
    addon_store::Operation, execution_registry, launch_profiles::profile_io::universal,
    library::GameInfo,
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
        let mut manifest: Manifest = serde_json::from_str(include_str!(
            "../../../../../addons/_infra/template/manifest.json"
        ))
        .unwrap();
        manifest.id = id.into();
        manifest.name = format!("{id} name");
        manifest.category = Some(peligames_addon_kit::manifest::Category::FrameGeneration);
        manifest.contributions.clear();
        manifest.entrypoints.ui = None;
        if launches {
            manifest.capabilities.push(Capability::NativeLaunch);
        }
        let payload = self.base.path().join(format!("payload-{id}"));
        fs::create_dir_all(payload.join("bin")).unwrap();
        fs::write(payload.join("LICENSE"), "GPL-3.0-only fixture").unwrap();
        fs::write(payload.join("bin/example-service"), "#!/bin/sh\n").unwrap();
        let bytes = package::pack(manifest, &payload).unwrap();
        let file = self.base.path().join(format!("{id}.pg"));
        fs::write(&file, &bytes).unwrap();
        self.run(Operation::Import(file, package::digest(&bytes)));
        self.run(Operation::Enable(id.into(), true));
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
    let script = f.host.root().join("components/FrameGeneration/profiles/old-game.sh");
    fs::create_dir_all(script.parent().unwrap()).unwrap();
    let saved = json!({"backend": "frames", "enabled": true, "overlay_enabled": true});
    fs::write(script.with_extension("json"), saved.to_string()).unwrap();
    for game in [f.game(), f.external()] {
        let meta = f.host.game_metadata(&f.sources, &game).unwrap();
        let old = serde_json::from_value(json!({
            "schema_version": 2,
            "wrappers": [{"program": script, "arguments": "", "enabled": true}],
        }))
        .unwrap();
        f.host.save_launch_settings(&f.sources, &game, meta, old).unwrap();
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
