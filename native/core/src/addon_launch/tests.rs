use super::*;
use crate::game_reset::Section;
use serde_json::json;
use std::{ffi::OsStr, fs, path::PathBuf, process::Command};

const HOST: &str = crate::addon_store::ADDON_HOST_VERSION;
const HELPER: &str = "/home/person/PeliGames/pelirun/pelirun";

struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
impl Fixture {
    fn new() -> Self {
        let name = format!("peligames-addon-launch-{}", uuid::Uuid::new_v4());
        let path = std::env::temp_dir().join(name);
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn root(&self) -> &Path {
        &self.0
    }
    fn state(&self) -> State {
        store(self.root()).read().unwrap()
    }
    fn install(&self, id: &str, category: Option<Category>, launches: bool) {
        fixture::install(self.root(), id, category, launches);
    }
    fn wrap(&self, settings: &AdvancedSettings) -> Result<Vec<String>, String> {
        let mut game = Command::new("/games/with space/game");
        game.arg(";literal").arg("unicode ç");
        wrap(game, settings, false, self.root(), || Ok(HELPER.into())).map(|command| words(&command))
    }
}

fn words(command: &Command) -> Vec<String> {
    std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|word| word.to_string_lossy().into_owned())
        .collect()
}
fn on(data: serde_json::Value) -> Selection {
    Selection { enabled: true, data }
}
fn plain() -> Vec<String> {
    ["/games/with space/game", ";literal", "unicode ç"].map(String::from).to_vec()
}
fn wrapper(program: &str) -> crate::advanced_settings::LaunchWrapper {
    crate::advanced_settings::LaunchWrapper {
        program: program.into(),
        arguments: String::new(),
        enabled: true,
    }
}
const FRAMES: Option<Category> = Some(Category::FrameGeneration);

#[test]
fn a_game_without_a_selection_keeps_its_command_and_never_reads_the_store() {
    let f = Fixture::new();
    let state = layout::join(f.root(), layout::ADDON_STATE);
    fs::create_dir_all(state.parent().unwrap()).unwrap();
    fs::write(state, b"broken").unwrap();
    let mut settings = AdvancedSettings::default();
    settings.options.insert("gamemode".into(), true);
    let mut original = Command::new("/games/game");
    original.arg("one").env("KEEP", "1").env_remove("DROP").current_dir("/games");
    let before = format!("{original:?}");
    let untouched = wrap(original, &settings, false, f.root(), || panic!("PeliRun is not needed")).unwrap();
    assert_eq!(format!("{untouched:?}"), before);

    // A selection turned off counts as none.
    settings.addon_launch.insert(
        "frames".into(),
        Settings { enabled: false, group: FRAMES, data: json!({"enabled": false}) },
    );
    assert_eq!(f.wrap(&settings).unwrap(), plain());
    settings.addon_launch.get_mut("frames").unwrap().enabled = true;
    assert!(f.wrap(&settings).is_err());
}

#[test]
fn turning_on_off_and_on_again_adds_and_removes_the_call_and_keeps_the_tuning() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    let mut settings = AdvancedSettings::default();
    settings.gamescope.enable_limiter = true;
    settings.gamescope.fps = 60;
    settings.options.insert("mangohud".into(), true);
    settings.options.insert("hdr".into(), false);
    select(&mut settings, f.root(), "frames", on(json!({"multiplier": 3}))).unwrap();
    assert_eq!(settings.addon_launch["frames"].group, FRAMES);

    let command = f.wrap(&settings).unwrap();
    assert_eq!(command[0], HELPER);
    assert_eq!(command[1..3], ["--addon", "frames"]);
    assert_eq!(Path::new(&command[3]), f.root());
    assert_eq!(command[4], HOST);
    assert_eq!(command[6], "--");
    assert_eq!(command[7..], plain());
    let context: peligames_addon_kit::protocol::LaunchContext =
        serde_json::from_str(&command[5]).unwrap();
    assert_eq!(context.settings, json!({"enabled": true, "multiplier": 3}));
    assert!(context.gamescope && context.monitoring);
    assert_eq!(context.options, ["mangohud"]);

    let own = selection(&settings, "frames").unwrap();
    select(
        &mut settings,
        f.root(),
        "frames",
        Selection { enabled: false, ..own },
    )
    .unwrap();
    assert_eq!(f.wrap(&settings).unwrap(), plain());
    let kept = selection(&settings, "frames").unwrap();
    assert_eq!(kept.data, json!({"enabled": false, "multiplier": 3}));
}

