use super::*;
use crate::navigation::Route;
use gpui::{Focusable, Modifiers, TestAppContext, VisualTestContext, px, size};
use std::{path::PathBuf, sync::Mutex};

/// The source of every other interface test: no store answers.
pub(crate) struct Offline;
impl Source for Offline {
    fn search(&self, _: &str) -> Result<Vec<GameSuggestion>, String> {
        Err("network".into())
    }
    fn cover(&self, _: &GameSuggestion, _: &DraftArtwork) -> Option<String> {
        None
    }
}

/// Two games for every name but `zzz` (none) and `many`, with the cover of the second one missing.
#[derive(Default)]
struct Store {
    searches: Mutex<Vec<String>>,
}
impl Source for Store {
    fn search(&self, typed: &str) -> Result<Vec<GameSuggestion>, String> {
        self.searches.lock().unwrap().push(typed.into());
        if typed == "zzz" || typed.contains("Leftover") {
            return Ok(vec![]);
        }
        let game = |title: &str, cover: Option<&str>| GameSuggestion {
            title: title.into(),
            cover: cover.map(str::to_owned),
        };
        if typed == "many" {
            return Ok((0..10).map(|n| game(&format!("Many {n}"), None)).collect());
        }
        Ok(vec![game("Example Quest", Some("cover-1")), game("Example Quest II", None)])
    }
    fn cover(&self, game: &GameSuggestion, _: &DraftArtwork) -> Option<String> {
        Some(format!("/nowhere/{}.jpg", game.cover.as_ref()?))
    }
}

/// Removed when the test ends.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("peligames-game-suggestions-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The form with the field of the name in focus.
fn form<'a>(
    root: &Folder,
    source: Arc<dyn Source>,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    cx.update(crate::widgets::input::init);
    let services = DesktopServices::open(root.0.join("config")).unwrap();
    let home = root.0.join("home");
    let (shell, cx) = cx.add_window_view(|window, cx| Shell::new(services, home, window, cx));
    cx.update(|window, _| window.activate_window());
    cx.simulate_resize(size(px(1100.), px(760.)));
    shell.update(cx, |shell, cx| {
        shell.preferences.reduce_motion = true;
        shell.game_suggestions.update(cx, |state, _| state.source = source);
        shell.route = Route::Install;
        shell.choose_installation(crate::screens::installation::Action::Add, cx);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| shell.read(cx).game_name.focus_handle(cx).focus(window));
    (shell, cx)
}

fn type_name(name: &str, cx: &mut VisualTestContext) {
    cx.simulate_input(name);
    cx.executor().advance_clock(PAUSE);
    cx.run_until_parked();
}

fn name(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> String {
    shell.read_with(cx, |shell, cx| shell.game_name.read(cx).content.to_string())
}

#[gpui::test]
fn a_click_brings_the_whole_name_and_the_cover(cx: &mut TestAppContext) {
    let (root, store) = (Folder::new("click"), Arc::new(Store::default()));
    let (shell, cx) = form(&root, store.clone(), cx);
    cx.simulate_input("ex");
    cx.simulate_input("ample");
    assert!(cx.debug_bounds("game-suggestions").is_none(), "waits for the pause");
    type_name(" q", cx);
    assert_eq!(*store.searches.lock().unwrap(), ["example q"], "one search for all the letters");

    let field = cx.debug_bounds("installation-name-field").unwrap();
    let list = cx.debug_bounds("game-suggestions").unwrap();
    assert!(list.top() >= field.bottom() && list.size.width == field.size.width);
    let first = cx.debug_bounds("game-suggestion-0").unwrap();
    cx.simulate_click(first.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(name(&shell, cx), "Example Quest");
    assert!(cx.debug_bounds("game-suggestions").is_none());
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.installation_artwork.cover.as_deref(), Some("/nowhere/cover-1.jpg"));
        assert!(shell.installation_artwork.draft.is_some());
    });
    cx.executor().advance_clock(PAUSE * 3);
    cx.run_until_parked();
    assert_eq!(store.searches.lock().unwrap().len(), 1, "the chosen name is not searched");
}

#[gpui::test]
fn the_keyboard_chooses_and_leaves(cx: &mut TestAppContext) {
    let root = Folder::new("keyboard");
    let (shell, cx) = form(&root, Arc::new(Store::default()), cx);
    type_name("example", cx);
    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("game-suggestions").is_none());
    assert_eq!(name(&shell, cx), "example");
    shell.read_with(cx, |shell, _| assert!(shell.route == Route::Install));
    type_name(" q", cx);
    cx.simulate_keystrokes("down enter");
    cx.run_until_parked();
    assert_eq!(name(&shell, cx), "Example Quest II");
}

#[gpui::test]
fn the_typed_name_can_always_be_used(cx: &mut TestAppContext) {
    let root = Folder::new("typed");
    let (shell, cx) = form(&root, Arc::new(Store::default()), cx);
    type_name("zzz", cx);
    assert!(cx.debug_bounds("game-suggestion-0").is_none());
    let keep = cx.debug_bounds("game-suggestion-keep").unwrap();
    cx.simulate_click(keep.center(), Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("game-suggestions").is_none());
    assert_eq!(name(&shell, cx), "zzz");
}

