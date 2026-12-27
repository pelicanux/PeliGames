use super::{shortcut::PREFERENCES_LIMIT, *};
use std::os::unix::fs::{PermissionsExt, symlink};

#[cfg(not(feature = "game-overlay"))]
#[allow(clippy::declare_interior_mutable_const)]
pub(super) const PAYLOAD: Payload<'static> = Payload {
    files: [
        (RUNNER, &[1; 64]),
        ("libpeligames_game_overlay.so", &[2; 64]),
        ("libpeligames_overlay_audit.so", &[3; 64]),
    ],
    version: OnceLock::new(),
};

struct Fixture {
    base: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let base =
            std::env::temp_dir().join(format!("peligames-overlay-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&base).unwrap();
        Self { base }
    }
    fn root(&self) -> PathBuf {
        self.base.join("PeliGames")
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn payload(renderer: &[u8]) -> Payload<'_> {
    Payload {
        files: [
            (RUNNER, &[1; 64]),
            ("libpeligames_game_overlay.so", renderer),
            ("libpeligames_overlay_audit.so", &[3; 64]),
        ],
        version: OnceLock::new(),
    }
}

fn mode(path: &Path) -> u32 {
    fs::symlink_metadata(path).unwrap().mode() & 0o777
}

#[test]
fn the_payload_is_installed_privately_and_repaired_when_changed() {
    let fixture = Fixture::new();
    let first = payload(&[2; 80]);
    let overlay = first.install_native(&fixture.root()).unwrap();
    assert_eq!(overlay.root, fixture.root());
    let folder = overlay.runner.parent().unwrap();
    assert!(folder.starts_with(fixture.root().join("components/Overlay/overlay")));
    assert_eq!(mode(folder), 0o700);
    for (name, bytes) in first.files {
        assert_eq!(fs::read(folder.join(name)).unwrap(), bytes);
        assert_eq!(mode(&folder.join(name)), 0o700);
    }
    let written = |name: &str| fs::metadata(folder.join(name)).unwrap().ino();
    let before = written(RUNNER);
    fs::remove_file(folder.join("libpeligames_overlay_audit.so")).unwrap();
    fs::write(folder.join("libpeligames_game_overlay.so"), [9; 80]).unwrap();
    assert_eq!(first.install_native(&fixture.root()).unwrap(), overlay);
    for (name, bytes) in first.files {
        assert_eq!(fs::read(folder.join(name)).unwrap(), bytes);
    }
    assert_eq!(written(RUNNER), before);
    // A file that others can write is replaced even with the right contents.
    fs::set_permissions(&overlay.runner, fs::Permissions::from_mode(0o777)).unwrap();
    first.install_native(&fixture.root()).unwrap();
    assert_eq!(mode(&overlay.runner), 0o700);

    // Another version never touches the files a running game may be using.
    let second = payload(&[4; 80]).install_native(&fixture.root()).unwrap();
    assert_ne!(second.runner, overlay.runner);
    assert!(overlay.runner.is_file());
}

#[test]
fn unsafe_folders_and_incomplete_builds_are_refused() {
    let fixture = Fixture::new();
    let overlay = payload(&[2; 80]);
    let refused = |root: &Path| overlay.install_native(root).unwrap_err();

    let spaced = fixture.base.join("My PeliGames");
    assert!(refused(&spaced).contains("espaços"));
    let colon = fixture.base.join("Peli:Games");
    assert!(refused(&colon).contains("dois-pontos"));

    let component = fixture.root().join("components/Overlay");
    fs::create_dir_all(&component).unwrap();
    fs::set_permissions(&component, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(refused(&fixture.root()).contains("permissões privadas"));

    fs::set_permissions(&component, fs::Permissions::from_mode(0o700)).unwrap();
    let elsewhere = fixture.base.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    symlink(&elsewhere, component.join("overlay")).unwrap();
    assert!(refused(&fixture.root()).contains("permissões privadas"));
    assert_eq!(fs::read_dir(&elsewhere).unwrap().count(), 0);

    let empty = payload(&[]).install_native(&fixture.base.join("other"));
    assert!(empty.unwrap_err().contains("x86_64"));
}

#[test]
fn flatpak_steam_gets_its_own_copy_and_the_current_shortcut() {
    let fixture = Fixture::new();
    let root = fixture.root();
    let sandbox = fixture.base.join("steam/config/peligames-launcher");
    let preferences = paths::layout::join(&root, PREFERENCES);
    write_atomic_bytes(&preferences, br#"{"shortcut":"Control_L+F9"}"#, 0o600).unwrap();
    let overlay = payload(&[2; 80]).install_sandboxed(&root, &sandbox).unwrap();
    assert_eq!(overlay.root, sandbox);
    assert!(overlay.runner.starts_with(sandbox.join("overlay")));
    assert_eq!(shortcut_label(&sandbox), "Ctrl + F9");
    // Back to the default key, the old one must not stay in the copy.
    fs::remove_file(&preferences).unwrap();
    payload(&[2; 80]).install_sandboxed(&root, &sandbox).unwrap();
    assert_eq!(shortcut_label(&sandbox), "F8");
    fs::write(&preferences, vec![b' '; PREFERENCES_LIMIT as usize + 1]).unwrap();
    assert!(payload(&[2; 80]).install_sandboxed(&root, &sandbox).is_err());
}

#[test]
fn only_a_game_that_turns_it_on_installs_the_overlay() {
    let fixture = Fixture::new();
    let mut settings = AdvancedSettings::default();
    for off in [None, Some(false)] {
        settings.overlay_enabled = off;
        assert_eq!(prepare(&settings, &fixture.root()).unwrap(), None);
    }
    assert!(!fixture.root().exists());
    settings.overlay_enabled = Some(true);
    let overlay = prepare(&settings, &fixture.root()).unwrap().unwrap();
    assert!(overlay.runner.is_file());
}

/// Needs the real files: `cargo test -p peligames-core --features game-overlay`.
#[cfg(feature = "game-overlay")]
#[test]
fn the_embedded_runner_opens_the_command_and_leaves_its_diagnosis() {
    let fixture = Fixture::new();
    let settings = AdvancedSettings {
        overlay_enabled: Some(true),
        ..Default::default()
    };
    let overlay = prepare(&settings, &fixture.root()).unwrap().unwrap();
    let game = fixture.base.join("game");
    fs::create_dir(&game).unwrap();
    let status = std::process::Command::new(&overlay.runner)
        .args(["--", "/bin/sh", "-c", "exit 7"])
        .arg(game.join("Game.exe"))
        .env("PELI_OVERLAY_GENERAL", "1")
        .env("PELI_OVERLAY_DISABLED", "0")
        .env("PELI_OVERLAY_CONFIG_ROOT", &overlay.root)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(7));
    let session = last_session(&[fixture.root()], &game).unwrap();
    assert_eq!(session.level, Level::Warning);
    assert!(session.summary.contains("foi preparado"), "{session:?}");
}

#[test]
fn a_choice_of_an_older_version_counts_until_the_game_gets_its_own() {
    let fixture = Fixture::new();
    let profiles = fixture.root().join("components/FrameGeneration/profiles");
    fs::create_dir_all(&profiles).unwrap();
    let script = profiles.join("game.sh");
    let save = |overlay: bool| {
        let saved = serde_json::json!({
            "backend": "example", "enabled": true, "overlay_enabled": overlay,
        });
        fs::write(script.with_extension("json"), saved.to_string()).unwrap();
    };
    let settings = |enabled: bool, choice: Option<bool>| -> AdvancedSettings {
        serde_json::from_value(serde_json::json!({
            "schema_version": 2,
            "overlay_enabled": choice,
            "wrappers": [{"program": script, "arguments": "", "enabled": enabled}],
        }))
        .unwrap()
    };
    save(true);
    assert!(inherited(&settings(true, None), &fixture.root()));
    assert!(!inherited(&settings(true, Some(false)), &fixture.root()));
    assert!(!inherited(&settings(false, None), &fixture.root()));
    save(false);
    assert!(!inherited(&settings(true, None), &fixture.root()));
    assert!(!inherited(&AdvancedSettings::default(), &fixture.root()));
}
