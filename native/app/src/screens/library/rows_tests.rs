use crate::{
    screens::appimage::tests::{Computer, launcher},
    state::Shell,
};
use gpui::{Context, TestAppContext, VisualTestContext, px};
use peligames_desktop::{GameInfo, library::LibraryGame};

const GAMES: usize = 200;

fn fill(shell: &mut Shell, list: bool, cx: &mut Context<Shell>) {
    shell.library_runtime.loaded = true;
    shell.library_runtime.draws_all = false;
    shell.preferences.library_list = list;
    let game = |index| {
        LibraryGame::from_info(GameInfo {
            name: format!("Game {index:03}"),
            path: format!("/made/up/{index:03}"),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        })
    };
    shell.games = (0..GAMES).map(game).collect();
    cx.notify();
}

/// The first and the last game drawn, and how many are.
fn drawn(cx: &mut VisualTestContext) -> (usize, usize, usize) {
    let is_drawn = |index: &usize| {
        let selector: &'static str = format!("library-cover-{index}").leak();
        cx.debug_bounds(selector).is_some()
    };
    let drawn: Vec<_> = (0..GAMES).filter(is_drawn).collect();
    (drawn[0], drawn[drawn.len() - 1], drawn.len())
}

#[gpui::test]
fn only_the_games_near_the_window_are_drawn(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("library-rows", Computer::default(), cx);
    for list in [false, true] {
        shell.update(cx, |shell, cx| {
            fill(shell, list, cx);
            shell.library_runtime.scroll.set_offset(Default::default());
        });
        cx.run_until_parked();
        let (first, last, count) = drawn(cx);
        assert_eq!((first, last + 1), (0, count));
        assert!(count < GAMES / 2, "{count}");

        // What only keeps its place is as tall as what is drawn.
        let heights: Vec<_> = ["game-0", "game-199"]
            .into_iter()
            .map(|id| cx.debug_bounds(id).unwrap().size.height)
            .collect();
        assert!((heights[0] - heights[1]).abs() < px(1.), "{heights:?}");

        shell.update(cx, |shell, cx| {
            shell.library_runtime.scroll.scroll_to_bottom();
            cx.notify();
        });
        cx.run_until_parked();
        let (first, last, count) = drawn(cx);
        assert_eq!((last, last + 1 - first), (GAMES - 1, count));
        assert!(count < GAMES / 2, "{count}");

        // With fewer games the place of before does not exist any more.
        shell.update(cx, |shell, cx| {
            shell.games.truncate(12);
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(drawn(cx), (0, 11, 12));
    }
}
