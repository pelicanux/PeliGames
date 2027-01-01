//! The letters of the mode over the fields of a screen of the window.
use super::*;
use crate::screens::appimage::tests::click;
use peligames_desktop::gamepad::Button::{East, North, South};

const LETTERS: &str = "full-screen-letters";
const FIELD: &str = "opts-launch-input-bar";

/// The options of a game, with the pointer over its launch options.
fn options<'a>(name: &str, cx: &'a mut TestAppContext) -> Mode<'a> {
    // The keys that erase belong to the fields.
    cx.update(crate::widgets::input::init);
    let mut mode = Mode::open(name, games(8, 0), cx);
    mode.connect(&["Pad"]);
    mode.press("right enter");
    mode.settle();
    mode.press("down enter");
    mode.settle();
    click(mode.cx, "details-home-Options");
    mode.settle();
    mode.connect(&["Pad"]);
    mode.point_at(FIELD);
    mode
}

fn written(mode: &mut Mode) -> String {
    mode.shell.read_with(mode.cx, |shell, cx| {
        let field = shell.details_runtime.settings.launch_options_input.as_ref().unwrap();
        field.read(cx).content.to_string()
    })
}

#[gpui::test]
fn the_controller_writes_in_a_field_of_the_details(cx: &mut TestAppContext) {
    let mut mode = options("full-screen-page-field", cx);
    assert!(!mode.shows(LETTERS));
    mode.tap(South);
    assert!(mode.shows(LETTERS) && mode.shows("full-screen-page-text"));
    assert_eq!(mode.focused(), "full-screen-letter-g");
    mode.tap(South);
    click(mode.cx, "full-screen-letter-case");
    click(mode.cx, "full-screen-letter-a");
    click(mode.cx, "full-screen-letter-signs");
    click(mode.cx, "full-screen-letter-=");
    click(mode.cx, "full-screen-letter-1");
    click(mode.cx, "full-screen-letter-space");
    click(mode.cx, "full-screen-letter-%");
    assert_eq!(written(&mut mode), "gA=1 %");
    mode.tap(North);
    assert_eq!(written(&mut mode), "gA=1 ");
    click(mode.cx, "full-screen-letter-signs");
    assert!(mode.shows("full-screen-letter-q"), "the same key comes back to the letters");

    mode.tap(East);
    assert!(!mode.shows(LETTERS) && mode.visiting(), "back only closes the letters");
    assert_eq!(written(&mut mode), "gA=1 ");
    mode.tap(South);
    assert!(mode.shows(LETTERS), "the same field opens them again");
    click(mode.cx, "full-screen-letter-done");
    assert!(!mode.shows(LETTERS) && mode.visiting());
    assert_eq!(written(&mut mode), "gA=1 ", "ending writes nothing");
}

#[gpui::test]
fn another_keyboard_writes_in_the_page_without_the_letters(cx: &mut TestAppContext) {
    let mut mode = options("full-screen-page-keyboard", cx);
    mode.tap(South);
    assert!(mode.shows(LETTERS));
    mode.cx.simulate_input("x");
    mode.wait(100);
    assert!(!mode.shows(LETTERS));
    assert_eq!(written(&mut mode), "x");

    mode.change(|shell, _| shell.preferences.full_screen.letters = false);
    mode.point_at(FIELD);
    mode.tap(South);
    assert!(!mode.shows(LETTERS), "the person chose another keyboard");
}

#[gpui::test]
fn the_letters_leave_with_the_page_and_the_search_keeps_its_own(cx: &mut TestAppContext) {
    let mut mode = options("full-screen-page-leave", cx);
    mode.tap(South);
    click(mode.cx, "full-screen-letter-a");
    click(mode.cx, "full-screen-return");
    mode.settle();
    assert!(!mode.visiting() && !mode.shows(LETTERS));
    assert_eq!(mode.query(), "");
}