#[gpui::test]
fn without_internet_the_list_tells_it_and_clearing_closes_it(cx: &mut TestAppContext) {
    let root = Folder::new("offline");
    let (shell, cx) = form(&root, Arc::new(Offline), cx);
    type_name("example", cx);
    shell.read_with(cx, |shell, cx| {
        assert!(matches!(shell.game_suggestions.read(cx).found, Found::Failed));
    });
    assert!(cx.debug_bounds("game-suggestions").is_some());
    shell.update(cx, |shell, cx| shell.clear_installation_draft(cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("game-suggestions").is_none());
    shell.read_with(cx, |shell, cx| assert!(shell.game_suggestions.read(cx).draft.is_none()));
}

#[gpui::test]
fn only_five_are_seen_and_the_keyboard_scrolls_to_the_others(cx: &mut TestAppContext) {
    let root = Folder::new("many");
    let (shell, cx) = form(&root, Arc::new(Store::default()), cx);
    type_name("many", cx);
    let games = cx.debug_bounds("game-suggestions-games").unwrap();
    let last = cx.debug_bounds("game-suggestion-4").unwrap();
    assert!((f32::from(last.bottom()) - f32::from(games.bottom())).abs() <= 1.);
    assert!(cx.debug_bounds("game-suggestions-scroll").is_some());
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    let tenth = cx.debug_bounds("game-suggestion-9").unwrap();
    assert!(tenth.bottom() <= games.bottom() + px(1.) && tenth.top() > games.top());
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(name(&shell, cx), "Many 9");
}

fn choose_executable(path: &std::path::Path, shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, "MZ").unwrap();
    let path = path.to_string_lossy().into_owned();
    shell.update(cx, |shell, cx| {
        shell.game_path.update(cx, |input, cx| input.set_content(path, cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
fn another_executable_suggests_the_games_again(cx: &mut TestAppContext) {
    let (root, store) = (Folder::new("executable"), Arc::new(Store::default()));
    let (shell, cx) = form(&root, store.clone(), cx);
    let searches = || store.searches.lock().unwrap().clone();
    choose_executable(&root.0.join("First Game/bin/a.exe"), &shell, cx);
    assert_eq!(name(&shell, cx), "First Game");
    assert_eq!(searches(), ["First Game"]);
    let first = cx.debug_bounds("game-suggestion-0").unwrap();
    cx.simulate_click(first.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(name(&shell, cx), "Example Quest");

    // Of the same game: the chosen name stays, and the list offers the others again.
    choose_executable(&root.0.join("First Game/bin/b.exe"), &shell, cx);
    assert_eq!(name(&shell, cx), "Example Quest");
    assert!(cx.debug_bounds("game-suggestions").is_some());

    choose_executable(&root.0.join("Second Game/c.exe"), &shell, cx);
    assert_eq!(name(&shell, cx), "Second Game");
    assert_eq!(searches(), ["First Game", "First Game", "Second Game"]);
}

#[gpui::test]
fn a_name_with_leftovers_still_suggests_games(cx: &mut TestAppContext) {
    let (root, store) = (Folder::new("leftovers"), Arc::new(Store::default()));
    let (shell, cx) = form(&root, store.clone(), cx);
    choose_executable(&root.0.join("Example Quest Leftover Words/a.exe"), &shell, cx);
    assert_eq!(name(&shell, cx), "Example Quest Leftover Words");
    assert_eq!(store.searches.lock().unwrap().last().unwrap(), "Example Quest");
    assert!(cx.debug_bounds("game-suggestion-0").is_some());

    // Closed without a choice, a click in the name brings them back.
    shell.update(cx, |shell, cx| shell.game_suggestions.update(cx, |state, cx| state.close(cx)));
    cx.run_until_parked();
    assert!(cx.debug_bounds("game-suggestions").is_none());
    let field = cx.debug_bounds("installation-name-field").unwrap();
    cx.simulate_click(field.center(), Modifiers::default());
    cx.run_until_parked();
    let first = cx.debug_bounds("game-suggestion-0").unwrap();
    cx.simulate_click(first.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(name(&shell, cx), "Example Quest");
}

#[gpui::test]
fn another_executable_keeps_a_typed_name(cx: &mut TestAppContext) {
    let (root, store) = (Folder::new("kept"), Arc::new(Store::default()));
    let (shell, cx) = form(&root, store.clone(), cx);
    type_name("zzz", cx);
    choose_executable(&root.0.join("First Game/a.exe"), &shell, cx);
    assert_eq!(name(&shell, cx), "zzz");
    assert_eq!(*store.searches.lock().unwrap(), ["zzz", "First Game"]);
    assert!(cx.debug_bounds("game-suggestion-0").is_some());
    choose_executable(&root.0.join("zzz/a.exe"), &shell, cx);
    assert!(cx.debug_bounds("game-suggestions").is_none(), "nothing found, nothing in the way");
}
