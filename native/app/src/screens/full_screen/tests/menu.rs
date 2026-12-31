//! The menu from the left: the destinations of the sidebar, by click and by key.
use super::*;
use crate::screens::{appimage::tests::click, full_screen::game};
use gpui::Modifiers;
use peligames_desktop::dock::{App, Entry, Group};
use std::sync::{Arc, atomic::AtomicBool};

const MENU: &str = "full-screen-menu";
const BRAND: &str = "full-screen-brand";
const SHORTCUTS: &str = "full-screen-menu-shortcuts";
const EXIT: &str = "full-screen-exit";
const QUIT: &str = "full-screen-quit";
const LIBRARY: &str = "full-screen-menu-Library";

/// What each press of `key` puts in focus, until the edge.
fn walk(mode: &mut Mode, key: &str) -> Vec<String> {
    let mut seen = vec![mode.focused()];
    loop {
        mode.press(key);
        let focused = mode.focused();
        if seen.last() == Some(&focused) {
            return seen;
        }
        seen.push(focused);
    }
}

fn ids(apps: impl IntoIterator<Item = App>) -> Vec<String> {
    apps.into_iter().map(|app| format!("full-screen-menu-{app:?}")).collect()
}

#[gpui::test]
fn the_name_and_the_key_open_and_close_the_menu(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-menu", games(8, 0), cx);
    mode.press("right right");
    let before = mode.focused();
    mode.press("f10");
    assert!(mode.shows(MENU));
    assert_eq!(mode.focused(), SHORTCUTS);
    assert_ring_around(&mut mode, SHORTCUTS);
    mode.press("f10");
    assert!(!mode.shows(MENU));

    click(mode.cx, BRAND);
    assert!(mode.shows(MENU));
    mode.press("escape");
    assert!(!mode.shows(MENU) && !mode.shows("full-screen-options"));
    assert_eq!(mode.focused(), before, "the focus is back where it was");

    click(mode.cx, BRAND);
    click(mode.cx, BRAND);
    assert!(!mode.shows(MENU), "the name also closes it");
    click(mode.cx, BRAND);
    let side = mode.cx.debug_bounds(MENU).unwrap();
    let outside = gpui::point(side.right() + px(200.), side.center().y);
    mode.cx.simulate_click(outside, Modifiers::default());
    mode.cx.run_until_parked();
    assert!(!mode.shows(MENU), "so does what is outside it");
    assert!(!mode.shows("full-screen-card"), "and nothing under it is pressed");
}

#[gpui::test]
fn the_destinations_are_the_ones_of_the_sidebar_in_its_order(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-menu-order", games(8, 0), cx);
    let entries = mode.shell.read_with(mode.cx, |shell, _| shell.dock_entries());
    let pinned = entries.into_iter().filter_map(|entry| match entry {
        Entry::App(app) => Some(app),
        _ => None,
    });
    let mut expected = vec![SHORTCUTS.to_owned()];
    expected.extend(ids(pinned));
    // The window has it in the library; here it comes first in its group.
    let social = "full-screen-menu-Social".to_owned();
    let discord = expected.iter().position(|id| id.ends_with("Discord")).unwrap();
    expected.insert(discord, social.clone());
    expected.extend([EXIT, QUIT].map(str::to_owned));
    mode.press("f10");
    assert_eq!(walk(&mut mode, "down"), expected);

    let custom = vec![Entry::App(App::Settings), Entry::Group(Group::Play), Entry::App(App::Hub)];
    mode.press("escape");
    mode.change(|shell, _| shell.preferences.dock.entries = custom);
    let shown = mode.shell.read_with(mode.cx, |shell, _| shell.dock_entries());
    mode.press("f10");
    if shown.len() == 3 {
        let expected = [vec![SHORTCUTS.to_owned()], ids([App::Settings, App::Hub]), vec![social, EXIT.to_owned(), QUIT.to_owned()]].concat();
        assert_eq!(walk(&mut mode, "down"), expected, "a sidebar the person arranged");
    }
}

#[gpui::test]
fn the_shortcuts_hold_what_the_sidebar_leaves_out(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-menu-shortcuts", games(8, 0), cx);
    let unpinned = mode.shell.read_with(mode.cx, |shell, _| shell.dock_unpinned());
    assert!(!unpinned.is_empty());
    mode.press("f10 enter");
    assert!(!mode.shows(EXIT) && !mode.shows(QUIT), "the ways out are in the menu, one step back");
    assert_eq!(walk(&mut mode, "down"), ids(unpinned));
    mode.press("escape");
    assert_eq!(mode.focused(), SHORTCUTS, "back in the menu");
    mode.press("escape");
    assert!(!mode.shows(MENU));
}

#[gpui::test]
fn the_library_is_the_mode_itself(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-menu-library", games(8, 0), cx);
    mode.press("enter");
    assert_eq!(mode.focused(), game::PLAY);
    mode.press("f10 down");
    assert_eq!(mode.focused(), LIBRARY);
    mode.press("enter");
    assert!(mode.shows("full-screen-library") && !mode.shows(MENU) && !mode.visiting());
}

