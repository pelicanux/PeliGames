use peligames_addon_kit::{
    catalog::{Artifact, Entry},
    fixture,
    manifest::Capability,
    package,
    protocol::LaunchContext,
    registry::{self, Store},
};
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
#[allow(dead_code)]
#[path = "../../../tools/storage_layout.rs"]
mod layout;
const HOST: &str = "0.5.5";
const PLATFORM: &str = "linux-x86_64";
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "peligames-native-addon-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn store(&self) -> Store {
        Store {
            packages: self.0.join(layout::ADDON_PACKAGES),
            state_file: self.0.join(layout::ADDON_STATE),
        }
    }
    fn install(&self, version: &str, native: bool) -> PathBuf {
        let mut manifest = fixture::manifest("fixture-native");
        manifest.version = version.into();
        manifest.component_directory = Some("components/Fixture".into());
        if native {
            manifest.capabilities.push(Capability::NativeLaunch);
        }
        // The fixture implements the native entrypoint contract and passes literal argv on.
        let service = format!("#!/bin/sh\n[ \"$1\" = --peligames-launch ] || exit 90\nprintf '%s\\n' \"$2\"\nshift 3\nexport FIXTURE_VERSION={version}\nexec \"$@\"\n");
        let bytes = fixture::pack(manifest.clone(), &service);
        let entry=Entry {presentation:None, manifest, artifacts:BTreeMap::from([(PLATFORM.into(),Artifact {url:"https://github.com/pelicanux/PeliGames/releases/download/fixture/native.zip".into(),bytes:bytes.len() as u64,sha256:package::digest(&bytes)})])};
        let receipt = package::prepare(&self.store().packages, &entry, PLATFORM, &bytes).unwrap();
        self.store()
            .register(&[receipt.clone()], HOST, PLATFORM)
            .unwrap();
        registry::entrypoint(&self.store(), "fixture-native", true, HOST, PLATFORM).unwrap()
    }
    fn command(&self) -> Command {
        let context = LaunchContext {
            component_directory: "/untrusted/input".into(),
            settings: serde_json::json!({"enabled":true}),
            gamescope: false,
            monitoring: false,
            options: vec![],
        };
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_pelirun"));
        cmd.env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.0)
            .current_dir(&self.0)
            .arg("--addon")
            .arg("fixture-native")
            .arg(&self.0)
            .arg(HOST)
            .arg(serde_json::to_string(&context).unwrap())
            .arg("--");
        cmd
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs a program written by the test. A process that another test is starting may still hold the
/// new file open for writing, and until then neither the test nor PeliRun can execute it.
trait Retrying {
    fn output_retrying(&mut self) -> Output;
}
impl Retrying for Command {
    fn output_retrying(&mut self) -> Output {
        for _ in 0..100 {
            match self.output() {
                Err(error) if error.raw_os_error() == Some(libc::ETXTBSY) => {}
                Ok(output)
                    if String::from_utf8_lossy(&output.stderr).contains("Text file busy") => {}
                result => return result.unwrap(),
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the program stayed open for writing")
    }
}

#[test]
fn verified_native_package_receives_host_path_and_preserves_argv_exit_and_environment() {
    let f = Fixture::new();
    f.install("0.1.0", true);
    f.install("0.2.0", true);
    f.store()
        .select("fixture-native", "0.2.0", HOST, PLATFORM)
        .unwrap();
    let output = f
        .command()
        .env("KEEP_ME", "value")
        .args([
            "/bin/sh",
            "-c",
            "printf '%s\\n' \"$FIXTURE_VERSION\" \"$KEEP_ME\" \"$PWD\" \"$@\"; exit 23",
            "fixture",
            ";literal",
            "space arg",
            "ç",
        ])
        .output_retrying();
    assert_eq!(
        output.status.code(),
        Some(23),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let mut lines = text.lines();
    let context: LaunchContext = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(context.component_directory, f.0.join("components/Fixture"));
    assert_eq!(
        lines.collect::<Vec<_>>(),
        vec![
            "0.2.0",
            "value",
            f.0.to_str().unwrap(),
            ";literal",
            "space arg",
            "ç"
        ]
    );
    f.store()
        .select("fixture-native", "0.1.0", HOST, PLATFORM)
        .unwrap();
    let output = f.command().arg("/usr/bin/env").output_retrying();
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("FIXTURE_VERSION=0.1.0"));
}

#[test]
fn disabled_and_removed_packages_bypass_stale_launch_commands() {
    let f = Fixture::new();
    f.install("0.1.0", true);
    f.store()
        .enable("fixture-native", false, HOST, PLATFORM)
        .unwrap();
    for removed in [false, true] {
        if removed {
            f.store().remove("fixture-native", "0.1.0").unwrap();
        }
        let output = f
            .command()
            .args([
                "/bin/sh",
                "-c",
                "printf '%s' \"$1\"; exit 19",
                "fixture",
                "literal ; command",
            ])
            .output_retrying();
        assert_eq!(output.status.code(), Some(19));
        assert_eq!(output.stdout, b"literal ; command");
    }
}

#[test]
fn a_version_that_vanished_from_disk_opens_the_game_without_the_integration() {
    let f = Fixture::new();
    let service = f.install("0.1.0", true);
    let version = service.parent().unwrap().parent().unwrap();
    assert!(version.ends_with("fixture-native/0.1.0"));
    fs::remove_dir_all(version).unwrap();
    let output = f
        .command()
        .args(["/bin/sh", "-c", "printf '%s' \"$1\"; exit 19", "fixture", "literal ; command"])
        .output_retrying();
    assert_eq!(output.status.code(), Some(19), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.stdout, b"literal ; command");
}

#[test]
fn a_profile_opens_the_game_when_the_integration_and_the_overlay_are_both_gone() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let service = f.install("0.1.0", true);
    let folder = f.0.join("Peli Run");
    fs::create_dir_all(folder.join("profiles")).unwrap();
    let helper = folder.join("pelirun");
    fs::copy(env!("CARGO_BIN_EXE_pelirun"), &helper).unwrap();
    let overlay = f.0.join("overlay/peligames-overlay-run");
    fs::create_dir(overlay.parent().unwrap()).unwrap();
    fs::write(&overlay, "#!/bin/sh\nprintf 'overlay\\n'\nshift\nexec \"$@\"\n").unwrap();
    fs::set_permissions(&overlay, fs::Permissions::from_mode(0o700)).unwrap();
    let mut words: Vec<_> = f.command().get_args().map(|word| word.to_str().unwrap().to_owned()).collect();
    words.insert(0, helper.to_str().unwrap().into());
    words.extend([overlay.to_str().unwrap().into(), "--".into(), "__PELIGAMES_COMMAND__".into()]);
    let profile = folder.join("profiles/fixture-game.json");
    let content = serde_json::json!({
        "version": 2, "id": "fixture-game", "installation": f.0, "command": words,
        "environment": {"PELI_OVERLAY_GENERAL": "1"}, "extra_args": ["last arg"],
    });
    fs::write(&profile, content.to_string()).unwrap();
    fs::set_permissions(profile, fs::Permissions::from_mode(0o600)).unwrap();
    let opened = || {
        let script = "printf '%s\\n' \"${FIXTURE_VERSION-none}\" \"${PELI_OVERLAY_GENERAL-none}\" \"$@\"";
        let output = Command::new(&helper)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &f.0)
            .args(["--profile", "fixture-game", "--", "/bin/sh", "-c", script, "game", "first arg"])
            .output_retrying();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        // The service prints its context first.
        let text = String::from_utf8(output.stdout).unwrap();
        text.lines().filter(|line| !line.starts_with('{')).map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(opened(), ["overlay", "0.1.0", "1", "first arg", "last arg"]);
    fs::remove_dir_all(overlay.parent().unwrap()).unwrap();
    assert_eq!(opened(), ["0.1.0", "none", "first arg", "last arg"]);
    fs::remove_dir_all(service.parent().unwrap().parent().unwrap()).unwrap();
    assert_eq!(opened(), ["none", "none", "first arg", "last arg"]);
}

#[test]
fn an_epic_game_opens_through_the_integration_and_without_it_once_disabled() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    f.install("0.1.0", true);
    let prefix = f.0.join("compat/game/pfx");
    fs::create_dir_all(&prefix).unwrap();
    let proton = f.0.join("Epic Proton");
    let script = "#!/bin/sh\nprintf '%s\\n' \"${FIXTURE_VERSION-none}\" \"$@\"\n";
    fs::write(&proton, script).unwrap();
    fs::set_permissions(&proton, fs::Permissions::from_mode(0o700)).unwrap();
    let mut words = vec![env!("CARGO_BIN_EXE_pelirun").to_owned()];
    words.extend(f.command().get_args().map(|word| word.to_str().unwrap().to_owned()));
    words.push("__PELIGAMES_EPIC_PROTON__".into());
    let routes = f.0.join("routes.json");
    let content = serde_json::json!({"game": {
        "id": "game", "compat": f.0.join("compat/game"), "prefix": prefix, "executable": null,
        "proton": null, "command": words, "environment": {}, "arguments": ["last arg"],
        "legacy_adapter": "",
    }});
    fs::write(&routes, content.to_string()).unwrap();
    fs::set_permissions(&routes, fs::Permissions::from_mode(0o600)).unwrap();
    let opened = || {
        let output = Command::new(env!("CARGO_BIN_EXE_pelirun"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &f.0)
            .env("WINEPREFIX", &prefix)
            .arg("--epic-runtime")
            .arg(&routes)
            .arg("--")
            .arg(&proton)
            .args(["run", "game.exe"])
            .output_retrying();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        // The service prints its context first.
        let text = String::from_utf8(output.stdout).unwrap();
        text.lines().filter(|line| !line.starts_with('{')).map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(opened(), ["0.1.0", "run", "game.exe", "last arg"]);
    f.store().enable("fixture-native", false, HOST, PLATFORM).unwrap();
    assert_eq!(opened(), ["none", "run", "game.exe", "last arg"]);
}

#[test]
fn a_sandbox_that_cannot_see_the_launcher_folder_opens_the_game_without_the_integration() {
    let f = Fixture::new();
    f.install("0.1.0", true);
    let hidden = f.0.join("not visible here");
    let mut words: Vec<_> = f.command().get_args().map(|word| word.to_owned()).collect();
    assert_eq!(words[2], f.0);
    words[2] = hidden.clone().into();
    let output = Command::new(env!("CARGO_BIN_EXE_pelirun"))
        .args(words)
        .args(["/bin/sh", "-c", "printf '%s|%s' \"${FIXTURE_VERSION-none}\" \"$1\"; exit 19", "game", "an arg"])
        .env_remove("FIXTURE_VERSION")
        .output_retrying();
    assert_eq!(output.status.code(), Some(19), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.stdout, b"none|an arg");
    assert!(!hidden.exists());
}

#[test]
fn tampered_payload_or_missing_capability_never_starts_a_game() {
    for native in [true, false] {
        let f = Fixture::new();
        let service = f.install("0.1.0", native);
        if native {
            fs::write(service, b"#!/bin/sh\nexit 0\n").unwrap();
        }
        let marker = f.0.join("executed");
        let output = f
            .command()
            .arg("/usr/bin/touch")
            .arg(&marker)
            .output_retrying();
        assert!(!output.status.success());
        assert!(!marker.exists());
    }
}

#[test]
fn exported_legacy_profile_uses_registry_and_bypasses_a_disabled_package() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    f.install("0.1.0", true);
    let runner = f.0.join("runner");
    fs::create_dir(&runner).unwrap();
    let helper = runner.join("pelirun");
    fs::copy(env!("CARGO_BIN_EXE_pelirun"), &helper).unwrap();
    fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
    let legacy =
        f.0.join("components/FrameGeneration/profiles/fixture-game.sh");
    fs::create_dir_all(legacy.parent().unwrap()).unwrap();
    fs::write(&legacy, b"#!/bin/sh\nexit 88\n").unwrap();
    fs::set_permissions(&legacy, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        legacy.with_extension("json"),
        br#"{"backend":"fixture-native","enabled":true}"#,
    )
    .unwrap();
    fs::create_dir(runner.join("profiles")).unwrap();
    let profile = runner.join("profiles/fixture-game.json");
    fs::write(&profile,serde_json::to_vec(&serde_json::json!({"version":2,"id":"fixture-game","installation":f.0,"command":[legacy,"__PELIGAMES_COMMAND__"],"environment":{},"extra_args":[]})).unwrap()).unwrap();
    fs::set_permissions(profile, fs::Permissions::from_mode(0o600)).unwrap();
    let run = || {
        let mut command = Command::new(&helper);
        command
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &f.0)
            .args([
                "--profile",
                "fixture-game",
                "--",
                "/bin/sh",
                "-c",
                "printf '%s\\n' \"${FIXTURE_VERSION:-bypass}\" \"$@\"; exit 17",
                "fixture",
                ";literal",
                "space arg",
            ]);
        command.output_retrying()
    };
    let output = run();
    assert_eq!(
        output.status.code(),
        Some(17),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("0.1.0\n;literal\nspace arg\n"));
    f.store()
        .enable("fixture-native", false, HOST, PLATFORM)
        .unwrap();
    let output = run();
    assert_eq!(output.status.code(), Some(17));
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "bypass\n;literal\nspace arg\n"
    );
    assert!(legacy.is_file());
    // Enabled again, so that only the saved settings can keep the integration out.
    f.store().enable("fixture-native", true, HOST, PLATFORM).unwrap();
    let bypassed = |case: &str| {
        let output = run();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(17), "{case}: {error}");
        let printed = String::from_utf8(output.stdout).unwrap();
        assert_eq!(printed, "bypass\n;literal\nspace arg\n", "{case}");
    };
    for broken in ["{\"backend\":", "{\"enabled\":true}", "{\"backend\":\"../out\"}"] {
        fs::write(legacy.with_extension("json"), broken).unwrap();
        bypassed(broken);
    }
    fs::remove_file(legacy.with_extension("json")).unwrap();
    bypassed("missing");
}
