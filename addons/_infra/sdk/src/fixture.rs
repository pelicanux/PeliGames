//! Small packages for tests, made from the template. Enable `fixture` only in `dev-dependencies`.
use crate::{manifest::Manifest, package};
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};

/// The template under another identifier, without an interface: add what the test needs.
pub fn manifest(id: &str) -> Manifest {
    let mut manifest: Manifest =
        serde_json::from_str(include_str!("../../template/manifest.json")).unwrap();
    manifest.id = id.into();
    manifest.name = format!("{id} name");
    manifest.contributions.clear();
    manifest.entrypoints.ui = None;
    manifest
}

/// Packs the manifest with `service` as the script of its service.
pub fn pack(manifest: Manifest, service: &str) -> Vec<u8> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let payload =
        std::env::temp_dir().join(format!("peligames-payload-{}-{number}", std::process::id()));
    let mut files = vec![("LICENSE", "GPL-3.0-only fixture"), ("bin/example-service", service)];
    if let Some(ui) = &manifest.entrypoints.ui {
        files.push((ui, r#"{"schema_version":1}"#));
    }
    for (name, content) in files {
        let file = payload.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }
    let bytes = package::pack(manifest.clone(), &payload);
    fs::remove_dir_all(payload).unwrap();
    bytes.unwrap()
}
