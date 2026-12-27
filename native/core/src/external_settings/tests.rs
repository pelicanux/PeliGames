use super::*;
use crate::{
    external_launchers::{self, LaunchTarget},
    launch_profiles::profile_io,
};
use std::{os::unix::fs::PermissionsExt, path::PathBuf};
const HELPER: &[u8] = b"#!/bin/sh\nexit 0\n";
struct Fixture {
    home: PathBuf,
    root: PathBuf,
    profiles: PathBuf,
    game: DiscoveredExternalGame,
}
impl Fixture {
    fn new(launcher: &str) -> Self {
        let home =
            std::env::temp_dir().join(format!("peligames-external-{}", uuid::Uuid::new_v4()));
        let root = home.join("peligames");
        let profiles = home.join("pelirun");
        let directory = home.join("games/Fixture");
        fs::create_dir_all(&directory).unwrap();
        fs::create_dir_all(&root).unwrap();
        Self {
            game: DiscoveredExternalGame {
                name: "Fixture Game".into(),
                path: directory.to_string_lossy().into_owned(),
                directory: directory.to_string_lossy().into_owned(),
                launcher: launcher.into(),
                app_id: Some("42".into()),
                cover_url: Some("fixture-cover".into()),
                native_linux: false,
                prefix: Some(home.join("prefix").to_string_lossy().into_owned()),
                proton: None,
                executable: Some(directory.join("game.exe").to_string_lossy().into_owned()),
                external_id: format!("{launcher}:native:42"),
                external_store: None,
                flatpak: false,
            },
            home,
            root,
            profiles,
        }
    }
    fn configure(
        &self,
        advanced: AdvancedSettings,
        proton: Option<&str>,
    ) -> Result<SavedExternalSettings, String> {
        configure(
            &self.root,
            &self.root,
            &self.home,
            &self.profiles,
            Some(b"#!/bin/sh\nexit 0\n"),
            &self.game,
            advanced,
            proton,
            None,
        )
    }
    fn runner(&self, name: &str) -> PathBuf {
        let path = self.home.join(name);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(path.join("proton"), fs::Permissions::from_mode(0o700)).unwrap();
        fs::write(
            path.join("toolmanifest.vdf"),
            r#""manifest" { "commandline" "/proton %verb%" }"#,
        )
        .unwrap();
        path
    }
    fn steam(&self) -> PathBuf {
        let root = self.home.join(".local/share/Steam");
        fs::create_dir_all(root.join("config")).unwrap();
        fs::create_dir_all(root.join("userdata/1/config")).unwrap();
        fs::write(
            root.join("config/config.vdf"),
            r#""InstallConfigStore" { "Software" { "Valve" { "Steam" {} } } }"#,
        )
        .unwrap();
        fs::write(
            root.join("config/loginusers.vdf"),
            r#""users" { "76561197960265729" { "MostRecent" "1" } }"#,
        )
        .unwrap();
        let path = root.join("userdata/1/config/localconfig.vdf");
        fs::write(&path,r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" { "42" { "Other" "preserve" } "99" { "LaunchOptions" "keep" } } } } } }"#).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.home);
    }
}
#[test]
fn dxvk_hdr_reaches_external_games_only_when_enabled() {
    let f = Fixture::new("Faugus");
    let target = LaunchTarget {
        name: &f.game.name,
        path: &f.game.path,
        launcher: "Faugus",
        app_id: Some("42"),
        external_id: Some(&f.game.external_id),
        ..Default::default()
    };
    for (enabled, expected) in [(false, None), (true, Some("1".into()))] {
        let mut settings = AdvancedSettings::default();
        settings.options.insert("dxvk_hdr".into(), enabled);
        f.configure(settings, None).unwrap();
        let command = external_launchers::build_launch_command(
            &f.home,
            &f.root,
            &f.root,
            &f.root.join("umu"),
            &target,
        )
        .unwrap();
        let value = command
            .get_envs()
            .find(|(key, _)| *key == "DXVK_HDR")
            .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()));
        assert_eq!(value, expected);
    }
}

