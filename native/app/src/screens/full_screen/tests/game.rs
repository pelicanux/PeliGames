//! The page of one game: its button, what blocks it and the way back.
use super::*;
use crate::screens::{
    appimage::tests::click,
    full_screen::game::{ADDONS, DETAILS, FAVORITE, MORE, PLAY},
};
use peligames_desktop::{
    execution::ExecutionStatus,
    game_details::{CopyReference, Metadata},
};

const PAGE: &str = "full-screen-game";
const CARD: &str = "full-screen-card";
const PATH: &str = "/fixture/1";
const COVER: &str = "cover:PeliGames:/fixture/1";
const OBSTACLE: &str = "full-screen-obstacle";

/// The page of `Game 01`, opened from the back of its card.
fn page<'a>(name: &str, cx: &'a mut TestAppContext) -> Mode<'a> {
    let mut mode = Mode::open(name, games(8, 0), cx);
    mode.press("right enter down enter");
    assert!(mode.shows(PAGE));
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
fn enter_turns_the_card_and_its_details_are_the_page_without_starting_the_game(
    cx: &mut TestAppContext,
) {
    let mut mode = Mode::open("full-screen-page", games(8, 0), cx);
    mode.press("right");
    mode.press("enter");
    assert!(mode.shows(CARD) && !mode.shows(PAGE) && mode.active());
    assert_eq!(mode.focused(), PLAY);
    mode.press("down");
    mode.hold("enter");
    assert!(mode.shows(PAGE));
    assert_eq!(mode.focused(), PLAY);
    assert_ring_around(&mut mode, PLAY);
    let failed = mode.shell.read_with(mode.cx, |shell, _| {
        shell.library_execution.failure(PATH).is_some() || shell.library_execution.any_active()
    });
    assert!(!failed, "the Enter that opened the page must not press its button");
    assert_eq!(mode.route(), Route::Library, "the window stays where it was");

    mode.press("escape");
    assert!(!mode.shows(PAGE) && mode.shows(CARD));
    assert_eq!(mode.focused(), DETAILS);
    mode.press("escape");
    assert_eq!(mode.focused(), COVER);
    mode.settle();
    assert!(!mode.shows(CARD));
    assert_ring_around(&mut mode, COVER);
}

#[gpui::test]
fn the_play_button_shows_every_state(cx: &mut TestAppContext) {
    let mut mode = page("full-screen-states", cx);
    assert!(mode.shows("full-screen-play-ready"));
    let idle = mode.cx.debug_bounds(PLAY).unwrap();
    assert!((idle.size.width - px(320.)).abs() < px(1.) && (idle.size.height - px(72.)).abs() < px(1.));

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
fn a_failed_start_is_said_once_and_stays_on_the_page(cx: &mut TestAppContext) {
    let mut mode = page("full-screen-failure", cx);
    mode.cx.executor().allow_parking();
    mode.press("enter");
    for _ in 0..100 {
        if mode.shows("full-screen-failure") {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        mode.change(|_, _| {});
    }
    assert!(mode.shows("full-screen-failure") && mode.shows("full-screen-notice"));
    let errors = mode.shell.read_with(mode.cx, |shell, _| {
        let notices = shell.chrome_ui.store.items.iter();
        notices.filter(|notice| notice.target == "error").count()
    });
    assert_eq!(errors, 1, "Enter acts when it goes down, not again when it goes up");
    mode.wait(5_000);
    assert!(!mode.shows("full-screen-notice"));
    assert!(mode.shows("full-screen-failure") && mode.shows("full-screen-play-ready"));
}

#[gpui::test]
fn what_the_window_solves_takes_the_place_of_the_button(cx: &mut TestAppContext) {
    let mut mode = page("full-screen-obstacle", cx);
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
        assert!(mode.shows(OBSTACLE) && !mode.shows(PLAY));
        assert_eq!(mode.focused(), MORE, "the way out is one Enter away");
    }
    run(&mut mode, "running");
    assert!(!mode.shows(OBSTACLE) && mode.shows(PLAY), "an open game can always be stopped");
    run(&mut mode, "finished");
    describe(&mut mode, Metadata::default());
    assert!(!mode.shows(OBSTACLE));

    mode.change(|shell, _| shell.installation_busy = true);
    assert!(mode.shows(PLAY) && mode.shows("full-screen-waiting"));
    mode.press("up enter");
    assert!(!mode.shell.read_with(mode.cx, |shell, _| shell.library_execution.any_active()));
    mode.change(|shell, _| shell.installation_busy = false);
    assert!(!mode.shows("full-screen-waiting"));
}

#[gpui::test]
fn the_page_favorites_the_game_and_opens_the_rest_without_leaving(cx: &mut TestAppContext) {
    let mut mode = page("full-screen-actions", cx);
    mode.press("down");
    assert_eq!(mode.focused(), FAVORITE);
    let favorite = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, _| shell.games[1].favorite)
    };
    mode.press("enter");
    assert!(favorite(&mut mode));
    mode.press("f");
    assert!(!favorite(&mut mode));

    for (key, button) in [("right", ADDONS), ("right", MORE)] {
        mode.press(key);
        assert_eq!(mode.focused(), button);
        mode.press("enter");
        assert!(mode.active() && mode.visiting(), "{button}");
        assert_eq!(mode.route(), Route::Game(1));
        assert!(mode.shows("full-screen-visit-bar") && !mode.shows(PAGE));
        mode.press("escape");
        assert!(!mode.visiting() && mode.shows(PAGE), "{button}");
        assert_eq!(mode.focused(), button, "the focus is back where it was");
        assert_eq!(mode.route(), Route::Library);
    }
}

#[gpui::test]
fn the_addons_of_the_game_open_whatever_was_open_in_its_page(cx: &mut TestAppContext) {
    let mut mode = page("full-screen-addons", cx);
    let saved = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, _| {
            let workspaces = shell.preferences.details_workspaces.values();
            workspaces.map(|page| page.selected.clone()).collect::<Vec<_>>()
        })
    };
    mode.press("down right right enter");
    click(mode.cx, "details-home-Overview");
    assert_eq!(saved(&mut mode), ["overview"]);
    mode.press("escape left enter");
    assert!(mode.visiting() && mode.shows("details-home-addon-cards"));
    assert_eq!(saved(&mut mode), ["home"]);
}

#[gpui::test]
fn a_game_that_leaves_the_library_closes_its_page(cx: &mut TestAppContext) {
    let mut mode = page("full-screen-gone", cx);
    mode.change(|shell, _| shell.games.retain(|game| game.id() != PATH));
    assert!(!mode.shows(PAGE) && mode.shows("full-screen-library"));
}