#[test]
fn switching_generators_turns_off_the_others_and_leaves_other_categories_alone() {
    let f = Fixture::new();
    for id in ["first", "second", "third"] {
        f.install(id, FRAMES, true);
    }
    f.install("clips", Some(Category::Captures), true);
    fixture::enable(f.root(), "third", false);
    let state = f.state();
    let mut settings = AdvancedSettings::default();
    settings
        .legacy_extensions
        .insert("third".into(), json!({"enabled": true, "tuning": 1}));
    settings.wrappers = vec![
        wrapper("/config/components/FrameGeneration/profiles/old-tool.sh"),
        wrapper("/usr/bin/other"),
    ];
    assert_eq!(competing(&settings, &state, "second"), ["old-tool"]);
    assert!(competing(&settings, &state, "clips").is_empty());

    select(&mut settings, f.root(), "clips", on(json!({}))).unwrap();
    select(&mut settings, f.root(), "first", on(json!({"a": 1}))).unwrap();
    assert_eq!(settings.legacy_extensions["third"], json!({"enabled": false, "tuning": 1}));
    assert_eq!(settings.wrappers.iter().map(|w| w.enabled).collect::<Vec<_>>(), [false, true]);
    assert_eq!(competing(&settings, &state, "second"), ["first name"]);

    select(&mut settings, f.root(), "second", on(json!({"b": 2}))).unwrap();
    let first = &settings.addon_launch["first"];
    assert!(!first.enabled);
    assert_eq!(first.data, json!({"enabled": false, "a": 1}));
    assert!(settings.addon_launch["clips"].enabled);
    let command = f.wrap(&settings).unwrap();
    let calls: Vec<_> = command
        .windows(2)
        .filter(|pair| pair[0] == "--addon")
        .map(|pair| pair[1].as_str())
        .collect();
    assert_eq!(calls, ["clips", "second"]);
    // The one that was disabled meanwhile does not come back as a second generator.
    fixture::enable(f.root(), "third", true);
    assert_eq!(f.wrap(&settings).unwrap(), command);

    // Turning one off does not bring another back.
    let own = selection(&settings, "second").unwrap();
    select(&mut settings, f.root(), "second", Selection { enabled: false, ..own }).unwrap();
    assert!(!settings.addon_launch["first"].enabled);
}

#[test]
fn the_generators_shown_as_turned_on_are_the_ones_the_game_opens_with() {
    let f = Fixture::new();
    f.install("first", FRAMES, true);
    f.install("old", FRAMES, false);
    f.install("clips", Some(Category::Captures), true);
    let mut settings = AdvancedSettings::default();
    assert!(frame_generators(&settings, &f.state()).is_empty());

    select(&mut settings, f.root(), "clips", on(json!({}))).unwrap();
    select(&mut settings, f.root(), "first", on(json!({}))).unwrap();
    assert_eq!(frame_generators(&settings, &f.state()), [("first".into(), "first name".into())]);

    // The format of older versions counts, and a disabled package does not.
    let mut settings = AdvancedSettings::default();
    settings.legacy_extensions.insert("old".into(), json!({"enabled": true}));
    assert_eq!(frame_generators(&settings, &f.state()), [("old".into(), "old name".into())]);
    fixture::enable(f.root(), "old", false);
    assert!(frame_generators(&settings, &f.state()).is_empty());
}

#[test]
fn two_generators_forced_into_the_settings_are_refused_at_launch() {
    let f = Fixture::new();
    f.install("first", FRAMES, true);
    f.install("second", FRAMES, true);
    let mut settings = AdvancedSettings::default();
    for id in ["first", "second"] {
        settings.addon_launch.insert(
            id.into(),
            Settings { enabled: true, group: FRAMES, data: json!({"enabled": true}) },
        );
    }
    assert!(f.wrap(&settings).unwrap_err().contains("apenas um gerador"));
}

