use super::*;
use crate::screens::appimage::tests::click;
use gpui::{Modifiers, point};

const OPTIONS: &str = "full-screen-options";

fn cover(index: usize) -> String {
    format!("cover:PeliGames:/fixture/{index}")
}

fn recent(index: usize) -> String {
    format!("recent:PeliGames:/fixture/{index}")
}

#[gpui::test]
fn the_button_and_f11_enter_and_leave_without_changing_the_window(cx: &mut TestAppContext) {
    let mut mode = Mode::window("full-screen-toggle", games(3, 0), cx);
    mode.change(|shell, cx| shell.navigate(Route::Settings, cx));
    click(mode.cx, "enter-full-screen");
    assert!(mode.active() && mode.shows("full-screen-library"));
    assert!(!mode.shows("window-titlebar"), "the window is not drawn behind the mode");
    assert!(mode.cx.update(|window, _| window.is_fullscreen()));

    mode.press("f11");
    assert!(!mode.active() && mode.shows("window-titlebar"));
    assert!(!mode.cx.update(|window, _| window.is_fullscreen()));
    assert_eq!(mode.route(), Route::Settings);

    mode.wait(1_000);
    mode.press("f11 escape");
    assert!(mode.shows(OPTIONS), "back in the library opens the options");
    mode.press("escape");
    assert!(!mode.shows(OPTIONS) && mode.active());
    mode.press("f10");
    click(mode.cx, "full-screen-exit");
    assert!(!mode.active());
    assert_eq!(mode.route(), Route::Settings);
}

#[gpui::test]
fn holding_f11_or_enter_acts_once(cx: &mut TestAppContext) {
    let mut mode = Mode::window("full-screen-hold", games(3, 0), cx);
    mode.hold("f11");
    assert!(mode.active(), "holding it to enter does not leave");
    mode.press("f11");
    assert!(!mode.active());
    mode.wait(1_000);
    mode.press("f11");
    assert!(mode.active());
    mode.hold("f11");
    assert!(!mode.active(), "holding it to leave does not enter again");
}

#[gpui::test]
fn the_focus_starts_at_the_last_game_and_moves_in_four_directions(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-focus", games(20, 3), cx);
    assert_eq!(mode.focused(), recent(0));
    assert_ring_around(&mut mode, "recent:PeliGames:/fixture/0");
    mode.press("right");
    assert_eq!(mode.focused(), recent(1));
    mode.press("down down");
    let below = mode.focused();
    assert!(below.starts_with("cover:"), "{below}");
    mode.press("left left left left left left");
    assert_eq!(mode.focused(), cover(6), "the start of the row holds the focus");
    mode.press("up up");
    assert_eq!(mode.focused(), recent(1), "each section remembers its last game");
    mode.press("tab");
    assert_eq!(mode.focused(), recent(2));
    mode.press("shift-tab");
    assert_eq!(mode.focused(), recent(1));
}

#[gpui::test]
fn without_history_the_focus_starts_at_the_first_cover(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-no-history", games(8, 0), cx);
    assert_eq!(mode.focused(), cover(0));
    mode.press("right down");
    assert_eq!(mode.focused(), cover(7));
    assert_ring_around(&mut mode, "cover:PeliGames:/fixture/7");
    mode.press("f");
    assert!(mode.shows("favorite-cover:PeliGames:/fixture/7"));
}

#[gpui::test]
fn the_scroll_follows_the_focus_and_draws_only_what_is_near(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-scroll", games(90, 4), cx);
    let view = mode.cx.debug_bounds("full-screen-library").unwrap();
    assert!(!mode.shows("cover:PeliGames:/fixture/84"));
    mode.press("down down down down down down down down down down down down down down down");
    let last = mode.focused();
    let selector: &'static str = Box::leak(last.into_boxed_str());
    let area = mode.cx.debug_bounds(selector).expect("the focused cover is drawn");
    assert!(area.top() >= view.top() && area.bottom() <= view.bottom(), "{area:?} in {view:?}");
    assert_ring_around(&mut mode, selector);
    assert!(!mode.shows("cover:PeliGames:/fixture/0"));

    mode.cx.simulate_resize(size(px(1920.), px(1080.)));
    mode.cx.run_until_parked();
    let view = mode.cx.debug_bounds("full-screen-library").unwrap();
    let area = mode.cx.debug_bounds(selector).expect("a new size keeps the focus in view");
    assert!(area.top() >= view.top() && area.bottom() <= view.bottom());
}

#[gpui::test]
fn the_mouse_moves_the_focus_and_a_click_turns_the_game(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-mouse", games(6, 0), cx);
    let center = mode.cx.debug_bounds("cover:PeliGames:/fixture/3").unwrap().center();
    mode.cx.simulate_mouse_move(center, None, Modifiers::default());
    mode.cx.run_until_parked();
    assert_eq!(mode.focused(), cover(3));
    mode.cx.simulate_mouse_move(point(px(4.), px(300.)), None, Modifiers::default());
    assert_eq!(mode.focused(), cover(3), "nothing else is under the mouse");
    click(mode.cx, "cover:PeliGames:/fixture/5");
    assert!(mode.shows("full-screen-card"));
}

#[gpui::test]
fn a_new_scan_keeps_the_focus(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-rescan", games(8, 0), cx);
    mode.press("right right");
    mode.change(|shell, _| shell.games.reverse());
    assert_eq!(mode.focused(), cover(2), "the focus belongs to the game, not to its place");
    mode.change(|shell, _| shell.games.retain(|game| game.id() != "/fixture/2"));
    assert_eq!(mode.focused(), cover(3), "a game that left gives its place to a neighbour");
}

#[gpui::test]
fn an_empty_library_says_so_and_leads_to_adding_games(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-empty", vec![], cx);
    assert!(mode.shows("full-screen-empty"));
    assert_ring_around(&mut mode, "full-screen-add-games");
    mode.change(|shell, _| shell.library_scanning = true);
    assert!(mode.shows("full-screen-searching"), "a scan is not an empty library");
    mode.press("enter");
    assert!(mode.active(), "there is nothing to choose while it looks for games");
    mode.change(|shell, _| shell.library_scanning = false);
    mode.press("enter");
    assert!(mode.active() && mode.visiting());
    assert!(mode.shell.read_with(mode.cx, |shell, _| shell.route == Route::Install));
}

#[gpui::test]
fn notices_are_shown_over_the_mode(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-notice", games(2, 0), cx);
    assert!(!mode.shows("full-screen-notice"));
    mode.change(|shell, cx| shell.push_notice("error", Some("Game 00"), "falhou".into(), None, cx));
    assert!(mode.shows("full-screen-notice"));
    mode.wait(4_000);
    assert!(!mode.shows("full-screen-notice"));
}
