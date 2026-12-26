use super::*;
use std::{
    fs,
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let p = std::env::temp_dir().join(format!(
            "peligames-native-fixture-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn invalid_preferences_preserve_the_last_saved_state() {
    let f = Fixture::new();
    let host = DesktopServices::open(f.0.clone()).unwrap();
    let mut preferences = preferences::Preferences::default();
    preferences.cover_width = 120.;
    preferences.language = "en".into();
    host.save_preferences(&preferences).unwrap();
    let valid = host.preferences().unwrap();
    preferences.scale = f32::NAN;
    assert!(host.save_preferences(&preferences).is_err());
    assert_eq!(host.preferences().unwrap(), valid);
}
#[test]
fn rescanning_empty_steam_home_preserves_manual_entries_and_removal_keeps_game_files() {
    let f = Fixture::new();
    let host = DesktopServices::open(f.0.join("config")).unwrap();
    let executable = f.0.join("separate-game/Game.exe");
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, b"fixture").unwrap();
    let game = library::LibraryGame {
        favorite: true,
        minutes: 5,
        ..library::LibraryGame::from_info(GameInfo {
            name: "Fixture".into(),
            path: executable.to_string_lossy().into_owned(),
            launcher: "PeliGames".into(),
            app_id: None,
            cover_url: None,
        })
    };
    host.add_library_entry(game.clone()).unwrap();
    assert_eq!(
        host.scan_library(&f.0.join("empty-home")).unwrap(),
        vec![game.clone()]
    );
    assert!(host.remove_library_entry(game.id()).unwrap().is_empty());
    assert_eq!(fs::read(executable).unwrap(), b"fixture");
}
#[test]
fn corrupt_saved_library_is_reported_and_never_overwritten_by_scan() {
    let f = Fixture::new();
    let host = DesktopServices::open(f.0.clone()).unwrap();
    let file = f.0.join("library/native-library.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"incomplete data").unwrap();
    assert!(host.scan_library(&f.0.join("empty-home")).is_err());
    assert_eq!(fs::read(file).unwrap(), b"incomplete data");
}
#[test]
fn malformed_incoming_game_cannot_overwrite_a_saved_entry() {
    let f = Fixture::new();
    let host = DesktopServices::open(f.0.clone()).unwrap();
    let game = library::LibraryGame::from_info(GameInfo {
        name: "".into(),
        path: "relative.exe".into(),
        launcher: "PeliGames".into(),
        app_id: None,
        cover_url: None,
    });
    assert!(host.add_library_entry(game).is_err());
    assert!(host.library().unwrap().is_empty());
}

#[test]
fn absent_addon_registry_is_empty_and_corruption_is_reported() {
    let f = Fixture::new();
    let host = DesktopServices::open(f.0.clone()).unwrap();
    assert!(host.addon_overview().unwrap().state.addons.is_empty());
    let file = f.0.join("settings/addons.json");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"broken registry").unwrap();
    assert!(host.addon_overview().is_err());
    assert_eq!(fs::read(file).unwrap(), b"broken registry");
}

#[test]
fn legacy_sidebar_choice_is_preserved_without_forcing_a_default_on_new_profiles() {
    let fixture = Fixture::new();
    let host = DesktopServices::open(fixture.0.clone()).unwrap();
    assert_eq!(host.preferences().unwrap().sidebar_collapsed, None);
    let path = fixture.0.join("settings/native-desktop.json");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, br#"{"sidebar_expanded":false}"#).unwrap();
    assert_eq!(host.preferences().unwrap().sidebar_collapsed, Some(true));
    fs::write(
        &path,
        br#"{"sidebar_expanded":false,"sidebar_collapsed":null}"#,
    )
    .unwrap();
    let preferences = host.preferences().unwrap();
    assert_eq!(preferences.sidebar_collapsed, None);
    host.save_preferences(&preferences).unwrap();
    assert_eq!(host.preferences().unwrap().sidebar_collapsed, None);
    let saved = fs::read_to_string(path).unwrap();
    assert!(!saved.contains("sidebar_expanded"));
}

#[test]
fn titlebar_notifications_and_language_preferences_survive_reopening() {
    let f = Fixture::new();
    let root = f.0.join("config");
    let service = DesktopServices::open(root.clone()).unwrap();
    let mut prefs = service.preferences().unwrap();
    prefs.scale = 0.6;
    prefs.language_selection = Some("auto".into());
    service.save_preferences(&prefs).unwrap();
    let reopened = DesktopServices::open(root.clone()).unwrap();
    let loaded = reopened.preferences().unwrap();
    assert_eq!(loaded.scale, 0.6);
    assert_eq!(loaded.language_selection.as_deref(), Some("auto"));
    assert_eq!(loaded.language, preferences::system_language());
    let mut notices = notifications::Store::default();
    notices.reconcile("launcher", Some("1.0.0"), false);
    notices.save(&root).unwrap();
    let mut loaded = notifications::Store::read(&root).unwrap();
    assert!(loaded.items[0].unread);
    loaded.mark_read();
    loaded.save(&root).unwrap();
    assert!(!notifications::Store::read(&root).unwrap().items[0].unread);
    loaded.items.clear();
    loaded.save(&root).unwrap();
    assert!(
        notifications::Store::read(&root)
            .unwrap()
            .reconcile("launcher", Some("1.0.0"), false)
            .is_none()
    );
    assert!(!root.join("notifications.json").exists());
    assert!(peligames_core::paths::layout::join(&root, "notifications.json").is_file());
}
