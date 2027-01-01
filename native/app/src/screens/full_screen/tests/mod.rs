//! Drives the mode with the keyboard over a private profile.
mod appearance;
mod carousel;
mod community;
mod flip;
mod game;
mod library;
mod lift;
mod menu;
mod opening;
mod pad;
mod page_field;
mod sound;
mod titles;
mod visit;
use super::metrics::Metrics;
use crate::{
    navigation::Route,
    screens::appimage::tests::{Computer, Profile, launcher},
    state::Shell,
};
use gpui::{
    Bounds, Context, Entity, KeyUpEvent, Keystroke, Pixels, TestAppContext, VisualTestContext, px,
    size,
};
use peligames_desktop::{GameInfo, library::LibraryGame};
use std::time::Duration;

const RING: &str = "full-screen-ring";

pub(crate) struct Mode<'a> {
    pub shell: Entity<Shell>,
    pub cx: &'a mut VisualTestContext,
    _profile: Profile,
}

/// `Game 00`, `Game 01`…; the first `played` were played, the first one last.
pub(crate) fn games(count: usize, played: usize) -> Vec<LibraryGame> {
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
            // The covers are lifted by the graphics card, which a test does not have.
            shell.preferences.cover_tilt = false;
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

    /// Draws the frames until nothing moves: no display asks for them here.
    pub fn settle(&mut self) {
        for _ in 0..4 {
            self.wait(100);
            self.change(|_, _| {});
        }
    }

    pub fn active(&mut self) -> bool {
        self.shell
            .read_with(self.cx, |shell, cx| shell.full_screen.read(cx).is_active())
    }

    /// Whether a screen of the window is open inside the mode.
    pub fn visiting(&mut self) -> bool {
        self.shell.read_with(self.cx, |shell, cx| shell.visiting(cx))
    }

    /// The id of what is in focus on the open screen.
    pub fn focused(&mut self) -> String {
        self.shell.update(self.cx, |shell, cx| {
            shell.full_screen.update(cx, |screen, _| {
                let target = screen.nav().current();
                target.map_or_else(String::new, |target| target.id.to_string())
            })
        })
    }

    pub fn route(&mut self) -> Route {
        self.shell.read_with(self.cx, |shell, _| shell.route)
    }

    pub fn shows(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }
}

pub(super) fn assert_ring_around(mode: &mut Mode, target: &'static str) {
    let ring = mode.cx.debug_bounds(RING).expect("the ring is always shown");
    let target = mode.cx.debug_bounds(target).expect("the focused target is drawn");
    let near = |a: Pixels, b: Pixels| (a - b).abs() < px(1.);
    let screen = mode.cx.update(|window, _| window.viewport_size());
    let expected: Bounds<Pixels> = target.dilate(px(6. * Metrics::new(screen).scale));
    assert!(
        near(ring.left(), expected.left()) && near(ring.top(), expected.top())
            && near(ring.right(), expected.right()) && near(ring.bottom(), expected.bottom()),
        "{ring:?} around {target:?}"
    );
}
