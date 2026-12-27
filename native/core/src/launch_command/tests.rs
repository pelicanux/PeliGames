//! The routes that use the launcher folder in use: PeliRun profiles, Steam and other launchers.
use super::*;
use crate::{
    addon_launch::fixture,
    external_launchers::{LaunchTarget, build_launch_command},
    launch_profiles::{
        export_launch_profile_at,
        profile::{MARKER, Profile},
        profile_io, refresh_all_at,
    },
    paths::layout,
};
use peligames_addon_kit::manifest::Category;
use serde_json::json;
use std::{fs, sync::MutexGuard};

const HELPER: &[u8] = b"#!/bin/sh\nexit 0\n";

struct Fixture {
    base: PathBuf,
    launcher: PathBuf,
    _folder: MutexGuard<'static, ()>,
}
impl Fixture {
    fn new() -> Self {
        let folder = game_overlay::LAUNCHER_FOLDER.lock().unwrap();
        let base = std::env::temp_dir().join(format!("peligames route {}", uuid::Uuid::new_v4()));
        fs::create_dir_all(base.join("Some Game")).unwrap();
        Self { base, launcher: paths::app_root().unwrap(), _folder: folder }
    }
    fn install(&self) {
        fixture::install(&self.launcher, "frames", Some(Category::FrameGeneration), true);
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
        fixture::clear(&self.launcher);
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
    assert_eq!(Path::new(&on.command[3]), f.launcher);
    assert_eq!(on.command[6..], ["--", MARKER]);
    assert_eq!(on.environment, plain.environment);
    assert_eq!(f.refresh().command, on.command);
    // Refreshing also runs inside add-on services, whose PeliRun may be older.
    assert_eq!(fs::read(f.pelirun().join("pelirun")).unwrap(), HELPER);

    fixture::enable(&f.launcher, "frames", false);
    assert_eq!(f.refresh().command, [MARKER]);
    fixture::enable(&f.launcher, "frames", true);
    assert_eq!(f.refresh().command, on.command);
    let installed = addon_launch::store(&f.launcher).packages.join("installed/frames");
    fs::remove_dir_all(installed).unwrap();
    assert_eq!(f.refresh().command, [MARKER]);
    assert_eq!(f.export(&selected(false)).command, [MARKER]);
}

#[test]
fn a_profile_keeps_the_saved_settings_of_an_old_script() {
    let f = Fixture::new();
    f.install();
    let script = fixture::old_script(&f.launcher, "frames");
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

#[test]
fn only_a_launcher_outside_a_sandbox_opens_with_the_addon() {
    let f = Fixture::new();
    f.install();
    let root = f.base.join("launcher");
    let saved = layout::join(&root, "external-game-settings.json");
    fs::create_dir_all(saved.parent().unwrap()).unwrap();
    let open = |enabled: bool, flatpak: bool| {
        fs::write(&saved, json!({"game": selected(enabled)}).to_string()).unwrap();
        let target = LaunchTarget {
            launcher: "Lutris",
            app_id: Some("7"),
            external_id: Some("game"),
            native_linux: true,
            flatpak,
            ..Default::default()
        };
        let command =
            build_launch_command(&f.base, &root, &root, &f.base.join("umu"), &target).unwrap();
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|word| word.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    let plain = open(false, false);
    assert_eq!(plain[0], "lutris");
    let on = open(true, false);
    assert_eq!(Path::new(&on[0]), launch_profiles::default_root().unwrap().join("pelirun"));
    assert_eq!(on[1..3], ["--addon", "frames"]);
    assert_eq!(on[7..], plain);
    assert_eq!(open(true, true), open(false, true));
}
