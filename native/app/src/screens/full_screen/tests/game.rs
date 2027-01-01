//! What is done with a game: its button, what blocks it, its details and the way back.
use super::*;
use crate::screens::{
    appimage::tests::click,
    full_screen::game::{DETAILS, FAVORITE, MODS, MORE, PLAY},
};
use peligames_desktop::{
    execution::ExecutionStatus,
    game_details::{CopyReference, Metadata},
    interface::LaunchEffect,
};

const CARD: &str = "full-screen-card";
const PATH: &str = "/fixture/1";
const COVER: &str = "cover:PeliGames:/fixture/1";

/// The card of `Game 01`, already turned.
fn card<'a>(name: &str, cx: &'a mut TestAppContext) -> Mode<'a> {
    let mut mode = Mode::open(name, games(8, 0), cx);
    mode.change(|shell, _| {
        shell.preferences.interface.launch_effect = LaunchEffect::Disabled;
    });
    mode.press("right enter");
    mode.settle();
    assert!(mode.shows(CARD));
    mode
}

fn run(mode: &mut Mode, state: &str) {
    mode.change(|shell, _| {
        shell.library_execution.statuses = vec![ExecutionStatus {
            id: "run".into(),
            path: PATH.into(),
            state: state.into(),
            log: String::new(),
            error: None,
        }];
    });
}

fn describe(mode: &mut Mode, metadata: Metadata) {
    mode.change(|shell, cx| {
        shell.full_screen.update(cx, |screen, _| {
            screen.set_metadata("PeliGames:/fixture/1", metadata)
        });
    });
}

#[gpui::test]
fn the_details_are_the_page_of_the_window_and_come_back_to_the_card(cx: &mut TestAppContext) {
    let mut mode = card("full-screen-details", cx);
    mode.press("down");
    assert_eq!(mode.focused(), DETAILS);
    for by_mouse in [false, true] {
        if by_mouse {
            click(mode.cx, DETAILS);
        } else {
            mode.press("enter");
        }
        mode.settle();
        assert!(mode.active() && mode.visiting(), "by mouse: {by_mouse}");
        assert_eq!(mode.route(), Route::Game(1));
        assert!(mode.shows("full-screen-visit-bar") && mode.shows("details-home-Overview"));
        assert!(!mode.shows(CARD));
        mode.press("escape");
        assert!(!mode.visiting() && mode.shows(CARD), "by mouse: {by_mouse}");
        assert_eq!(mode.focused(), DETAILS, "the focus is back where it was");
        assert_eq!(mode.route(), Route::Library);
    }
    mode.press("escape");
    mode.settle();
    assert!(!mode.shows(CARD));
    assert_eq!(mode.focused(), COVER);
    assert_ring_around(&mut mode, COVER);
}

/// The window has sizes of its own, which are small for who is far from a big screen.
#[gpui::test]
fn the_top_of_the_details_is_bigger_than_in_the_window(cx: &mut TestAppContext) {
    const TOP: [&str; 6] = [
        "details-play",
        "details-folder",
        "details-info",
        "game-tab-Home",
        "details-home-Overview",
        "game-details-close",
    ];
    let mut mode = Mode::window("full-screen-details-size", games(8, 0), cx);
    mode.cx.simulate_resize(size(px(2560.), px(1440.)));
    mode.change(|shell, cx| shell.library_open(1, cx));
    mode.settle();
    let in_the_window = TOP.map(|id| mode.cx.debug_bounds(id).unwrap().size.height);
    mode.press("escape");
    mode.settle();

    mode.press("f11 right enter");
    mode.settle();
    mode.press("down enter");
    mode.settle();
    assert!(mode.visiting());
    for (id, before) in TOP.into_iter().zip(in_the_window) {
        let now = mode.cx.debug_bounds(id).unwrap().size.height;
        assert!(now > before * 1.3, "{id}: {before:?} in the window, {now:?} here");
    }
}

#[gpui::test]
fn holding_enter_on_the_details_does_not_start_the_game(cx: &mut TestAppContext) {
    let mut mode = card("full-screen-details-held", cx);
    mode.press("down");
    mode.hold("enter");
    assert!(mode.visiting());
    let started = mode.shell.read_with(mode.cx, |shell, _| {
        shell.library_execution.failure(PATH).is_some() || shell.library_execution.any_active()
    });
    assert!(!started);
}

