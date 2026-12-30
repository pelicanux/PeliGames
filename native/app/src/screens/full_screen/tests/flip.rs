//! The card that turns in its place, what its back does and the cover held to play.
use super::*;
use crate::screens::{
    appimage::tests::click,
    full_screen::game::{DETAILS, FAVORITE, MORE, PLAY},
};
use gpui::{Modifiers, MouseButton};
use peligames_desktop::{
    full_screen::Title,
    gamepad::{Button, Signal},
    interface::LaunchEffect,
};

const CARD: &str = "full-screen-card";
const SHADE: &str = "full-screen-card-shade";
const COVER: &str = "cover:PeliGames:/fixture/1";
const FLIGHT: &str = "cover-launch-overlay";

fn open<'a>(name: &str, played: usize, cx: &'a mut TestAppContext) -> Mode<'a> {
    let mut mode = Mode::open(name, games(8, played), cx);
    assert!(mode.shell.read_with(mode.cx, |shell, _| shell.games[1].is_launchable()));
    mode
}

fn flying(mode: &mut Mode) -> bool {
    let flying = mode.shell.read_with(mode.cx, |shell, _| shell.launch_teleport.is_some());
    assert_eq!(flying, mode.shows(FLIGHT));
    flying
}

/// Whether the game was asked to start. The test executable cannot watch one, so it fails.
fn started(mode: &mut Mode) -> bool {
    mode.shell.read_with(mode.cx, |shell, _| {
        let execution = &shell.library_execution;
        execution.pending_path.is_some() || execution.failure("/fixture/1").is_some()
    })
}

#[gpui::test]
fn the_card_turns_where_the_cover_is_and_gives_it_back(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-card", 0, cx);
    mode.press("right");
    let cover = mode.cx.debug_bounds(COVER).unwrap();
    mode.press("enter");
    mode.settle();
    let card = mode.cx.debug_bounds(CARD).unwrap();
    assert!((card.center() - cover.center()).magnitude() < 1., "{card:?} over {cover:?}");
    assert!(!mode.shows(COVER), "there is one picture of the game");
    assert_ring_around(&mut mode, PLAY);
    for id in [DETAILS, FAVORITE] {
        mode.press("down");
        assert_eq!(mode.focused(), id);
    }
    mode.press("enter");
    assert!(mode.shell.read_with(mode.cx, |shell, _| shell.games[1].favorite));
    click(mode.cx, FAVORITE);
    mode.settle();
    assert!(!mode.shell.read_with(mode.cx, |shell, _| shell.games[1].favorite));
    assert!(mode.shows(CARD), "a click on the card does not reach the shade");

    click(mode.cx, SHADE);
    mode.settle();
    assert!(!mode.shows(CARD) && mode.shows(COVER));
    assert_eq!(mode.focused(), COVER);
}

#[gpui::test]
fn the_mouse_turns_the_card_that_it_presses(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-card-mouse", 2, cx);
    for cover in ["recent:PeliGames:/fixture/1", "cover:PeliGames:/fixture/3"] {
        click(mode.cx, cover);
        mode.settle();
        assert!(mode.shows(CARD), "{cover}");
        mode.press("escape");
        mode.settle();
        assert_eq!(mode.focused(), cover);
    }
}

#[gpui::test]
fn play_brings_the_card_to_the_middle_before_the_game_starts(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-card-play", 0, cx);
    mode.cx.executor().allow_parking();
    mode.press("right enter");
    mode.settle();
    let card = mode.cx.debug_bounds(CARD).unwrap();
    mode.press("enter");
    assert!(flying(&mut mode) && !started(&mut mode));
    mode.shell.read_with(mode.cx, |shell, _| {
        let source = shell.launch_teleport.as_ref().unwrap().source.bounds;
        assert!((source.center() - card.center()).magnitude() < 1., "{source:?} from {card:?}");
    });
    mode.press("down enter f10");
    assert!(flying(&mut mode) && !mode.shows("full-screen-menu"), "only back is heard");
    mode.press("escape");
    assert!(!flying(&mut mode) && !started(&mut mode));
    assert!(mode.shows(CARD) && mode.active(), "back only gives up the start");

    mode.press("enter");
    mode.wait(4_000);
    assert!(!flying(&mut mode) && started(&mut mode));

    mode.change(|shell, _| {
        shell.library_execution.pending_path = None;
        shell.preferences.interface.launch_effect = LaunchEffect::Disabled;
    });
    mode.press("enter");
    assert!(!flying(&mut mode), "without an effect the game starts at once");
}

