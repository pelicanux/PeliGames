//! The routes that use the launcher folder in use: PeliRun profiles, Steam and other launchers.
use super::*;
use crate::{
    addon_launch::fixture::{self, SharedLauncher},
    external_launchers::{LaunchTarget, build_launch_command},
    game_reset,
    launch_profiles::{
        export_launch_profile_at,
        profile::{MARKER, Profile},
        profile_io, refresh_all_at,
    },
    paths::layout,
};
use peligames_addon_kit::manifest::Category;
use serde_json::json;
use std::fs;

const HELPER: &[u8] = b"#!/bin/sh\nexit 0\n";

struct Fixture {
    base: PathBuf,
    launcher: SharedLauncher,
}
impl Fixture {
    fn new() -> Self {
        let base = std::env::temp_dir().join(format!("peligames route {}", uuid::Uuid::new_v4()));
        fs::create_dir_all(base.join("Some Game")).unwrap();
        Self { base, launcher: SharedLauncher::lock() }
    }
    fn install(&self) {
        fixture::install(&self.launcher.root, "frames", Some(Category::FrameGeneration), true);
    }
    fn pelirun(&self) -> PathBuf {
        self.base.join("Peli Run")
    }
    fn export(&self, settings: &AdvancedSettings) -> Profile {
        let game = self.base.join("Some Game");
        let export =
            export_launch_profile_at(&self.pelirun(), Some(HELPER), "Some Game", &game, settings)
                .unwrap();
        // The line pasted in other launchers never depends on what the game uses.
        let helper = self.pelirun().join("pelirun");
        assert_eq!(export.line, format!("'{}' --profile some-game --", helper.display()));
        self.read()
    }
    fn refresh(&self) -> Profile {
        refresh_all_at(&self.pelirun()).unwrap();
        self.read()
    }
    fn read(&self) -> Profile {
        let profiles = self.pelirun().join("profiles");
        profile_io::universal(&profiles, "some-game").unwrap().unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn settings(mut value: serde_json::Value) -> AdvancedSettings {
    value["schema_version"] = 2.into();
    value["mangohud_enabled"] = false.into();
    serde_json::from_value(value).unwrap()
}
fn selected(enabled: bool) -> AdvancedSettings {
    settings(json!({"addon_launch": {"frames": {
        "enabled": enabled, "group": "frame-generation", "data": {"enabled": enabled},
    }}}))
}

#[test]
fn a_profile_follows_the_selection_and_the_package() {
    let f = Fixture::new();
    let plain = f.export(&settings(json!({})));
    assert_eq!(plain.command, [MARKER]);
    f.install();
    let same = f.export(&settings(json!({})));
    assert_eq!((&same.command, &same.environment), (&plain.command, &plain.environment));

    let on = f.export(&selected(true));
    assert_eq!(Path::new(&on.command[0]), f.pelirun().join("pelirun"));
    assert_eq!(on.command[1..3], ["--addon", "frames"]);
    assert_eq!(Path::new(&on.command[3]), f.launcher.root);
    assert_eq!(on.command[6..], ["--", MARKER]);
    assert_eq!(on.environment, plain.environment);
    assert_eq!(f.refresh().command, on.command);
    // Refreshing also runs inside add-on services, whose PeliRun may be older.
    assert_eq!(fs::read(f.pelirun().join("pelirun")).unwrap(), HELPER);

    fixture::enable(&f.launcher.root, "frames", false);
    assert_eq!(f.refresh().command, [MARKER]);
    fixture::enable(&f.launcher.root, "frames", true);
    assert_eq!(f.refresh().command, on.command);
    let installed = addon_launch::store(&f.launcher.root).packages.join("installed/frames");
    fs::remove_dir_all(installed).unwrap();
    assert_eq!(f.refresh().command, [MARKER]);
    assert_eq!(f.export(&selected(false)).command, [MARKER]);
}

#[test]
fn a_profile_loses_the_call_when_everything_is_reset() {
    let f = Fixture::new();
    f.install();
    let script = fixture::old_script(&f.launcher.root, "frames");
    let old = settings(json!({
        "wrappers": [{"program": script, "arguments": "", "enabled": true}],
    }));
    let old_format = settings(json!({"frames": {"enabled": true}}));
    for before in [selected(true), old_format, old] {
        assert_eq!(f.export(&before).command[1..3], ["--addon", "frames"]);
        f.export(&game_reset::settings(before, game_reset::Section::All));
        assert_eq!(f.refresh().command, [MARKER]);
    }
}

#[test]
fn a_profile_keeps_the_saved_settings_of_an_old_script() {
    let f = Fixture::new();
    f.install();
    let script = fixture::old_script(&f.launcher.root, "frames");
    let old = settings(json!({
        "wrappers": [{"program": script, "arguments": "", "enabled": true}],
    }));
    let profile = f.export(&old);
    assert_eq!(profile.command[1..3], ["--addon", "frames"]);
    assert!(profile.command[7].ends_with("/peligames-overlay-run"));
    assert_eq!(profile.command[8..], ["--", MARKER]);
    assert_eq!(profile.source["advanced"], serde_json::to_value(&old).unwrap());
    // Built from the script again, never on top of the call it became.
    assert_eq!(f.refresh().command, profile.command);
}

/// Opens a Lutris game from a launcher folder that is not the one in use.
struct Lutris(Fixture, PathBuf);
impl Lutris {
    fn new() -> Self {
        let f = Fixture::new();
        let root = f.base.join("launcher");
        fixture::install(&root, "frames", Some(Category::FrameGeneration), true);
        Self(f, root)
    }
    fn open(&self, settings: &AdvancedSettings, flatpak: bool) -> Vec<String> {
        let saved = layout::join(&self.1, "external-game-settings.json");
        fs::create_dir_all(saved.parent().unwrap()).unwrap();
        fs::write(&saved, json!({"game": settings}).to_string()).unwrap();
        let target = LaunchTarget {
            launcher: "Lutris",
            app_id: Some("7"),
            external_id: Some("game"),
            native_linux: true,
            flatpak,
            ..Default::default()
        };
        let base = &self.0.base;
        let command =
            build_launch_command(base, &self.1, &self.1, &base.join("umu"), &target).unwrap();
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }
}

#[test]
fn only_a_launcher_outside_a_sandbox_opens_with_the_addon() {
    let lutris = Lutris::new();
    let plain = lutris.open(&selected(false), false);
    assert_eq!(plain[0], "lutris");
    let on = lutris.open(&selected(true), false);
    // Everything comes from the folder that holds the game's settings.
    assert_eq!(Path::new(&on[0]), lutris.1.join("pelirun/pelirun"));
    assert_eq!(on[1..3], ["--addon", "frames"]);
    assert_eq!(Path::new(&on[3]), lutris.1);
    assert_eq!(on[7..], plain);
}

#[test]
fn a_sandboxed_launcher_keeps_the_variables_whatever_happens_to_the_addons() {
    let lutris = Lutris::new();
    let with_option = |mut settings: AdvancedSettings| {
        settings.options.insert("mangohud_env".into(), true);
        settings.options.insert("dxvk_limit".into(), true);
        settings.mangohud_enabled = None;
        settings
    };
    let plain = lutris.open(&with_option(selected(false)), true);
    assert!(plain.contains(&"--env=MANGOHUD_CONFIG=read_cfg,fps_limit=0".into()), "{plain:?}");
    let selected = with_option(selected(true));
    assert_eq!(lutris.open(&selected, true), plain);
    fs::write(layout::join(&lutris.1, layout::ADDON_STATE), b"broken").unwrap();
    assert_eq!(lutris.open(&selected, true), plain);
    assert!(!lutris.1.join("pelirun").exists());
}