/// Every destination fits or is brought into view, also in the smallest window.
#[gpui::test]
fn the_focus_of_the_menu_is_always_in_view(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-menu-view", games(8, 0), cx);
    let every = App::ALL.map(Entry::App).to_vec();
    mode.change(|shell, _| shell.preferences.dock.entries = every);
    for (width, height) in [(1280., 800.), (960., 640.), (1920., 1080.)] {
        mode.cx.simulate_resize(size(px(width), px(height)));
        mode.press("f10");
        let panel = mode.cx.debug_bounds(MENU).unwrap();
        for id in walk(&mut mode, "down") {
            mode.press("up down");
            let selector: &'static str = Box::leak(id.into_boxed_str());
            let area = mode.cx.debug_bounds(selector).expect("a destination is drawn");
            assert!(area.right() <= panel.right() && area.bottom() <= px(height), "{selector}");
        }
        let last = mode.focused();
        let selector: &'static str = Box::leak(last.into_boxed_str());
        let area = mode.cx.debug_bounds(selector).unwrap();
        assert!(area.top() >= panel.top() && area.bottom() <= panel.bottom(), "{selector}");
        mode.press("escape");
    }
}

#[gpui::test]
fn the_way_out_is_always_in_view_and_leaves_also_from_a_visit(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-menu-exit", games(8, 0), cx);
    let every = App::ALL.map(Entry::App).to_vec();
    mode.change(|shell, _| shell.preferences.dock.entries = every);
    for (width, height) in [(960., 640.), (1280., 800.)] {
        mode.cx.simulate_resize(size(px(width), px(height)));
        mode.press("f10");
        let hints = mode.cx.debug_bounds("full-screen-hints").unwrap();
        let [exit, quit] = [EXIT, QUIT].map(|id| mode.cx.debug_bounds(id).unwrap());
        assert!(exit.bottom() <= quit.top() && quit.bottom() <= hints.top());
        mode.press("escape");
    }
    mode.press("f10");
    walk(&mut mode, "down");
    mode.press("up");
    assert_eq!(mode.focused(), EXIT);
    assert_ring_around(&mut mode, EXIT);
    mode.press("enter");
    assert!(!mode.active());

    mode.wait(1_000);
    mode.press("f11 enter down enter");
    assert!(mode.visiting());
    mode.press("f10");
    click(mode.cx, EXIT);
    assert!(!mode.active() && matches!(mode.route(), Route::Game(_)), "the page stays open");
}

#[gpui::test]
fn the_launcher_closes_from_the_menu_but_not_in_the_middle_of_an_installation(
    cx: &mut TestAppContext,
) {
    let mut mode = Mode::open("full-screen-menu-quit", games(3, 0), cx);
    let installing = Arc::new(AtomicBool::new(false));
    mode.change(|shell, _| shell.installation_cancel = Some(installing.clone()));
    mode.press("f10");
    walk(&mut mode, "down");
    assert_eq!(mode.focused(), QUIT);
    mode.press("enter");
    assert_eq!(mode.cx.windows().len(), 1, "an installation is running");
    assert!(mode.active() && mode.shows("full-screen-notice"), "and the person is told why");

    mode.change(|shell, _| shell.installation_cancel = None);
    click(mode.cx, QUIT);
    assert!(mode.cx.windows().is_empty());
}

#[gpui::test]
fn the_directions_also_reach_the_name_that_opens_the_menu(cx: &mut TestAppContext) {
    for (name, played) in [("full-screen-menu-up", 3), ("full-screen-menu-up-covers", 0)] {
        let mut mode = Mode::open(name, games(8, played), cx);
        assert_ne!(mode.focused(), BRAND, "the focus starts in the games");
        mode.press("right");
        let game = mode.focused();
        mode.press("up");
        assert_eq!(mode.focused(), "full-screen-search");
        mode.press("up left");
        assert_eq!(mode.focused(), BRAND);
        assert_ring_around(&mut mode, BRAND);
        mode.press("down down");
        assert_eq!(mode.focused(), game);
        mode.press("up up left enter");
        assert!(mode.shows(MENU));
        mode.press("escape");
        assert_eq!(mode.focused(), BRAND);
    }
}

#[gpui::test]
fn the_community_is_a_title_of_the_mode(cx: &mut TestAppContext) {
    use peligames_desktop::full_screen::Title;
    let mut mode = Mode::open("full-screen-menu-community", games(8, 0), cx);
    mode.change(|shell, _| shell.preferences.full_screen.remove(&Title::Community));
    mode.press("f10");
    click(mode.cx, "full-screen-menu-Social");
    assert!(!mode.shows(MENU) && !mode.visiting());
    let title = mode.shell.read_with(mode.cx, |shell, cx| {
        assert!(shell.preferences.full_screen.titles().contains(&Title::Community));
        assert!(!shell.social.read(cx).is_open(), "the panel is of the window");
        shell.full_screen.read(cx).in_community()
    });
    assert!(title);
}
