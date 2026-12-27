use std::{env, fs, path::PathBuf, process::Command};
pub fn build() {
    println!("cargo:rerun-if-env-changed=PELIGAMES_LAUNCH_HELPER");
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../launch-runtime");
    for file in ["Cargo.toml", "Cargo.lock", "release-features.json", "src"] {
        println!("cargo:rerun-if-changed={}", source.join(file).display());
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let target = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "x86_64" => "x86_64-unknown-linux-musl",
        "aarch64" => "aarch64-unknown-linux-musl",
        _ => return,
    };
    let binary = if let Some(path) = env::var_os("PELIGAMES_LAUNCH_HELPER") {
        PathBuf::from(path)
    } else {
        let artifacts = out.join("launch-runtime-target");
        let mut command = Command::new(env::var_os("CARGO").unwrap());
        command
            .args([
                "build",
                "--release",
                "--offline",
                "--locked",
                "--target",
                target,
                "--manifest-path",
            ])
            .arg(source.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(&artifacts)
            .args(["-j", "1"]);
        isolate(&mut command);
        let status = command.status().expect("iniciar compilação do PeliRun");
        assert!(
            status.success(),
            "Falha ao compilar o PeliRun para {target}"
        );
        artifacts.join(target).join("release/pelirun")
    };
    let architecture = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let bytes = fs::read(&binary).expect("ler PeliRun");
    assert!(
        static_elf(&bytes, &architecture),
        "O PeliRun deve ser um ELF estático da arquitetura do aplicativo"
    );
    let embedded = out.join("pelirun-embedded");
    fs::copy(binary, &embedded).expect("incorporar PeliRun");
    println!(
        "cargo:rustc-env=PELIGAMES_NATIVE_HELPER={}",
        embedded.display()
    );
}

fn static_elf(bytes: &[u8], architecture: &str) -> bool {
    if bytes.len() < 64 || &bytes[..6] != b"\x7fELF\x02\x01" {
        return false;
    }
    let u16_at = |i| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let machine = match architecture {
        "x86_64" => 62,
        "aarch64" => 183,
        _ => return false,
    };
    if u16_at(18) != machine {
        return false;
    }
    let offset = u64::from_le_bytes(bytes[32..40].try_into().unwrap());
    let stride = u16_at(54) as u64;
    let count = u16_at(56) as u64;
    if stride < 56 || count == 0 {
        return false;
    }
    (0..count).all(|i| {
        let Some(at) = i
            .checked_mul(stride)
            .and_then(|i| offset.checked_add(i))
            .and_then(|i| usize::try_from(i).ok())
        else {
            return false;
        };
        let Some(header) = bytes.get(at..).and_then(|bytes| bytes.get(..56)) else {
            return false;
        };
        // PT_INTERP would require the host/Steam runtime's dynamic loader.
        u32::from_le_bytes(header[..4].try_into().unwrap()) != 3
    })
}

/// A payload is its own Cargo build: flags and the job server of the launcher stay out of it.
pub(crate) fn isolate(command: &mut Command) {
    for key in ["RUSTFLAGS", "CARGO_MAKEFLAGS", "MAKEFLAGS", "MFLAGS"] {
        command.env_remove(key);
    }
    command.env("CARGO_ENCODED_RUSTFLAGS", remapped_rustflags());
}

/// Embedded payloads must not carry build-machine paths (panic locations).
/// Later prefixes take precedence, so the general home folder comes first.
fn remapped_rustflags() -> String {
    use std::{env, path::PathBuf};
    let home = env::var_os("HOME").map(PathBuf::from);
    let mut prefixes: Vec<(PathBuf, &str)> = Vec::new();
    if let Some(home) = &home {
        prefixes.push((home.clone(), "/home"));
    }
    let cargo = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".cargo")));
    let rustup = env::var_os("RUSTUP_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".rustup")));
    if let Some(cargo) = cargo {
        prefixes.push((cargo, "/cargo"));
    }
    if let Some(rustup) = rustup {
        prefixes.push((rustup, "/rustup"));
    }
    if let Ok(root) = PathBuf::from("../..").canonicalize() {
        prefixes.push((root, "/peligames"));
    }
    prefixes
        .iter()
        .map(|(from, to)| format!("--remap-path-prefix={}={to}", from.display()))
        .collect::<Vec<_>>()
        .join("\x1f")
}