#[test]
fn a_disabled_removed_or_vanished_package_leaves_the_command_alone() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    let mut settings = AdvancedSettings::default();
    select(&mut settings, f.root(), "frames", on(json!({}))).unwrap();
    assert_eq!(f.wrap(&settings).unwrap().len(), 10);
    assert_eq!(integrations(&f.state()).keys().collect::<Vec<_>>(), ["frames"]);

    let store = store(f.root());
    let installed = store.packages.join("installed/frames");
    let away = f.root().join("away");
    fs::rename(&installed, &away).unwrap();
    assert_eq!(f.wrap(&settings).unwrap(), plain());
    fs::rename(&away, &installed).unwrap();

    fixture::enable(f.root(), "frames", false);
    assert_eq!(f.wrap(&settings).unwrap(), plain());
    assert!(integrations(&f.state()).is_empty());
    let version = f.state().addons["frames"].versions.keys().next().unwrap().clone();
    store.remove("frames", &version).unwrap();
    assert_eq!(f.wrap(&settings).unwrap(), plain());
}

#[test]
fn refused_choices_leave_the_settings_as_they_were() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    f.install("mods", None, false);
    let mut settings = AdvancedSettings::default();
    for (id, data) in [
        ("missing", json!({})),
        ("mods", json!({})),
        ("frames", json!("text")),
        ("frames", json!({"big": "x".repeat(33 * 1024)})),
    ] {
        assert!(select(&mut settings, f.root(), id, on(data)).is_err(), "{id}");
        assert!(settings.addon_launch.is_empty());
    }
}

#[test]
fn an_answer_with_a_missing_or_misspelled_field_is_not_a_choice() {
    for wrong in [
        json!({"data": {"multiplier": 3}}),
        json!({"enable": true, "data": {}}),
        json!({"enabled": 1, "data": {}}),
        json!({"enabled": false}),
        json!({"enabled": true, "data": []}),
        json!(null),
    ] {
        assert!(choice(&wrong).unwrap_err().contains("configuração de inicialização"), "{wrong}");
    }
    let read = choice(&json!({"enabled": true, "data": {"a": 1}, "newer": 1})).unwrap();
    assert_eq!(read, on(json!({"a": 1})));
}

#[test]
fn a_choice_made_over_an_old_script_replaces_it_and_keeps_its_overlay() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    f.install("other", FRAMES, true);
    let script = fixture::old_script(f.root(), "frames");
    let old = AdvancedSettings { wrappers: vec![wrapper(&script)], ..Default::default() };
    for (id, enabled) in [("frames", true), ("frames", false), ("other", true)] {
        let mut settings = old.clone();
        select(&mut settings, f.root(), id, Selection { enabled, data: json!({"b": 1}) }).unwrap();
        assert!(settings.wrappers.is_empty());
        assert_eq!(settings.overlay_enabled, Some(true));
        assert_eq!(settings.addon_launch[id].data, json!({"b": 1, "enabled": enabled}));
        assert_eq!(settings.addon_launch["frames"].enabled, id == "frames" && enabled);
        assert_eq!(f.wrap(&settings).is_ok_and(|command| command[2] == id), enabled);
    }
    // Refusing the overlay for this game still wins.
    let mut settings = AdvancedSettings { overlay_enabled: Some(false), ..old };
    select(&mut settings, f.root(), "frames", on(json!({}))).unwrap();
    assert_eq!(settings.overlay_enabled, Some(false));
}

#[test]
fn a_script_with_unreadable_settings_does_not_keep_the_game_closed() {
    let f = Fixture::new();
    let script = fixture::old_script(f.root(), "frames");
    for broken in ["{\"backend\":", "{\"enabled\":true}", "{\"backend\":\"../out\",\"enabled\":true}"] {
        fs::write(Path::new(&script).with_extension("json"), broken).unwrap();
        let mut settings =
            AdvancedSettings { wrappers: vec![wrapper(&script)], ..Default::default() };
        migrate(&mut settings, f.root());
        assert!(settings.wrappers.is_empty() && settings.addon_launch.is_empty(), "{broken}");
        assert_eq!(settings.overlay_enabled, None);
    }
}

#[test]
fn a_choice_keeps_an_unreadable_script_turned_off() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    let script = fixture::old_script(f.root(), "old");
    let readable = fs::read(Path::new(&script).with_extension("json")).unwrap();
    let mut settings = AdvancedSettings { wrappers: vec![wrapper(&script)], ..Default::default() };
    assert_eq!(unreadable_scripts(&settings, f.root()).count(), 0);
    fs::write(Path::new(&script).with_extension("json"), "{").unwrap();
    assert_eq!(unreadable_scripts(&settings, f.root()).count(), 1);
    for enabled in [true, false, true] {
        let choice = Selection { enabled, data: json!({}) };
        select(&mut settings, f.root(), "frames", choice).unwrap();
        assert_eq!(settings.wrappers.len(), 1);
        assert_eq!(settings.wrappers[0].program, script);
        assert!(!settings.wrappers[0].enabled);
    }
    assert_eq!(f.wrap(&settings).unwrap()[2], "frames");
    // Once it can be read again, it comes back as a choice that is off.
    fs::write(Path::new(&script).with_extension("json"), readable).unwrap();
    migrate(&mut settings, f.root());
    assert!(settings.wrappers.is_empty());
    assert!(!settings.addon_launch["old"].enabled && settings.addon_launch["frames"].enabled);
}