#[test]
fn lutris_gets_umu_without_blocking_steam_games_during_the_download() {
    let f = Fixture::new("Lutris");
    let data = f.home.join(".local/share/lutris");
    let config = f.home.join(".config/lutris/games/fixture.yml");
    fs::create_dir_all(&data).unwrap();
    rusqlite::Connection::open(data.join("pga.db"))
        .unwrap()
        .execute_batch(
            "CREATE TABLE games (id INTEGER, name TEXT, configpath TEXT, installed INTEGER);
             INSERT INTO games VALUES (42, 'Fixture Game', 'fixture', 1);",
        )
        .unwrap();
    let proton = f.runner("GE-Proton").to_string_lossy().into_owned();
    let change = |resolve: &dyn Fn(&Path, &Path) -> Result<PathBuf, String>| {
        configure_with(
            &f.root,
            &f.root,
            &f.home,
            &f.profiles,
            None,
            &f.game,
            AdvancedSettings::default(),
            Some(&proton),
            None,
            resolve,
        )
    };

    // A game that cannot be configured downloads nothing.
    let error = change(&|_, _| panic!("nothing to download")).unwrap_err();
    assert!(error.contains("Configuração Lutris ausente"), "{error}");

    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let before = "game:\n  exe: /fixture.exe\nwine:\n  version: old\n";
    fs::write(&config, before).unwrap();
    change(&|_, _| Err("sem conexão".into())).unwrap_err();
    assert_eq!(fs::read_to_string(&config).unwrap(), before);
    assert!(load_from(&f.root, &f.root, &f.game.external_id).unwrap().is_none());

    let steam = Fixture::new("Steam");
    change(&|base, home| {
        assert_eq!(base, paths::layout::join(&f.root, "runners/umu"));
        assert_eq!(home, f.home);
        // Other tests hold the shared lock only for moments; this download never does.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while let Err(error) = steam_setup::prepare_launch(
            &steam.root,
            &steam.root,
            &steam.home,
            &steam.profiles,
            &steam.game,
        ) {
            assert!(std::time::Instant::now() < deadline, "{error}");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Ok("/fixture/umu-run".into())
    })
    .unwrap();
    let after = fs::read_to_string(&config).unwrap();
    assert!(after.contains("/fixture/umu-run"), "{after}");
    assert!(after.contains(&proton), "{after}");
}

