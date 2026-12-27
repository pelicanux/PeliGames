//! Layout of the overview of a game whose only known path is its folder, as native Linux games of
//! Steam have: neither a prefix nor an executable.
use super::tests::fixture;
use crate::{
    navigation::{GameTab, Route},
    state::Shell,
};
use gpui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext, px, size};

const PARTS: [&str; 8] = [
    "game-details-dialog",
    "game-details-header",
    "details-cover",
    "details-info",
    "details-title",
    "details-actions",
    "details-facts",
    "game-details-body",
];

/// Opens the game, enters its overview as the user does and returns where each part ended up.
fn open_overview(
    view: &Entity<Shell>,
    prefix: Option<&str>,
    cx: &mut VisualTestContext,
) -> [Bounds<Pixels>; PARTS.len()] {
    view.update(cx, |s, cx| {
        s.games[0].prefix = prefix.map(str::to_owned);
        s.details_runtime = Default::default();
        s.tab = GameTab::Home;
        s.route = Route::Game(0);
        cx.notify();
    });
    cx.run_until_parked();
    let overview = cx.debug_bounds("details-home-Overview").unwrap();
    cx.simulate_click(overview.center(), Modifiers::default());
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("details-path-prefix").is_some(), prefix.is_some());
    assert!(cx.debug_bounds("details-path-executable").is_none());
    PARTS.map(|part| cx.debug_bounds(part).unwrap_or_else(|| panic!("missing {part}")))
}

#[gpui::test]
fn overview_with_a_single_path_keeps_the_header_and_cards_compact(cx: &mut TestAppContext) {
    let (root, host) = fixture("single-path");
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let folder = root.join("game").to_string_lossy().into_owned();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    cx.run_until_parked();
    view.update(cx, |s, _| {
        s.library_runtime.loaded = true;
        s.library_runtime.focus_ready = false;
        let game = &mut s.games[0];
        game.info.launcher = "Steam".into();
        game.info.path = folder.clone();
        game.info.app_id = Some("892970".into());
        game.external_id = Some("steam:892970".into());
        game.platform = Some("native".into());
        game.directory = Some(folder.clone());
        game.executable = None;
        game.proton = None;
        game.minutes = 52_080;
        game.last_played = 1_000;
    });

    for (width, height) in
        [(2560., 1393.), (2055., 1228.), (1600., 900.), (1280., 1000.), (960., 720.)]
    {
        cx.simulate_resize(size(px(width), px(height)));
        for name in ["Valheim", "Children of Morta"] {
            view.update(cx, |s, _| s.games[0].info.name = name.into());
            let single = open_overview(&view, None, cx);
            let tile = cx.debug_bounds("details-path-game").unwrap();
            let [dialog, header, cover, _, title, actions, facts, _] = single;
            let at = format!("{name} at {width}x{height}");

            assert!(
                (header.size.width - dialog.size.width + px(2.)).abs() < px(1.),
                "the header must span the dialog: {at}: {header:?} {dialog:?}"
            );
            assert!(
                (header.right() - actions.right() - px(28.)).abs() < px(1.),
                "the actions must stay at the right edge: {at}: {actions:?} {header:?}"
            );
            assert!(
                (cover.top() - header.top() - px(20.)).abs() < px(1.),
                "the cover must stay at the top: {at}: {cover:?} {header:?}"
            );
            assert!(title.size.height < px(40.), "the title must fit one line: {at}: {title:?}");
            assert!(facts.size.height < px(80.), "stretched facts: {at}: {facts:?}");
            assert!(tile.size.height < px(80.), "stretched path: {at}: {tile:?}");

            // A second path only splits the row of paths in two.
            assert_eq!(single, open_overview(&view, Some(&folder), cx), "{at}");
        }
    }
}