#[test]
fn the_format_of_older_versions_is_read_and_replaced_on_the_first_save() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    let mut settings: AdvancedSettings =
        serde_json::from_value(
            json!({"schema_version": 2, "frames": {"enabled": true, "multiplier": 4}}),
        ).unwrap();
    let own = selection(&settings, "frames").unwrap();
    assert!(own.enabled);
    assert_eq!(own.data["multiplier"], 4);
    assert_eq!(f.wrap(&settings).unwrap()[2], "frames");
    select(&mut settings, f.root(), "frames", own).unwrap();
    assert!(settings.legacy_extensions.is_empty());
    assert!(settings.addon_launch["frames"].enabled);
    assert!(selection(&settings, "unknown").is_none());
}

#[test]
fn resetting_everything_opens_the_game_without_integrations_and_keeps_their_data() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    f.install("tool", None, true);
    let script = fixture::old_script(f.root(), "frames");
    let mut chosen = AdvancedSettings::default();
    for id in ["frames", "tool"] {
        select(&mut chosen, f.root(), id, on(json!({"multiplier": 4}))).unwrap();
    }
    let old_format = serde_json::from_value(
        json!({"schema_version": 2, "frames": {"enabled": true, "multiplier": 4}}),
    )
    .unwrap();
    let old_script = AdvancedSettings { wrappers: vec![wrapper(&script)], ..Default::default() };
    for (case, before) in [("choice", chosen), ("format", old_format), ("script", old_script)] {
        // What opening the game does with the saved settings.
        let open = |settings: &AdvancedSettings| {
            let mut settings = settings.clone();
            migrate(&mut settings, f.root());
            (f.wrap(&settings).unwrap(), settings)
        };
        assert!(open(&before).0.contains(&"--addon".into()), "{case}");
        for section in [Section::Overlay, Section::Options, Section::Advanced] {
            let kept = game_reset::settings(before.clone(), section);
            assert!(open(&kept).0.contains(&"--addon".into()), "{case} {section:?}");
        }
        let after = game_reset::settings(before, Section::All);
        after.validate().unwrap();
        let (command, opened) = open(&after);
        assert_eq!(command, plain(), "{case}");
        // The overlay that came with a script does not return either.
        assert_eq!(opened.overlay_enabled, None, "{case}");
        let own = selection(&opened, "frames").unwrap();
        assert!(!own.enabled && own.data["enabled"] == false, "{case}");
        let saved = if case == "script" { "legacy_profile" } else { "multiplier" };
        assert!(!own.data[saved].is_null(), "{case}");
    }
}

#[test]
fn wrapping_keeps_environment_and_directory() {
    let f = Fixture::new();
    f.install("frames", FRAMES, true);
    let mut settings = AdvancedSettings::default();
    select(&mut settings, f.root(), "frames", on(json!({}))).unwrap();
    let mut original = Command::new("/games/game");
    original
        .env("VK_INSTANCE_LAYERS", "Other")
        .env_remove("REMOVE_THIS")
        .current_dir("/games");
    let wrapped = wrap(original, &settings, false, f.root(), || Ok(HELPER.into())).unwrap();
    assert_eq!(wrapped.get_current_dir(), Some(Path::new("/games")));
    let env: BTreeMap<_, _> = wrapped.get_envs().collect();
    assert_eq!(env[OsStr::new("VK_INSTANCE_LAYERS")], Some(OsStr::new("Other")));
    assert_eq!(env[OsStr::new("REMOVE_THIS")], None);
}