#[gpui::test]
fn holding_a_cover_plays_and_letting_it_go_early_does_not(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-card-hold", 0, cx);
    mode.connect(&["Pad"]);
    mode.press("right");
    let press = |mode: &mut Mode, milliseconds| {
        mode.signal(Signal::Press(Button::South));
        mode.wait(milliseconds);
    };
    press(&mut mode, 700);
    assert!(!flying(&mut mode));
    mode.signal(Signal::Release(Button::South));
    mode.wait(3_000);
    assert!(!flying(&mut mode) && !mode.shows(CARD) && !started(&mut mode));

    press(&mut mode, 100);
    mode.signal(Signal::Release(Button::South));
    assert!(mode.shows(CARD), "a short press turns the card");
    mode.press("escape");
    mode.settle();

    press(&mut mode, 300);
    mode.wait(1_300);
    assert!(flying(&mut mode));
    mode.signal(Signal::Release(Button::South));
    assert!(flying(&mut mode) && !mode.shows(CARD));
    mode.signal(Signal::Press(Button::East));
    assert!(!flying(&mut mode));

    let cover = mode.cx.debug_bounds(COVER).unwrap().center();
    mode.cx.simulate_mouse_down(cover, MouseButton::Left, Modifiers::default());
    mode.wait(300);
    mode.wait(1_300);
    assert!(flying(&mut mode));
    mode.cx.simulate_mouse_up(cover, MouseButton::Left, Modifiers::default());
    assert!(flying(&mut mode) && !mode.shows(CARD));
}

#[gpui::test]
fn what_does_not_let_the_game_start_is_solved_from_the_card(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-card-solve", 0, cx);
    mode.press("right enter");
    mode.change(|shell, cx| {
        shell.full_screen.update(cx, |screen, _| {
            let metadata = peligames_desktop::game_details::Metadata {
                steam_pending: true,
                ..Default::default()
            };
            screen.set_metadata("PeliGames:/fixture/1", metadata);
        });
    });
    assert_eq!(mode.focused(), MORE);
    assert!(!mode.shows(PLAY));
    mode.press("enter");
    assert!(mode.visiting());
    mode.press("escape");
    assert!(mode.shows(CARD) && !mode.visiting());
    mode.change(|shell, _| shell.games.retain(|game| game.id() != "/fixture/1"));
    assert!(!mode.shows(CARD) && mode.shows("full-screen-library"));
}

/// The top stays in reach of the mouse while something is open over the library.
#[gpui::test]
fn a_click_on_the_top_does_not_press_the_chosen_button(cx: &mut TestAppContext) {
    let mut mode = open("full-screen-card-top", 0, cx);
    let favorite =
        |mode: &mut Mode| mode.shell.read_with(mode.cx, |shell, _| shell.games[1].favorite);
    let title = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, cx| shell.full_screen.read(cx).library.title.clone())
    };
    for steps in ["down", "down down"] {
        click(mode.cx, "full-screen-title-games");
        click(mode.cx, COVER);
        mode.settle();
        assert!(mode.shows(CARD));
        mode.press(steps);
        click(mode.cx, "full-screen-title-favorites");
        assert_eq!(title(&mut mode), Title::Favorites, "{steps}");
        assert!(!mode.visiting() && !mode.shows(CARD) && !favorite(&mut mode), "{steps}");
    }
    click(mode.cx, "full-screen-title-games");

    click(mode.cx, "full-screen-arrange");
    let before = mode.shell.read_with(mode.cx, |s, _| s.preferences.full_screen.titles().to_vec());
    click(mode.cx, "full-screen-title-favorites");
    assert!(!mode.shows("full-screen-side-arrange"));
    let after = mode.shell.read_with(mode.cx, |s, _| s.preferences.full_screen.titles().to_vec());
    assert_eq!(before, after, "no line of the panel is pressed");
}
