use super::*;
use std::{
    fs,
    sync::atomic::{AtomicU64, Ordering},
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "peligames-hub-fixture-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn manager(&self) -> Manager {
        Manager::new(self.0.clone(), "0.5.5".into())
    }
    fn archive(&self, version: &str) -> (PathBuf, String) {
        let mut manifest: Manifest = serde_json::from_str(include_str!(
            "../../../../addons/_infra/template/manifest.json"
        ))
        .unwrap();
        manifest.id = "local-experiment".into();
        manifest.version = version.into();
        manifest.entrypoints.service = None;
        let payload = self.0.join(format!("payload-{version}"));
        fs::create_dir_all(payload.join("ui")).unwrap();
        fs::write(
            payload.join("ui/index.js"),
            "export function createAddon(host) { return host; }",
        )
        .unwrap();
        fs::write(payload.join("LICENSE"), "GPL-3.0-only fixture").unwrap();
        let bytes = package::pack(manifest, &payload).unwrap();
        let digest = package::digest(&bytes);
        let file = self.0.join(format!("local-experiment-{version}.zip"));
        fs::write(&file, bytes).unwrap();
        (file, digest)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn progress() -> Arc<dyn Fn(Progress) + Send + Sync> {
    Arc::new(|_| {})
}
#[tokio::test]
async fn local_versions_selection_enable_and_uninstall_preserve_game_files() {
    let f = Fixture::new();
    let manager = f.manager();
    let game = f.0.join("game");
    fs::create_dir(&game).unwrap();
    fs::write(game.join("Game.exe"), b"unchanged").unwrap();
    for version in ["0.1.0", "0.2.0"] {
        let (path, sha) = f.archive(version);
        let plan = manager.inspect(&path).unwrap();
        assert_eq!(plan.sha256, sha);
        manager
            .run(Operation::Import(path, sha), progress())
            .await
            .unwrap();
    }
    let state = manager
        .run(
            Operation::Select("local-experiment".into(), "0.1.0".into()),
            progress(),
        )
        .await
        .unwrap();
    assert_eq!(
        state.state.addons["local-experiment"].selected.as_deref(),
        Some("0.1.0")
    );
    assert_eq!(state.state.addons["local-experiment"].versions.len(), 2);
    let state = manager
        .run(
            Operation::Enable("local-experiment".into(), false),
            progress(),
        )
        .await
        .unwrap();
    assert!(!state.state.addons["local-experiment"].enabled);
    assert!(
        state
            .entries()
            .iter()
            .any(|e| e.manifest.id == "local-experiment")
    );
    let state = manager
        .run(Operation::Remove("local-experiment".into()), progress())
        .await
        .unwrap();
    assert!(!state.state.addons.contains_key("local-experiment"));
    assert_eq!(fs::read(game.join("Game.exe")).unwrap(), b"unchanged");
}
#[tokio::test]
async fn inspected_archive_must_not_change_before_import() {
    let f = Fixture::new();
    let manager = f.manager();
    let (path, sha) = f.archive("0.1.0");
    fs::write(&path, b"changed").unwrap();
    assert!(
        manager
            .run(Operation::Import(path, sha), progress())
            .await
            .is_err()
    );
    assert!(manager.snapshot().await.unwrap().state.addons.is_empty());
}
#[test]
fn invalid_catalog_does_not_replace_a_valid_cache() {
    let f = Fixture::new();
    let path = f.0.join("catalog.json");
    let original = include_bytes!("../../../../addons/_infra/config/catalog.json");
    catalog::publish_at(&path, original).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(catalog::publish_at(&path, b"broken").is_err());
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!catalog::load_at(&path).unwrap().1);
    fs::write(&path, b"broken").unwrap();
    let (catalog, warning) = catalog::load_at(&path).unwrap();
    assert!(warning);
    assert!(!catalog.addons.is_empty());
    assert_eq!(fs::read(&path).unwrap(), b"broken");
}
#[tokio::test]
async fn failed_pinned_uninstall_reports_the_actual_disabled_state() {
    let f = Fixture::new();
    let manager = f.manager();
    let (path, sha) = f.archive("0.1.0");
    manager
        .run(Operation::Import(path, sha), progress())
        .await
        .unwrap();
    let store = manager.store();
    store
        .pin("local-experiment", "0.1.0", "game-profile", true)
        .unwrap();
    assert!(
        manager
            .run(Operation::Remove("local-experiment".into()), progress())
            .await
            .is_err()
    );
    let current = manager.snapshot().await.unwrap();
    assert!(!current.state.addons["local-experiment"].enabled);
    assert!(
        current.state.addons["local-experiment"]
            .versions
            .contains_key("0.1.0")
    );
}