#[test]
fn old_wrappers_become_selections_and_keep_an_explicit_disable() {
    let f = Fixture::new();
    let profiles = f.root().join("components/FrameGeneration/profiles");
    fs::create_dir_all(&profiles).unwrap();
    let script = profiles.join("fixture-game.sh");
    fs::write(
        script.with_extension("json"),
        br#"{"backend":"fixture","enabled":true,"overlay_enabled":true,"multiplier":4}"#,
    )
    .unwrap();
    let wrapper = |program: PathBuf, arguments: &str| crate::advanced_settings::LaunchWrapper {
        program: program.to_string_lossy().into(),
        arguments: arguments.into(),
        enabled: true,
    };
    let mut settings = AdvancedSettings {
        wrappers: vec![
            wrapper(script.clone(), ""),
            wrapper(profiles.join("orphan.sh"), ""),
            wrapper("/custom/wrapper".into(), "literal"),
        ],
        ..Default::default()
    };
    migrate(&mut settings, f.root());
    assert_eq!(settings.wrappers.len(), 1);
    assert_eq!(settings.wrappers[0].program, "/custom/wrapper");
    assert_eq!(settings.overlay_enabled, Some(true));
    let own = &settings.addon_launch["fixture"];
    assert!(own.enabled);
    assert_eq!(own.group, FRAMES);
    assert_eq!(own.data["legacy_profile"], script.to_str().unwrap());
    assert!(own.data.get("multiplier").is_none());

    settings.addon_launch.get_mut("fixture").unwrap().enabled = false;
    settings.wrappers.push(wrapper(script, ""));
    migrate(&mut settings, f.root());
    assert!(!settings.addon_launch["fixture"].enabled);
    assert_eq!(settings.wrappers.len(), 1);
}

#[test]
fn monitoring_follows_the_game_before_the_global_switch() {
    let with = |mut value: serde_json::Value| {
        value["schema_version"] = json!(2);
        serde_json::from_value::<AdvancedSettings>(value).unwrap()
    };
    for (settings, global, expected) in [
        (json!({}), false, false),
        (json!({}), true, true),
        (json!({"mangohud_enabled": false, "options": {"mangohud": true}}), true, false),
        (json!({"mangohud_enabled": true}), false, true),
        (json!({"options": {"mangohud_env": true}}), false, true),
        (json!({"mangohud_enabled": false, "mangohud_fps_limit": 60}), false, true),
    ] {
        assert_eq!(facts(&with(settings.clone()), global).monitoring, expected, "{settings}");
    }
}

#[test]
fn executables_tell_their_system_and_size() {
    let f = Fixture::new();
    let file = f.root().join("game");
    let probe = |bytes: &[u8]| {
        fs::write(&file, bytes).unwrap();
        executable(&file)
    };
    let mut windows = vec![0; 70];
    windows[..2].copy_from_slice(b"MZ");
    windows[0x3C] = 64;
    windows[64..68].copy_from_slice(b"PE\0\0");
    windows[68..70].copy_from_slice(&0x014c_u16.to_le_bytes());
    assert_eq!(probe(&windows), Executable { bits: Some(32), windows: true });
    let mut linux = vec![0; 64];
    linux[..5].copy_from_slice(b"\x7FELF\x02");
    assert_eq!(probe(&linux), Executable { bits: Some(64), windows: false });
    assert_eq!(probe(b"MZ"), Executable { bits: None, windows: true });
    assert_eq!(probe(b""), Executable::default());
    assert_eq!(executable(&f.root().join("absent")), Executable::default());
}

#[test]
fn a_generator_in_the_files_of_the_game_turns_off_the_ones_that_open_it() {
    let f = Fixture::new();
    for (id, category, launches) in [
        ("frames", FRAMES, true),
        ("files", FRAMES, false),
        ("clips", Some(Category::Captures), true),
    ] {
        f.install(id, category, launches);
    }
    let mut settings = AdvancedSettings::default();
    select(&mut settings, f.root(), "clips", on(json!({}))).unwrap();
    assert!(turn_off_competing(&mut settings, f.root(), "files").unwrap().is_empty());
    select(&mut settings, f.root(), "frames", on(json!({"a": 1}))).unwrap();
    assert!(turn_off_competing(&mut settings, f.root(), "clips").unwrap().is_empty());
    assert_eq!(turn_off_competing(&mut settings, f.root(), "files").unwrap(), ["frames name"]);
    let kept = selection(&settings, "frames").unwrap();
    assert_eq!((kept.enabled, kept.data), (false, json!({"enabled": false, "a": 1})));
    assert!(selection(&settings, "clips").unwrap().enabled);
}