#[gpui::test]
fn the_play_button_shows_every_state(cx: &mut TestAppContext) {
    let mut mode = card("full-screen-states", cx);
    assert!(mode.shows("full-screen-play-ready"));
    let idle = mode.cx.debug_bounds(PLAY).unwrap();

    mode.change(|shell, _| shell.library_execution.pending_path = Some(PATH.into()));
    assert!(mode.shows("full-screen-play-loading"));
    mode.press("enter");
    assert!(mode.shows("full-screen-play-stopping"), "a start can be cancelled");

    mode.change(|shell, _| {
        shell.library_execution.pending_path = None;
        shell.library_execution.cancelling_path = None;
    });
    run(&mut mode, "running");
    assert!(mode.shows("full-screen-play-running"));
    run(&mut mode, "stopping");
    mode.press("enter");
    assert!(mode.shows("full-screen-play-stopping"));
    assert_eq!(mode.cx.debug_bounds(PLAY).unwrap(), idle, "the button never moves");
    assert_eq!(mode.focused(), PLAY);
}

/// The test executable cannot watch a game, so every start fails.
#[gpui::test]
fn a_failed_start_is_said_once_and_stays_on_the_card(cx: &mut TestAppContext) {
    let mut mode = card("full-screen-failure", cx);
    mode.cx.executor().allow_parking();
    mode.press("enter");
    for _ in 0..100 {
        if mode.shows("full-screen-notice") {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        mode.change(|_, _| {});
    }
    assert!(mode.shows(CARD) && mode.shows("full-screen-notice"));
    let errors = mode.shell.read_with(mode.cx, |shell, _| {
        let notices = shell.chrome_ui.store.items.iter();
        notices.filter(|notice| notice.target == "error").count()
    });
    assert_eq!(errors, 1, "Enter acts when it goes down, not again when it goes up");
    mode.wait(5_000);
    assert!(!mode.shows("full-screen-notice"));
    assert!(mode.shows("full-screen-play-ready"));
}

#[gpui::test]
fn what_the_window_solves_takes_the_place_of_the_button(cx: &mut TestAppContext) {
    let mut mode = card("full-screen-obstacle", cx);
    let reserved = Metadata {
        copy: CopyReference {
            dependents: vec!["/fixture/copy".into()],
            ..Default::default()
        },
        ..Default::default()
    };
    let pending = Metadata {
        steam_pending: true,
        ..Default::default()
    };
    for metadata in [reserved, pending] {
        describe(&mut mode, metadata);
        assert!(!mode.shows(PLAY));
        assert_eq!(mode.focused(), MORE, "the way out is one Enter away");
    }
    run(&mut mode, "running");
    assert!(mode.shows(PLAY), "an open game can always be stopped");
    run(&mut mode, "finished");
    describe(&mut mode, Metadata::default());
    assert!(mode.shows(PLAY));

    mode.change(|shell, _| shell.installation_busy = true);
    assert!(mode.shows(PLAY));
    mode.press("up enter");
    assert!(!mode.shell.read_with(mode.cx, |shell, _| shell.library_execution.any_active()));
}

#[gpui::test]
fn the_button_of_the_mods_is_only_in_the_games_that_have_them(cx: &mut TestAppContext) {
    use crate::screens::library::cover_mods::tests::give;
    let mut mode = card("full-screen-mods", cx);
    assert!(!mode.shows(MODS));
    mode.change(|shell, _| give(shell, PATH, false));
    assert_eq!(mode.focused(), PLAY, "the button that appears does not take the focus");
    mode.press("down");
    assert_eq!(mode.focused(), MODS);
    mode.press("down");
    assert_eq!(mode.focused(), DETAILS);
    mode.press("right");
    assert_eq!(mode.focused(), FAVORITE);

    mode.press("up");
    assert_eq!(mode.focused(), MODS);
    mode.cx.executor().allow_parking();
    mode.press("enter");
    let errors = mode.shell.read_with(mode.cx, |shell, _| {
        let notices = shell.chrome_ui.store.items.iter();
        notices.filter(|notice| notice.target == "error").count()
    });
    assert_eq!(errors, 1, "the add-on is not there to answer");
    assert!(mode.shows(CARD) && mode.shows("full-screen-play-ready"), "nothing else started");
}
