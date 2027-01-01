//! The opening of the mode. What it looks like is for who looks at it.
use super::*;
use crate::screens::{appimage::tests::click, full_screen::Event};
use peligames_desktop::{
    full_screen::OpeningChoice,
    gamepad::{Button, Direction, Signal},
    opening::Opening,
};
use std::{cell::Cell, rc::Rc};

const OPENING: &str = "full-screen-opening";

impl Mode<'_> {
    /// Asks for one, as the button that shows it again does.
    fn show(&mut self, opening: Opening) {
        self.change(|shell, cx| {
            shell.preferences.full_screen.opening = OpeningChoice::One(opening);
            shell.show_opening(cx);
        });
        assert!(self.shows(OPENING), "{opening:?}");
    }

    fn wait_and_draw(&mut self, milliseconds: u64) {
        self.wait(milliseconds);
        self.change(|_, _| {});
    }
}

#[gpui::test]
fn it_comes_once_before_the_games_and_ends_by_itself(cx: &mut TestAppContext) {
    let mut mode = Mode::window("full-screen-opening", games(8, 0), cx);
    mode.change(|shell, cx| shell.full_screen.update(cx, |screen, _| screen.openings.due = true));
    mode.press("f11");
    assert!(mode.active() && mode.shows(OPENING));
    // The key that came here is still down, and repeats.
    mode.cx.simulate_keystrokes("f11");
    assert!(mode.active() && mode.shows(OPENING));
    mode.wait_and_draw(700);
    mode.wait_and_draw(Opening::Cartridge.length().as_millis() as u64 - 1_000);
    assert!(mode.shows(OPENING));
    mode.wait_and_draw(1_100);
    assert!(!mode.shows(OPENING) && mode.active());
    mode.press("f11");
    mode.wait(1_000);
    mode.press("f11");
    assert!(mode.active() && !mode.shows(OPENING), "only the first time");
}

#[gpui::test]
fn whatever_is_pressed_ends_it_and_does_nothing_else(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-opening-skip", games(8, 0), cx);
    mode.connect(&["Pad"]);
    let place = mode.focused();
    let ended = Rc::new(Cell::new(0));
    let count = ended.clone();
    let screen = mode.shell.read_with(mode.cx, |shell, _| shell.full_screen.clone());
    mode.cx.update(|_, cx| {
        cx.subscribe(&screen, move |_, event, _| match event {
            Event::OpeningEnded => count.set(count.get() + 1),
            Event::Launch(..) | Event::Favorite(_) | Event::Sound(_) => panic!("it did more"),
            _ => {}
        })
        .detach();
    });
    for (index, opening) in Opening::ALL.into_iter().cycle().take(8).enumerate() {
        mode.show(opening);
        mode.wait_and_draw(600);
        mode.wait_and_draw(opening.length().as_millis() as u64 * index as u64 / 12);
        match index {
            0 => mode.press("enter"),
            1 => mode.press("z"),
            2 => mode.press("escape"),
            3 => mode.tap(Button::South),
            4 => mode.signal(Signal::Other),
            5 => mode.aim(Direction::Right),
            6 => mode.press("f11"),
            _ => click(mode.cx, OPENING),
        }
        assert!(!mode.shows(OPENING) && mode.active(), "{index}");
        assert_eq!(mode.focused(), place, "{index}");
        assert_eq!(ended.get(), index + 1);
    }
}

#[gpui::test]
fn it_is_chosen_in_the_options_heard_or_not_and_seen_again(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-opening-options", games(8, 0), cx);
    let saved = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, _| shell.services.preferences().unwrap().full_screen)
    };
    mode.press("escape");
    click(mode.cx, "full-screen-openings");
    assert!(mode.shows("full-screen-side-opening") && !mode.shows("full-screen-options"));
    click(mode.cx, "full-screen-opening-flight");
    click(mode.cx, "full-screen-opening-sound");
    assert_eq!(saved(&mut mode).opening, OpeningChoice::One(Opening::Flight));
    assert!(!saved(&mut mode).opening_sound);
    click(mode.cx, "full-screen-opening-see");
    assert!(mode.shows(OPENING));
    mode.press("enter");
    assert!(!mode.shows(OPENING) && mode.shows("full-screen-side-opening"), "back to the choice");

    click(mode.cx, "full-screen-opening-nothing");
    assert!(!mode.shows("full-screen-opening-see"), "there is nothing to see");
    mode.change(|shell, cx| shell.full_screen.update(cx, |screen, _| screen.openings.due = true));
    mode.press("escape f11");
    mode.wait(1_000);
    mode.press("f11");
    assert!(mode.active() && !mode.shows(OPENING));
}
