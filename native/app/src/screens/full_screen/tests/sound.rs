//! The sounds the mode asks for. Nothing is played here.
use super::*;
use crate::screens::full_screen::Event;
use peligames_desktop::navigation_sound::Tone::{self, Back, Confirm, Move};
use std::{cell::RefCell, rc::Rc};

/// Everything asked for from now on.
fn listen(mode: &mut Mode) -> Rc<RefCell<Vec<Tone>>> {
    let heard = Rc::new(RefCell::new(vec![]));
    let sink = heard.clone();
    let screen = mode.shell.read_with(mode.cx, |shell, _| shell.full_screen.clone());
    mode.cx.update(|_, cx| {
        cx.subscribe(&screen, move |_, event, _| {
            if let Event::Sound(tone) = event {
                sink.borrow_mut().push(*tone);
            }
        })
        .detach();
    });
    heard
}

#[gpui::test]
fn each_move_confirmation_and_return_asks_for_its_sound(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-sounds", games(8, 0), cx);
    let heard = listen(&mut mode);
    let mut after = |keys: &str| {
        heard.borrow_mut().clear();
        mode.press(keys);
        heard.borrow().clone()
    };
    assert_eq!(after("right"), [Move]);
    assert_eq!(after("left left"), [Move], "the edge does not move the focus");
    assert_eq!(after("enter"), [Confirm]);
    assert_eq!(after("down"), [Move]);
    assert_eq!(after("escape"), [Back], "the card turns back");
    assert_eq!(after("f10 down escape"), [Confirm, Move, Back]);
}

#[gpui::test]
fn the_option_turns_the_sounds_off_and_on_and_is_remembered(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-sounds-option", games(8, 0), cx);
    let saved = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, _| {
            shell.services.preferences().unwrap().navigation_sounds
        })
    };
    assert!(saved(&mut mode), "they start on");
    let heard = listen(&mut mode);
    mode.press("escape");
    assert_eq!(mode.focused(), "full-screen-sounds");
    assert!(mode.shows("full-screen-switch-on"));
    heard.borrow_mut().clear();
    mode.press("enter");
    assert!(mode.shows("full-screen-switch-off") && !saved(&mut mode));
    mode.press("escape right right enter escape");
    assert!(heard.borrow().is_empty(), "{:?}", heard.borrow());

    mode.press("escape enter");
    assert!(mode.shows("full-screen-switch-on") && saved(&mut mode));
    assert_eq!(*heard.borrow(), [Confirm], "turning them on is already heard");
}

#[gpui::test]
fn a_held_key_and_the_mouse_ask_once_for_each_target(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-sounds-mouse", games(8, 0), cx);
    let heard = listen(&mut mode);
    let center = mode.cx.debug_bounds("cover:PeliGames:/fixture/3").unwrap().center();
    for _ in 0..3 {
        mode.cx.simulate_mouse_move(center, None, gpui::Modifiers::default());
    }
    mode.cx.run_until_parked();
    assert_eq!(*heard.borrow(), [Move]);
    mode.press("enter down");
    mode.hold("enter");
    assert_eq!(*heard.borrow(), [Move, Confirm, Move, Confirm]);
}
