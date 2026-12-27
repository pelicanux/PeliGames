//! Games opened directly by the launcher, with and without a selected integration.
use super::tests::{TempDir, register_fixture_game, save_options};
use super::*;
use crate::{
    addon_launch::{fixture, store},
    addon_store::ADDON_HOST_VERSION,
};
use peligames_addon_kit::{manifest::Category, protocol::LaunchContext};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;

struct Game {
    _temp: TempDir,
    paths: ExecutionPaths,
    path: String,
    folder: PathBuf,
}
impl Game {
    fn new(tag: &str) -> Self {
        let temp = TempDir::new(tag);
        let (paths, path, folder) =
            register_fixture_game(&temp, "Spaced Game", "#!/bin/sh\nexit 0\n");
        Self { _temp: temp, paths, path, folder }
    }
    fn launch(&self, settings: serde_json::Value) -> Result<Command, String> {
        save_options(&self.paths, &self.folder, settings);
        prepare_peligames_launch_with(
            &self.paths,
            &self.path,
            None,
            &[],
            || panic!("UMU is not needed"),
            |tool| Ok(Path::new("/tools").join(tool)),
        )
        .map(|prepared| prepared.command)
    }
    fn pelirun(&self) -> PathBuf {
        self.paths.root.join("pelirun")
    }
}

fn words(command: &Command) -> Vec<String> {
    std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|word| word.to_string_lossy().into_owned())
        .collect()
}
fn selected(enabled: bool) -> serde_json::Value {
    json!({
        "options": {"gamemode": true},
        "addon_launch": {"frames": {
            "enabled": enabled,
            "group": "frame-generation",
            "data": {"enabled": enabled, "multiplier": 3},
        }},
    })
}

#[test]
fn a_game_without_a_selection_opens_with_the_same_command_whatever_is_installed() {
    let game = Game::new("peligames exec addon");
    // Program, arguments, folder and environment.
    let shown = |settings| format!("{:?}", game.launch(settings).unwrap());
    let plain = json!({"options": {"gamemode": true}});
    let before = shown(plain.clone());
    assert!(!before.contains("--addon"));

    fixture::install(&game.paths.root, "frames", Some(Category::FrameGeneration), true);
    assert_eq!(shown(plain.clone()), before);
    assert_eq!(shown(selected(false)), before);

    // Not even a broken add-on store gets in the way.
    fs::write(store(&game.paths.root).state_file, b"broken").unwrap();
    assert_eq!(shown(plain), before);
    assert_eq!(shown(selected(false)), before);
    assert!(!game.pelirun().exists());
}

#[test]
fn a_selected_addon_goes_around_everything_and_leaves_with_its_package() {
    let game = Game::new("peligames exec addon");
    let root = &game.paths.root;
    let without = format!("{:?}", game.launch(selected(false)).unwrap());
    let shown = || format!("{:?}", game.launch(selected(true)).unwrap());
    assert_eq!(shown(), without);

    fixture::install(root, "frames", Some(Category::FrameGeneration), true);
    let command = game.launch(selected(true)).unwrap();
    let inner = words(&game.launch(selected(false)).unwrap());
    let chain = words(&command);
    let helper = game.pelirun().join("pelirun");
    assert_eq!(Path::new(&chain[0]), helper);
    assert_ne!(fs::metadata(helper).unwrap().permissions().mode() & 0o100, 0);
    assert_eq!(chain[1..3], ["--addon", "frames"]);
    assert_eq!(Path::new(&chain[3]), root);
    assert_eq!(chain[4], ADDON_HOST_VERSION);
    let context: LaunchContext = serde_json::from_str(&chain[5]).unwrap();
    assert_eq!(context.settings["multiplier"], 3);
    assert!(!context.monitoring);
    assert_eq!(context.options, ["gamemode"]);
    assert_eq!(chain[6], "--");
    assert_eq!(chain[7..], inner);
    assert_eq!(chain[7], "/tools/gamemoderun");
    assert!(chain.contains(&game.path) && game.path.contains(' '));
    let environment = |name: &str| {
        command.get_envs().find(|(key, _)| *key == name).and_then(|(_, value)| value)
    };
    assert!(environment("WINEPREFIX").unwrap().to_string_lossy().ends_with("Spaced Game/prefix"));
    assert_eq!(command.get_current_dir(), Path::new(&game.path).parent());

    // The global monitoring reaches the add-on even when the game has no choice of its own.
    let mut profile = mangohud_config::defaults();
    profile.insert("launcher_enabled".into(), true.into());
    mangohud_config::write_in(&game.paths.mangohud, &profile, false).unwrap();
    let monitored = words(&game.launch(selected(true)).unwrap());
    let context: LaunchContext = serde_json::from_str(&monitored[5]).unwrap();
    assert!(context.monitoring);
    fs::remove_dir_all(&game.paths.mangohud).unwrap();

    fixture::enable(root, "frames", false);
    assert_eq!(shown(), without);
    fixture::enable(root, "frames", true);
    assert_ne!(shown(), without);
    fs::remove_dir_all(store(root).packages.join("installed/frames")).unwrap();
    assert_eq!(shown(), without);
}

#[test]
fn an_old_script_becomes_the_addon_and_leaves_the_overlay_it_carried() {
    // The overlay itself refuses a launcher folder with spaces.
    let game = Game::new("peligames-exec-script");
    let script = fixture::old_script(&game.paths.root, "frames");
    let old = |overlay: Option<bool>| {
        let mut settings = json!({"wrappers": [{"program": script, "arguments": "", "enabled": true}]});
        if let Some(overlay) = overlay {
            settings["overlay_enabled"] = overlay.into();
        }
        words(&game.launch(settings).unwrap())
    };
    let overlay = |command: &[String]| {
        command.iter().position(|word| word.ends_with("/peligames-overlay-run"))
    };
    // The integration is not installed: only the overlay of that script is left.
    let bypassed = old(None);
    assert_eq!(overlay(&bypassed), Some(0));
    assert!(bypassed[2].ends_with("wine-runner/bin/wine"));

    fixture::install(&game.paths.root, "frames", Some(Category::FrameGeneration), true);
    let command = old(None);
    assert_eq!(command[1..3], ["--addon", "frames"]);
    assert_eq!(command[7..], bypassed);
    let context: LaunchContext = serde_json::from_str(&command[5]).unwrap();
    assert_eq!(context.settings["legacy_profile"], script);

    // A choice made later for this game wins over the script.
    let refused = old(Some(false));
    assert_eq!(overlay(&refused), None);
    assert_eq!(refused[1..3], ["--addon", "frames"]);
    assert!(refused[7].ends_with("wine-runner/bin/wine"));
}
