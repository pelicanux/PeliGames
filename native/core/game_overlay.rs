//! Builds the in-game overlay (tools/game-overlay) and hands it to the crate that embeds it.
//! Without the `game-overlay` feature, with the publication switch off or away from Linux
//! x86_64, the payload is empty and nothing is compiled: add-on services and unit tests do not carry the overlay.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

const TARGET: &str = "x86_64-unknown-linux-gnu";

/// Texts that tell a current build from an outdated one. The renderer, the runner and the
/// audit library exchange these names, so mixing versions would fail inside a game.
struct Payload {
    variable: &'static str,
    file: &'static str,
    markers: &'static [&'static str],
}
const PAYLOADS: [Payload; 3] = [
    Payload {
        variable: "PELIGAMES_OVERLAY_RUNNER",
        file: "peligames-overlay-run",
        markers: &["settings/frame-overlay.json"],
    },
    Payload {
        variable: "PELIGAMES_OVERLAY_RENDERER",
        file: "libpeligames_game_overlay.so",
        markers: &[
            "peligames_overlay_capture_api_v1",
            "peligames_overlay_mako_fps_api_v1",
            "peligames_overlay_present_counter_api_v1",
            "peligames_overlay_cursor_api_v1",
            "runtime/capture-overlay.json",
        ],
    },
    Payload {
        variable: "PELIGAMES_OVERLAY_AUDIT",
        file: "libpeligames_overlay_audit.so",
        markers: &["peligames_overlay_audit_cursor_api_v1"],
    },
];

pub fn embed() {
    println!("cargo:rerun-if-env-changed=PELIGAMES_OVERLAY_BUNDLE");
    let embedded = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("game-overlay");
    fs::create_dir_all(&embedded).expect("criar a pasta do overlay");
    let wanted = env::var_os("CARGO_FEATURE_GAME_OVERLAY").is_some()
        && published()
        && env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux")
        && env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64");
    let built = wanted.then(|| match env::var_os("PELIGAMES_OVERLAY_BUNDLE") {
        Some(bundle) => {
            let bundle = PathBuf::from(bundle);
            println!("cargo:rerun-if-changed={}", bundle.display());
            [bundle.clone(), bundle.clone(), bundle]
        }
        None => compile(),
    });
    for (index, payload) in PAYLOADS.iter().enumerate() {
        let bytes = match &built {
            Some(folders) => {
                let path = folders[index].join(payload.file);
                let bytes = fs::read(&path).unwrap_or_else(|error| {
                    panic!("Ler o overlay em {}: {error}", path.display())
                });
                check(payload, &bytes);
                bytes
            }
            None => Vec::new(),
        };
        let target = embedded.join(payload.file);
        fs::write(&target, bytes).expect("incorporar o overlay");
        println!("cargo:rustc-env={}={}", payload.variable, target.display());
    }
}

/// The switch that PeliRun also obeys. `launch_helper` already watches the file.
fn published() -> bool {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../launch-runtime/release-features.json");
    let text = fs::read_to_string(path).expect("ler release-features.json");
    let features: serde_json::Value = serde_json::from_str(&text).expect("release-features.json");
    features["experimental_frame_generation"] == true
}

/// The folder with each file of `PAYLOADS`, in the same order.
fn compile() -> [PathBuf; 3] {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sources = repository.join("tools/game-overlay");
    for source in [
        sources.clone(),
        repository.join("tools/storage_layout.rs"),
        repository.join("addons/_infra/shared/config"),
        repository.join("addons/_infra/shared/capture-contract"),
    ] {
        watch(&source);
    }
    // The renderer library and the runner come from one build.
    let renderer = build(
        &sources.join("Cargo.toml"),
        "overlay-render-target",
        &["--lib", "--bin", "peligames-overlay-run"],
    );
    let audit = build(&sources.join("audit/Cargo.toml"), "overlay-audit-target", &[]);
    [renderer.clone(), renderer, audit]
}

fn build(manifest: &Path, folder: &str, selection: &[&str]) -> PathBuf {
    let artifacts = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(folder);
    let mut command = Command::new(env::var_os("CARGO").unwrap());
    command
        .args(["build", "--release", "--locked", "--offline", "-j", "2"])
        .args(["--target", TARGET, "--manifest-path"])
        .arg(manifest)
        .arg("--target-dir")
        .arg(&artifacts)
        .args(selection);
    super::launch_helper::isolate(&mut command);
    let status = command.status().expect("iniciar a compilação do overlay");
    assert!(
        status.success(),
        "Falha ao compilar o overlay de tools/game-overlay."
    );
    artifacts.join(TARGET).join("release")
}

fn watch(path: &Path) {
    println!("cargo:rerun-if-changed={}", path.display());
    if path.is_dir() {
        for entry in fs::read_dir(path).expect("fontes do overlay").flatten() {
            if entry.file_name() != "target" {
                watch(&entry.path());
            }
        }
    }
}

fn check(payload: &Payload, bytes: &[u8]) {
    let Payload { file, markers, .. } = payload;
    assert!(
        bytes.len() >= 64 && bytes.starts_with(b"\x7fELF\x02\x01\x01") && bytes[18..20] == [62, 0],
        "{file} não é um ELF Linux x86_64."
    );
    for marker in *markers {
        assert!(
            bytes
                .windows(marker.len())
                .any(|part| part == marker.as_bytes()),
            "{file} está desatualizado (falta {marker}): recompile tools/game-overlay."
        );
    }
}
