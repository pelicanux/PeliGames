//! Drives the mode with the keyboard over a private profile.
use crate::{
    navigation::Route,
    screens::appimage::tests::{Computer, Profile, click, launcher},
    state::Shell,
};
use gpui::{
    Bounds, Context, Entity, KeyUpEvent, Keystroke, Modifiers, Pixels, TestAppContext,
    VisualTestContext, point, px, size,
};
use peligames_desktop::{GameInfo, library::LibraryGame};
use std::time::Duration;

const OPTIONS: &str = "full-screen-options";
const RING: &str = "full-screen-ring";

pub(super) struct Mode<'a> {
    pub shell: Entity<Shell>,
    pub cx: &'a mut VisualTestContext,
    _profile: Profile,
}

/// `Game 00`, `Game 01`…; the first `played` were played, the first one last.
pub(super) fn games(count: usize, played: usize) -> Vec<LibraryGame> {
    (0..count)
        .map(|index| LibraryGame {
            minutes: 90,
            last_played: if index < played { 1_000 - index as u64 } else { 0 },
            ..LibraryGame::from_info(GameInfo {
                name: format!("Game {index:02}"),
                path: format!("/fixture/{index}"),
                app_id: None,
                cover_url: None,
                launcher: "PeliGames".into(),
            })
        })
        .collect()
}

impl<'a> Mode<'a> {
    /// The window, before the mode.
    pub fn window(name: &str, games: Vec<LibraryGame>, cx: &'a mut TestAppContext) -> Self {
        let (profile, shell, _, cx) = launcher(name, Computer::default(), cx);
        let mut mode = Self {
            shell,
            cx,
            _profile: profile,
        };
        mode.cx.simulate_resize(size(px(1280.), px(800.)));
        mode.change(|shell, _| {
            shell.library_runtime.loaded = true;
            for game in &games {
                shell.services.add_library_entry(game.clone()).unwrap();
            }
            shell.games = games;
        });
        mode
    }

    pub fn open(name: &str, games: Vec<LibraryGame>, cx: &'a mut TestAppContext) -> Self {
        let mut mode = Self::window(name, games, cx);
        mode.press("f11");
        assert!(mode.active());
        mode
    }

    pub fn change<R>(&mut self, change: impl FnOnce(&mut Shell, &mut Context<Shell>) -> R) -> R {
        let result = self.shell.update(self.cx, |shell, cx| {
            cx.notify();
            change(shell, cx)
        });
        self.cx.run_until_parked();
        result
    }

    /// Presses and releases each key, as a person would.
    pub fn press(&mut self, keys: &str) {
        for key in keys.split(' ') {
            self.cx.simulate_keystrokes(key);
            let keystroke = Keystroke::parse(key).unwrap();
            self.cx.simulate_event(KeyUpEvent { keystroke });
            self.wait(100);
        }
    }

    /// Holds a key the way X11 reports it: releases followed at once by presses.
    pub fn hold(&mut self, key: &str) {
        let keystroke = Keystroke::parse(key).unwrap();
        for pause in [500, 30, 30, 30] {
            self.cx.simulate_keystrokes(key);
            self.wait(pause);
            self.cx.simulate_event(KeyUpEvent { keystroke: keystroke.clone() });
        }
        self.wait(1_000);
    }

    pub fn wait(&mut self, milliseconds: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(milliseconds));
        self.cx.run_until_parked();
    }

    pub fn active(&mut self) -> bool {
        self.shell
            .read_with(self.cx, |shell, cx| shell.full_screen.read(cx).is_active())
    }

    pub fn focused(&mut self) -> String {
        self.shell.read_with(self.cx, |shell, cx| {
            let nav = &shell.full_screen.read(cx).library.nav;
            nav.current().map_or_else(String::new, |target| target.id.to_string())
        })
    }

    pub fn route(&mut self) -> Route {
        self.shell.read_with(self.cx, |shell, _| shell.route)
    }

    pub fn shows(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }
}

fn cover(index: usize) -> String {
    format!("cover:PeliGames:/fixture/{index}")
}

fn recent(index: usize) -> String {
    format!("recent:PeliGames:/fixture/{index}")
}

fn assert_ring_around(mode: &mut Mode, target: &'static str) {
    let ring = mode.cx.debug_bounds(RING).expect("the ring is always shown");
    let target = mode.cx.debug_bounds(target).expect("the focused target is drawn");
    let near = |a: Pixels, b: Pixels| (a - b).abs() < px(1.);
    let expected: Bounds<Pixels> = target.dilate(px(6.));
    assert!(
        near(ring.left(), expected.left()) && near(ring.top(), expected.top())
            && near(ring.right(), expected.right()) && near(ring.bottom(), expected.bottom()),
        "{ring:?} around {target:?}"
    );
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
    mode.press("escape enter");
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
fn the_mouse_moves_the_focus_and_a_click_opens_the_game(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-mouse", games(6, 0), cx);
    let center = mode.cx.debug_bounds("cover:PeliGames:/fixture/3").unwrap().center();
    mode.cx.simulate_mouse_move(center, None, Modifiers::default());
    mode.cx.run_until_parked();
    assert_eq!(mode.focused(), cover(3));
    mode.cx.simulate_mouse_move(point(px(4.), px(300.)), None, Modifiers::default());
    assert_eq!(mode.focused(), cover(3), "nothing else is under the mouse");
    click(mode.cx, "cover:PeliGames:/fixture/5");
    assert!(matches!(mode.route(), Route::Game(_)));
}

#[gpui::test]
fn enter_opens_the_game_once_and_a_new_scan_keeps_the_focus(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-open", games(8, 0), cx);
    mode.press("right right");
    mode.change(|shell, _| shell.games.reverse());
    assert_eq!(mode.focused(), cover(2), "the focus belongs to the game, not to its place");
    mode.change(|shell, _| shell.games.retain(|game| game.id() != "/fixture/2"));
    assert_eq!(mode.focused(), cover(3), "a game that left gives its place to a neighbour");
    mode.press("enter");
    let opened = mode.shell.read_with(mode.cx, |shell, _| match shell.route {
        Route::Game(index) => shell.games[index].info.name.clone(),
        _ => String::new(),
    });
    assert_eq!(opened, "Game 03");
}

#[gpui::test]
fn an_empty_library_says_so_and_leads_to_the_window(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-empty", vec![], cx);
    assert!(mode.shows("full-screen-empty"));
    assert_ring_around(&mut mode, "full-screen-add-games");
    mode.change(|shell, _| shell.library_scanning = true);
    assert!(mode.shows("full-screen-searching"), "a scan is not an empty library");
    mode.press("enter");
    assert!(mode.active(), "there is nothing to choose while it looks for games");
    mode.change(|shell, _| shell.library_scanning = false);
    mode.press("enter");
    assert!(!mode.active());
    assert!(mode.shell.read_with(mode.cx, |shell, _| shell.game_entry_open));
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
