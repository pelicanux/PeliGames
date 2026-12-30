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
            payload.join("ui/index.native.json"),
            r#"{"schema_version":1}"#,
        )
        .unwrap();
        fs::write(payload.join("LICENSE"), "GPL-3.0-only fixture").unwrap();
        fs::write(
            payload.join(catalog::PACKAGE_PAGE),
            r#"{"summary":{"en":"An experiment","pt-BR":"Um experimento"},"icon":"asset:addons/experiment.svg",
                "screenshots":[{"image":"https://example.com/screen.png"},{"image":"asset:addons/screen.png"}]}"#,
        )
        .unwrap();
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
async fn an_imported_package_shows_the_store_page_it_brings() {
    let f = Fixture::new();
    let manager = f.manager();
    let (path, sha) = f.archive("0.1.0");
    manager.run(Operation::Import(path, sha), progress()).await.unwrap();
    let entries = manager.snapshot().await.unwrap().entries();
    let entry = entries.iter().find(|entry| entry.manifest.id == "local-experiment").unwrap();
    let page = entry.presentation.as_ref().expect("the page of the package");
    assert_eq!(page.summary["pt-BR"], "Um experimento");
    assert_eq!(page.icon.as_deref(), Some("asset:addons/experiment.svg"));
    // Nobody reviewed this page, so it does not make the launcher fetch a picture.
    let pictures: Vec<_> = page.screenshots.iter().map(|shot| shot.image.as_str()).collect();
    assert_eq!(pictures, ["asset:addons/screen.png"]);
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

/// The first add-on of the catalog, installed in `versions` with the last one in use.
fn installed(versions: &[&str], local: bool) -> (Overview, peligames_addon_kit::catalog::Entry) {
    use peligames_addon_kit::registry::{Installed, InstalledVersion};
    let (catalog, _) = catalog::load_at(Path::new("/nonexistent/catalog.json")).unwrap();
    let mut entry = catalog.addons[0].clone();
    entry.manifest.version = "0.10.0".into();
    let platform = entry.artifacts.keys().next().unwrap().clone();
    let mut state = State::default();
    let addon = Installed {
        selected: versions.last().map(|version| version.to_string()),
        enabled: true,
        versions: versions
            .iter()
            .map(|version| {
                let record = InstalledVersion {
                    local,
                    manifest: entry.manifest.clone(),
                    archive_sha256: String::new(),
                    contents_sha256: String::new(),
                    consumers: Default::default(),
                };
                (version.to_string(), record)
            })
            .collect(),
    };
    state.addons.insert(entry.manifest.id.clone(), addon);
    let overview = Overview {
        catalog,
        catalog_warning: false,
        mangohud_installed: false,
        state,
        platform,
        host_version: "0.5.5".into(),
        contributions: Vec::new(),
        pages: Default::default(),
    };
    (overview, entry)
}

#[test]
fn an_update_is_a_newer_downloadable_version() {
    let (overview, entry) = installed(&["0.9.0"], false);
    let status = overview.status(&entry);
    assert_eq!(status.update.as_deref(), Some("0.10.0"), "versions are not text");
    assert!(status.enabled && !status.local && !status.configurable);

    let (overview, entry) = installed(&["0.9.0"], true);
    let status = overview.status(&entry);
    assert_eq!(status.update.as_deref(), Some("0.10.0"), "an imported package has updates too");
    assert!(status.local);

    for (version, local) in [("0.10.0", false), ("0.11.0", false), ("0.10.0", true), ("0.11.0", true)] {
        let (overview, entry) = installed(&[version], local);
        let status = overview.status(&entry);
        assert_eq!(status.update, None, "{version}, local: {local}");
        assert_eq!(status.local, local);
    }

    let (mut overview, entry) = installed(&["0.9.0"], false);
    overview.platform = "other-system".into();
    let status = overview.status(&entry);
    assert_eq!((status.update, status.download_bytes), (None, None));
}

#[test]
fn the_kept_versions_are_listed_from_the_newest() {
    let (overview, entry) = installed(&["0.9.0", "0.10.0", "0.2.0"], false);
    let status = overview.status(&entry);
    assert_eq!(status.versions, ["0.10.0", "0.9.0", "0.2.0"]);
    assert_eq!(status.installed.as_deref(), Some("0.2.0"));
    let (mut overview, entry) = installed(&["0.9.0"], false);
    overview.state.addons.clear();
    let status = overview.status(&entry);
    assert!(status.installed.is_none() && !status.enabled && status.download_bytes.is_some());
}

#[test]
fn a_version_of_the_previous_interface_is_not_offered() {
    let (mut overview, entry) = installed(&["0.8.0", "0.10.0", "0.9.0"], false);
    let addon = overview.state.addons.get_mut(&entry.manifest.id).unwrap();
    let old = &mut addon.versions.get_mut("0.8.0").unwrap().manifest;
    old.entrypoints.ui = Some("ui/index.js".into());
    assert!(!has_native_ui(old) && has_native_ui(&entry.manifest));
    assert_eq!(overview.status(&entry).versions, ["0.10.0", "0.9.0"]);
}

/// A language left out makes the store show another language in its place.
#[test]
fn every_store_page_is_written_in_all_of_its_languages() {
    fn check(value: &serde_json::Value, place: &str) {
        let Some(fields) = value.as_object() else {
            for (index, item) in value.as_array().into_iter().flatten().enumerate() {
                check(item, &format!("{place}[{index}]"));
            }
            return;
        };
        if !fields.contains_key("en") && !fields.contains_key("pt-BR") {
            fields.iter().for_each(|(name, item)| check(item, &format!("{place}.{name}")));
            return;
        }
        let size = |text: &serde_json::Value| text.as_array().map_or(1, Vec::len);
        let sizes: Vec<_> = ["en", "pt-BR"].map(|language| fields.get(language).map(size)).into();
        assert!(sizes[0].is_some() && sizes[0] == sizes[1], "{place}: {sizes:?}");
    }
    let catalog = include_bytes!("../../../../addons/_infra/config/catalog.json");
    let catalog: serde_json::Value = serde_json::from_slice(catalog).unwrap();
    let addons = catalog["addons"].as_array().unwrap();
    assert!(!addons.is_empty());
    for addon in addons {
        check(&addon["presentation"], addon["manifest"]["id"].as_str().unwrap());
    }
}
