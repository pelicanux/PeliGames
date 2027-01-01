//! The screens of the window opened inside the mode, and the way back.
use super::*;
use crate::{navigation::SettingsPage, screens::appimage::tests::click};

const BAR: &str = "full-screen-visit-bar";
const LIBRARY: &str = "full-screen-library";
const MOUSE_ONLY: &str = "full-screen-mouse-only";

fn go(mode: &mut Mode, app: &str) {
    mode.press("f10");
    let id = format!("full-screen-menu-{app}");
    while mode.focused() != id {
        let before = mode.focused();
        mode.press("down");
        assert_ne!(mode.focused(), before, "{app} is not in the menu");
    }
    mode.press("enter");
}

#[gpui::test]
fn a_destination_opens_without_leaving_and_escape_comes_back(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit", games(8, 0), cx);
    mode.press("right right");
    let before = mode.focused();
    for (app, route) in [
        ("Hub", Route::AddonHub),
        ("Matrix", Route::Community),
        ("Settings", Route::Settings),
    ] {
        go(&mut mode, app);
        assert!(mode.active() && mode.visiting(), "{app}");
        assert_eq!(mode.route(), route);
        assert!(mode.shows(BAR) && !mode.shows(LIBRARY));
        assert!(!mode.shows("window-titlebar") && !mode.shows("sidebar-play-group"));
        assert!(mode.cx.update(|window, _| window.is_fullscreen()));
        mode.press("escape");
        assert!(!mode.visiting() && mode.shows(LIBRARY), "{app}");
        assert!(mode.cx.update(|window, _| window.is_fullscreen()));
        assert_eq!(mode.focused(), before);
        assert_eq!(mode.route(), Route::Library);
    }
}

#[gpui::test]
fn the_button_and_the_menu_also_leave_a_visit(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-button", games(8, 0), cx);
    go(&mut mode, "Settings");
    click(mode.cx, "full-screen-return");
    assert!(!mode.visiting() && mode.shows(LIBRARY));

    go(&mut mode, "Settings");
    go(&mut mode, "Hub");
    assert!(mode.visiting());
    assert_eq!(mode.route(), Route::AddonHub);
    click(mode.cx, "full-screen-brand");
    assert!(mode.shows("full-screen-menu"));
    mode.press("escape");
    assert!(mode.visiting() && !mode.shows("full-screen-menu"), "only the menu closes");
    go(&mut mode, "Library");
    assert!(!mode.visiting() && mode.shows(LIBRARY));
}

#[gpui::test]
fn what_opens_over_the_page_ends_the_visit_when_it_closes(cx: &mut TestAppContext) {
    let mut mode = Mode::window("full-screen-visit-over", games(8, 0), cx);
    mode.change(|shell, cx| shell.navigate(Route::Settings, cx));
    mode.press("f11");
    go(&mut mode, "Install");
    assert!(mode.shell.read_with(mode.cx, |shell, _| shell.route == Route::Install));
    mode.press("escape");
    assert!(!mode.visiting() && mode.shows(LIBRARY));

    go(&mut mode, "Discord");
    assert!(mode.visiting());
    mode.change(|shell, _| shell.discord_panel_open = false);
    assert!(!mode.visiting() && mode.shows(LIBRARY));
}

#[gpui::test]
fn a_link_says_that_it_was_opened(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-link", games(8, 0), cx);
    go(&mut mode, "Support");
    assert!(mode.cx.opened_url().is_some());
    assert!(mode.active() && !mode.visiting() && mode.shows("full-screen-notice"));
}

#[gpui::test]
fn the_shortcuts_open_their_page_of_the_settings(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-shortcut", games(8, 0), cx);
    mode.press("f10 enter enter");
    assert!(mode.visiting());
    let page = mode.shell.read_with(mode.cx, |shell, _| shell.settings_page);
    assert_eq!((mode.route(), page), (Route::Settings, SettingsPage::Interface));
}

#[gpui::test]
fn the_directions_go_through_the_controls_of_the_page(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-keys", games(8, 0), cx);
    mode.press("enter down enter down right right enter");
    assert!(mode.visiting());
    let control = |mode: &mut Mode| mode.cx.update(|window, cx| window.focused(cx));
    let page = control(&mut mode);
    mode.press("down");
    let first = control(&mut mode);
    assert_ne!(first, page, "a control took the focus");
    mode.press("down");
    let second = control(&mut mode);
    assert_ne!(second, first);
    mode.press("up");
    assert_eq!(control(&mut mode), first);
    assert!(!mode.shows(MOUSE_ONLY));

    mode.press("f10");
    mode.press("escape");
    assert_eq!(control(&mut mode), first, "the menu gives the focus back to the page");
    // The control in focus disappears; the keys must not die with it.
    let gone = mode.cx.update(|_, cx| cx.focus_handle());
    mode.cx.update(|window, _| window.focus(&gone));
    mode.press("escape");
    assert!(!mode.visiting());
}

#[gpui::test]
fn a_page_that_the_directions_do_not_reach_says_so(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-mouse", games(8, 0), cx);
    go(&mut mode, "Discord");
    assert!(!mode.shows(MOUSE_ONLY));
    mode.press("down");
    assert!(mode.shows(MOUSE_ONLY), "no key goes without an answer");
    mode.press("escape");
    go(&mut mode, "Discord");
    assert!(!mode.shows(MOUSE_ONLY));
}

#[gpui::test]
fn f11_leaves_the_mode_at_the_page_of_the_visit(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-leave", games(8, 0), cx);
    go(&mut mode, "Settings");
    mode.wait(1_000);
    mode.press("f11");
    assert!(!mode.active() && !mode.visiting() && mode.shows("window-titlebar"));
    assert_eq!(mode.route(), Route::Settings);
    assert!(!mode.cx.update(|window, _| window.is_fullscreen()));
}

#[gpui::test]
fn what_is_running_is_not_thrown_away(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-busy", games(8, 0), cx);
    go(&mut mode, "Hub");
    mode.change(|shell, _| shell.hub.navigation_blocked = true);
    mode.press("escape");
    assert!(!mode.visiting() && mode.shows(LIBRARY), "the library is never out of reach");
    assert_eq!(mode.route(), Route::AddonHub, "the page goes on behind it");
    go(&mut mode, "Settings");
    assert!(!mode.visiting() && mode.shows("full-screen-notice"), "the reason is said");
    mode.press("escape");
    go(&mut mode, "Hub");
    assert!(mode.visiting() && mode.route() == Route::AddonHub);
}

#[gpui::test]
fn the_bar_grows_with_the_screen_and_the_page_starts_below_it(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-visit-size", games(8, 0), cx);
    go(&mut mode, "Settings");
    for (width, height, bar) in [(1280., 800., 44.), (2560., 1440., 66.), (1000., 600., 44.)] {
        mode.cx.simulate_resize(size(px(width), px(height)));
        mode.settle();
        assert_eq!(mode.cx.debug_bounds(BAR).unwrap().size.height, px(bar), "{width}x{height}");
        let back = mode.cx.debug_bounds("full-screen-return").unwrap();
        assert!(back.size.height < px(bar), "{width}x{height}");
    }
    mode.cx.simulate_resize(size(px(2560.), px(1440.)));
    mode.press("escape f11");
    mode.change(|shell, cx| shell.library_open(1, cx));
    mode.settle();
    let overlay = mode.cx.debug_bounds("game-details-overlay").unwrap();
    assert!(overlay.top() < px(50.), "the window keeps its own title bar");
}