#[test]
fn external_settings_survive_reload_and_reach_launcher_command() {
    let mut f = Fixture::new("Faugus");
    f.game.proton = Some("/runners/chosen-in-the-source".into());
    let mut settings = AdvancedSettings::default();
    settings.launch_options = Some("FIXTURE_ENV=works".into());
    settings.overlay_enabled = Some(false);
    f.configure(settings.clone(), None).unwrap();
    let saved = load_from(&f.root, &f.root, &f.game.external_id)
        .unwrap()
        .unwrap();
    assert_eq!(saved.advanced.launch_options, settings.launch_options);
    assert_eq!(saved.advanced.overlay_enabled, Some(false));
    assert_eq!(saved.proton, None);
    let target = LaunchTarget {
        name: &f.game.name,
        path: &f.game.path,
        launcher: "Faugus",
        app_id: Some("42"),
        external_id: Some(&f.game.external_id),
        ..Default::default()
    };
    let command = external_launchers::build_launch_command(
        &f.home,
        &f.root,
        &f.root,
        &f.root.join("umu"),
        &target,
    )
    .unwrap();
    assert!(
        command
            .get_envs()
            .any(|(k, v)| k == "FIXTURE_ENV" && v.is_some_and(|v| v == "works"))
    );
    let reset = crate::game_reset::settings(saved.advanced, crate::game_reset::Section::Options);
    f.configure(reset, None).unwrap();
    assert!(
        load_from(&f.root, &f.root, &f.game.external_id)
            .unwrap()
            .unwrap()
            .advanced
            .launch_options
            .is_none()
    );
}
#[test]
fn rejected_runner_and_corrupt_settings_preserve_existing_data() {
    let f = Fixture::new("Heroic");
    f.configure(AdvancedSettings::default(), None).unwrap();
    let path = paths::layout::join(&f.root, "external-game-settings.json");
    let before = fs::read(&path).unwrap();
    assert!(
        f.configure(AdvancedSettings::default(), Some("/missing/runner"))
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    fs::write(&path, b"not-json").unwrap();
    assert!(f.configure(AdvancedSettings::default(), None).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"not-json");
}
#[test]
fn heroic_runner_change_preserves_launcher_fields_and_rolls_back_failed_edits() {
    let f = Fixture::new("Heroic");
    let runner = f.runner("Proton-fixture");
    let file = f.home.join(".config/heroic/GamesConfig/42.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(
        &file,
        r#"{"42":{"winePrefix":"keep-prefix","other":true},"unrelated":42}"#,
    )
    .unwrap();
    f.configure(AdvancedSettings::default(), Some(runner.to_str().unwrap()))
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(json["42"]["winePrefix"], "keep-prefix");
    assert_eq!(json["unrelated"], 42);
    assert_eq!(json["42"]["wineVersion"]["type"], "proton");
    let prefs = paths::layout::join(&f.root, "external-game-settings.json");
    let before = fs::read(&prefs).unwrap();
    fs::write(&file, b"broken").unwrap();
    let other = f.runner("Other-proton");
    assert!(
        f.configure(AdvancedSettings::default(), Some(other.to_str().unwrap()))
            .is_err()
    );
    assert_eq!(fs::read(&prefs).unwrap(), before);
}
#[test]
fn native_and_bottles_games_reject_per_game_runner_changes() {
    let mut f = Fixture::new("Bottles");
    let runner = f.runner("Proton");
    assert!(
        f.configure(AdvancedSettings::default(), Some(runner.to_str().unwrap()))
            .unwrap_err()
            .contains("Bottles")
    );
    f.game.launcher = "Steam".into();
    f.game.native_linux = true;
    assert!(
        f.configure(AdvancedSettings::default(), Some(runner.to_str().unwrap()))
            .unwrap_err()
            .contains("nativa")
    );
    assert!(!paths::layout::join(&f.root, "external-game-settings.json").exists());
}
#[test]
fn steam_profile_updates_are_stable_and_do_not_edit_live_client_configuration() {
    let f = Fixture::new("Steam");
    let local = f.steam();
    let before = fs::read(&local).unwrap();
    let runner = f.runner("Proton-A");
    let mut settings = AdvancedSettings::default();
    settings.launch_options = Some("FIXTURE_ENV=first %command% --windowed".into());
    let saved = f
        .configure(settings.clone(), Some(runner.to_str().unwrap()))
        .unwrap();
    assert_eq!(fs::read(&local).unwrap(), before);
    let export = steam::prepare_at(
        &f.home,
        &f.profiles,
        Some(b"#!/bin/sh\nexit 0\n"),
        &f.game,
        &saved,
    )
    .unwrap();
    let profile = profile_io::universal(&f.profiles.join("profiles"), &export.id)
        .unwrap()
        .unwrap();
    assert_eq!(
        profile.steam_proton.unwrap().directory,
        runner.to_string_lossy()
    );
    assert_eq!(profile.extra_args, ["--windowed"]);
    assert_eq!(profile.environment["FIXTURE_ENV"].as_deref(), Some("first"));
    let actual = steam_options::write_launch_options(
        std::str::from_utf8(&before).unwrap(),
        "42",
        &format!("{} %command%", export.line),
    )
    .unwrap();
    fs::write(&local, &actual).unwrap();
    assert!(steam::linked(&f.home, &f.game, &export).unwrap());
    assert!(actual.contains("\"keep\""));
    settings.launch_options = Some("FIXTURE_ENV=second".into());
    let saved = f.configure(settings, Some("")).unwrap();
    assert!(saved.steam_profile_proton.is_none());
    assert_eq!(fs::read_to_string(&local).unwrap(), actual);
    let again = steam::prepare_at(
        &f.home,
        &f.profiles,
        Some(b"#!/bin/sh\nexit 0\n"),
        &f.game,
        &saved,
    )
    .unwrap();
    assert_eq!(export.id, again.id);
    let profile = profile_io::universal(&f.profiles.join("profiles"), &again.id)
        .unwrap()
        .unwrap();
    assert!(profile.steam_proton.is_none());
    assert_eq!(
        profile.environment["FIXTURE_ENV"].as_deref(),
        Some("second")
    );
}
#[test]
fn steam_account_ambiguity_and_foreign_entries_are_preserved() {
    let f = Fixture::new("Steam");
    let local = f.steam();
    let before = fs::read(&local).unwrap();
    fs::write(f.home.join(".local/share/Steam/config/loginusers.vdf"),r#""users" { "76561197960265729" { "MostRecent" "1" } "76561197960265730" { "MostRecent" "1" } }"#).unwrap();
    let saved = f.configure(AdvancedSettings::default(), None).unwrap();
    let export = steam::prepare_at(
        &f.home,
        &f.profiles,
        Some(b"#!/bin/sh\nexit 0\n"),
        &f.game,
        &saved,
    )
    .unwrap();
    assert!(steam::linked(&f.home, &f.game, &export).is_err());
    assert_eq!(fs::read(&local).unwrap(), before);
}

#[test]
fn refreshing_steam_settings_preserves_mod_owned_dlls() {
    let f = Fixture::new("Steam");
    f.steam();
    let saved = f.configure(AdvancedSettings::default(), None).unwrap();
    let export = steam::prepare_at(
        &f.home,
        &f.profiles,
        Some(b"#!/bin/sh\nexit 0\n"),
        &f.game,
        &saved,
    )
    .unwrap();
    let path = f
        .profiles
        .join("profiles")
        .join(format!("{}.json", export.id));
    let mut profile: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    profile["source"]["mod_options"] =
        serde_json::Value::String("WINEDLLOVERRIDES=\"dxgi=n,b\"".into());
    fs::write(&path, serde_json::to_vec(&profile).unwrap()).unwrap();
    let mut next = AdvancedSettings::default();
    next.launch_options = Some("WINEDLLOVERRIDES=\"dinput8=n,b\" %command% --windowed".into());
    f.configure(next, None).unwrap();
    let profile = profile_io::universal(&f.profiles.join("profiles"), &export.id)
        .unwrap()
        .unwrap();
    let dlls = profile.environment["WINEDLLOVERRIDES"].as_deref().unwrap();
    assert!(dlls.contains("dxgi=n,b"));
    assert!(dlls.contains("dinput8=n,b"));
    assert_eq!(profile.extra_args, ["--windowed"]);
}

#[test]
fn flatpak_steam_keeps_its_runtime_and_proton_mapping_separate() {
    let mut f = Fixture::new("Steam");
    f.steam();
    let native = f.home.join(".local/share/Steam");
    let sandbox = f
        .home
        .join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    fs::create_dir_all(sandbox.parent().unwrap()).unwrap();
    fs::rename(&native, &sandbox).unwrap();
    f.game.flatpak = true;
    f.game.external_id = "Steam:flatpak:42".into();
    let runner = f.runner("Sandbox-Proton");
    let saved = f
        .configure(AdvancedSettings::default(), Some(runner.to_str().unwrap()))
        .unwrap();
    let export = steam::prepare_at(
        &f.home,
        &f.profiles,
        Some(b"#!/bin/sh\nexit 0\n"),
        &f.game,
        &saved,
    )
    .unwrap();
    assert!(Path::new(&export.executable).starts_with(&sandbox));
    assert!(!f.profiles.exists());
    steam_tool::steam(&f.home, &f.game, &runner).unwrap();
    let config = fs::read_to_string(sandbox.join("config/config.vdf")).unwrap();
    let json = vdf::vdf(&config).unwrap();
    let tool = json["InstallConfigStore"]["Software"]["Valve"]["Steam"]["CompatToolMapping"]["42"]
        ["name"]
        .as_str()
        .unwrap();
    assert!(tool.starts_with("peligames-"));
    assert_eq!(
        fs::read_to_string(
            sandbox
                .join("compatibilitytools.d")
                .join(tool)
                .join(".peligames-proton-path")
        )
        .unwrap(),
        runner.to_string_lossy()
    );
    assert!(!native.exists());
}

#[test]
fn steam_profiles_run_the_overlay_from_a_folder_that_steam_can_read() {
    let _folder = game_overlay::LAUNCHER_FOLDER.lock().unwrap();
    let mut f = Fixture::new("Steam");
    f.steam();
    let overlay = AdvancedSettings {
        overlay_enabled: Some(true),
        ..Default::default()
    };
    let turned_off = AdvancedSettings {
        overlay_enabled: Some(false),
        ..Default::default()
    };
    let profile = |f: &Fixture, settings: &AdvancedSettings| {
        let saved = f.configure(settings.clone(), None).unwrap();
        let export = steam::prepare_at(&f.home, &f.profiles, Some(HELPER), &f.game, &saved).unwrap();
        let folder = Path::new(&export.profiles).to_path_buf();
        // Refreshing at startup must not move it back to the launcher folder.
        crate::launch_profiles::refresh_all_at(folder.parent().unwrap()).unwrap();
        profile_io::universal(&folder, &export.id).unwrap().unwrap()
    };
    let runner = |profile: &crate::launch_profiles::profile::Profile| {
        let marker = profile.command.len() - 1;
        assert_eq!(profile.command[marker - 1], "--");
        PathBuf::from(&profile.command[marker - 2])
    };
    let without_overlay = |profile: &crate::launch_profiles::profile::Profile| {
        assert_eq!(profile.command, [crate::launch_profiles::profile::MARKER]);
        assert!(!profile.environment.contains_key("PELI_OVERLAY_CONFIG_ROOT"));
        assert_eq!(profile.environment["PELI_OVERLAY_GENERAL"].as_deref(), Some("0"));
        assert_eq!(profile.environment["PELI_OVERLAY_DISABLED"].as_deref(), Some("1"));
    };
    let launcher = paths::app_root().unwrap();
    let native = profile(&f, &overlay);
    assert!(runner(&native).starts_with(&launcher));
    assert!(runner(&native).is_file());
    assert_eq!(
        native.environment["PELI_OVERLAY_CONFIG_ROOT"].as_deref(),
        launcher.to_str()
    );
    without_overlay(&profile(&f, &turned_off));

    let sandbox = f
        .home
        .join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    fs::create_dir_all(sandbox.parent().unwrap()).unwrap();
    fs::rename(f.home.join(".local/share/Steam"), &sandbox).unwrap();
    f.game.flatpak = true;
    f.game.external_id = "Steam:flatpak:42".into();
    let folder = steam::flatpak_directory(&f.home).unwrap();
    assert!(folder.starts_with(sandbox.canonicalize().unwrap()));
    let sandboxed = profile(&f, &overlay);
    assert!(runner(&sandboxed).starts_with(&folder));
    assert!(runner(&sandboxed).is_file());
    assert_eq!(
        sandboxed.environment["PELI_OVERLAY_CONFIG_ROOT"].as_deref(),
        folder.to_str()
    );
    without_overlay(&profile(&f, &turned_off));
    profile(&f, &overlay);

    // MangoHud would come from this computer, where that Steam cannot run it.
    let limited = AdvancedSettings {
        background_fps: Some(0),
        ..overlay.clone()
    };
    assert!(f.configure(limited, None).unwrap_err().contains("Flatpak"));
    let saved = load_from(&f.root, &f.root, &f.game.external_id).unwrap().unwrap();
    assert_eq!(saved.advanced.background_fps, None);

    // Every other sandbox still refuses it.
    f.game.launcher = "Heroic".into();
    f.game.external_id = "Heroic:flatpak:42".into();
    assert!(f.configure(overlay, None).unwrap_err().contains("Flatpak"));
}

fn with_addon(enabled: bool) -> AdvancedSettings {
    serde_json::from_value(serde_json::json!({
        "schema_version": 2,
        "addon_launch": {"frames": {
            "enabled": enabled, "group": "frame-generation", "data": {"enabled": enabled},
        }},
    }))
    .unwrap()
}

#[test]
fn steam_options_stay_fixed_while_the_profile_follows_the_selected_addon() {
    use crate::addon_launch::fixture;
    let _folder = game_overlay::LAUNCHER_FOLDER.lock().unwrap();
    let launcher = paths::app_root().unwrap();
    let mut f = Fixture::new("Steam");
    f.steam();
    f.profiles = f.home.join("Peli Run");
    let category = peligames_addon_kit::manifest::Category::FrameGeneration;
    fixture::install(&launcher, "frames", Some(category), true);
    let configured = |enabled: bool| {
        let saved = f.configure(with_addon(enabled), None).unwrap();
        let export = steam::prepare_at(&f.home, &f.profiles, Some(HELPER), &f.game, &saved).unwrap();
        let profile = profile_io::universal(Path::new(&export.profiles), &export.id);
        (export.line, profile.unwrap().unwrap().command)
    };
    let (line, plain) = configured(false);
    let (line_with_addon, chain) = configured(true);
    let (_, off) = configured(false);
    fixture::clear(&launcher);
    assert!(line.contains("/Peli Run/pelirun' --profile "), "{line}");
    assert_eq!(line_with_addon, line);
    assert_eq!(Path::new(&chain[0]), f.profiles.join("pelirun"));
    assert_eq!(chain[1..3], ["--addon", "frames"]);
    assert_eq!(chain[7..], plain);
    assert_eq!(off, plain);
}

#[test]
fn flatpak_steam_calls_the_pelirun_that_it_can_reach() {
    use crate::addon_launch::fixture;
    let _folder = game_overlay::LAUNCHER_FOLDER.lock().unwrap();
    let launcher = paths::app_root().unwrap();
    let mut f = Fixture::new("Steam");
    f.steam();
    let sandbox = f.home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam");
    fs::create_dir_all(sandbox.parent().unwrap()).unwrap();
    fs::rename(f.home.join(".local/share/Steam"), &sandbox).unwrap();
    f.game.flatpak = true;
    f.game.external_id = "Steam:flatpak:42".into();
    let category = peligames_addon_kit::manifest::Category::FrameGeneration;
    fixture::install(&launcher, "frames", Some(category), true);
    let saved = f.configure(with_addon(true), None).unwrap();
    let export = steam::prepare_at(&f.home, &f.profiles, Some(HELPER), &f.game, &saved).unwrap();
    let profile = profile_io::universal(Path::new(&export.profiles), &export.id);
    fixture::clear(&launcher);
    let command = profile.unwrap().unwrap().command;
    // Outside its data the sandbox sees nothing; PeliRun then opens the game without the add-on.
    let helper = steam::flatpak_directory(&f.home).unwrap().join("pelirun");
    assert_eq!(Path::new(&command[0]), helper);
    assert!(helper.is_file());
    assert_eq!(command[1..3], ["--addon", "frames"]);
    assert_eq!(command[7..], [crate::launch_profiles::profile::MARKER]);
}

#[test]
fn an_epic_game_follows_the_selected_addon() {
    use crate::addon_launch::fixture;
    let _folder = game_overlay::LAUNCHER_FOLDER.lock().unwrap();
    let launcher = paths::app_root().unwrap();
    let mut f = Fixture::new("Epic Games");
    f.game.app_id = Some("space:item:game".into());
    f.game.external_id = "Epic Games:native:epic:space:item:game".into();
    let root = f.home.join(".local/share/com.epicgames.eglv2");
    let runtime = root.join("compat/runtime/GE-Proton1");
    fs::create_dir_all(&runtime).unwrap();
    fs::create_dir_all(root.join("compat/compatdata/game/pfx")).unwrap();
    fs::write(runtime.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
    let installed = serde_json::json!({
        "installationId": "one", "namespace": "space", "itemId": "item", "artifactId": "game",
        "platform": "Windows", "complete": true, "dir": f.game.path, "launchExecutable": "game.exe",
    });
    let header = r#"{"version":1,"entries":1,"writtenAt":"2026-11-16T00:00:00Z"}"#;
    fs::write(root.join("installations.jsonl"), format!("{header}\n{installed}\n")).unwrap();
    let route = |enabled: bool| {
        f.configure(with_addon(enabled), None).unwrap();
        let routes = fs::read(root.join(".peligames-runtime/routes.json")).unwrap();
        let routes: serde_json::Value = serde_json::from_slice(&routes).unwrap();
        let command = routes["space:item:game"]["command"].clone();
        serde_json::from_value::<Vec<String>>(command).unwrap()
    };
    let before = route(true);
    let category = peligames_addon_kit::manifest::Category::FrameGeneration;
    fixture::install(&launcher, "frames", Some(category), true);
    let plain = route(false);
    let chain = route(true);
    let off = route(false);
    fixture::clear(&launcher);
    assert_eq!(plain, ["__PELIGAMES_EPIC_PROTON__"]);
    assert_eq!(before, plain);
    let helper = crate::launch_profiles::default_root().unwrap().join("pelirun");
    assert_eq!(Path::new(&chain[0]), helper);
    assert_eq!(chain[1..3], ["--addon", "frames"]);
    assert_eq!(chain[7..], plain);
    assert_eq!(off, plain);
}

#[test]
fn epic_flatpak_refuses_what_it_cannot_apply_and_keeps_its_files() {
    let mut f = Fixture::new("Epic Games");
    f.game.flatpak = true;
    f.game.app_id = Some("ns:item:art".into());
    f.game.external_id = "Epic Games:flatpak:epic:ns:item:art".into();
    let runtime = f
        .home
        .join(".var/app/com.epicgames.launcher/data/com.epicgames.eglv2/compat/runtime/GE-Proton1");
    fs::create_dir_all(&runtime).unwrap();
    fs::write(runtime.join("proton"), "#!/bin/bash\n# egl-umu-shim\n").unwrap();

    let proton = f.runner("GE-Proton2");
    assert!(f.configure(AdvancedSettings::default(), proton.to_str()).is_err());
    let mut changed = AdvancedSettings::default();
    changed.launch_options = Some("FIXTURE=1".into());
    assert!(f.configure(changed, None).is_err());
    assert!(load_from(&f.root, &f.root, &f.game.external_id).unwrap().is_none());

    // The folder of the game belongs to PeliGames and can still be corrected.
    let folder = f.home.join("moved");
    fs::create_dir_all(&folder).unwrap();
    let saved = configure(
        &f.root,
        &f.root,
        &f.home,
        &f.profiles,
        None,
        &f.game,
        AdvancedSettings::default(),
        None,
        folder.to_str(),
    )
    .unwrap();
    assert_eq!(saved.directory.map(PathBuf::from), folder.canonicalize().ok());
    assert_eq!(fs::read_dir(&runtime).unwrap().count(), 1);
    assert_eq!(
        fs::read_to_string(runtime.join("proton")).unwrap(),
        "#!/bin/bash\n# egl-umu-shim\n"
    );
}
