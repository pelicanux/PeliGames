//! Embeds the installer signature verifier (osslsigncode) prepared by
//! `scripts/installer-verifier.sh`, so it does not depend on distribution packages or PATH.
use std::{env, fs, path::PathBuf, process::Command};

pub fn embed() {
    let manifest =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/installer-verifier.json");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rerun-if-env-changed=PELIGAMES_INSTALLER_VERIFIER");
    let manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(manifest).expect("installer verifier manifest"))
            .expect("valid installer verifier manifest");
    let version = manifest["version"].as_str().expect("verifier version");
    println!("cargo:rustc-env=PELIGAMES_INSTALLER_VERIFIER_VERSION={version}");
    let payload = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("installer-verifier.gz");
    if let Some(source) = env::var_os("PELIGAMES_INSTALLER_VERIFIER") {
        let source = PathBuf::from(source);
        println!("cargo:rerun-if-changed={}", source.display());
        let decoded = Command::new("gzip")
            .arg("-dc")
            .arg(&source)
            .output()
            .expect("read compressed installer verifier");
        assert!(
            decoded.status.success() && elf_for_target(&decoded.stdout),
            "Installer verifier is not a Linux ELF for the target architecture"
        );
        fs::copy(source, &payload).expect("embed installer verifier");
    } else {
        // Compiling must not reach the network, so only the build scripts prepare the verifier.
        // Without it the launcher refuses to install launchers: never publish that build.
        assert_ne!(
            env::var("PROFILE").as_deref(),
            Ok("release"),
            "PELIGAMES_INSTALLER_VERIFIER is not set: use scripts/build-release.sh, or prepare the \
             verifier with scripts/installer-verifier.sh"
        );
        println!(
            "cargo:warning=installer verifier not embedded: this build cannot install launchers"
        );
        fs::write(&payload, []).expect("installer verifier placeholder");
    }
    println!(
        "cargo:rustc-env=PELIGAMES_INSTALLER_VERIFIER_EMBEDDED={}",
        payload.display()
    );
}

fn elf_for_target(bytes: &[u8]) -> bool {
    let machine = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => [62, 0],
        Ok("aarch64") => [183, 0],
        _ => return false,
    };
    bytes.len() >= 64 && &bytes[..7] == b"\x7fELF\x02\x01\x01" && bytes[18..20] == machine
}
