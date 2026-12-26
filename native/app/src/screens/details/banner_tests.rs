use super::super::State;
use crate::{navigation::Route, state::Shell};
use gpui::TestAppContext;
use peligames_desktop::{DesktopServices, GameInfo, library::LibraryGame};

#[gpui::test]
fn details_banner_updates_selection_and_ignores_stale_results(cx: &mut TestAppContext) {
    let root = std::env::temp_dir().join(format!(
        "peligames-details-banner-ui-{}",
        std::process::id()
    ));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let host = DesktopServices::open(root.join("config")).unwrap();
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
    view.update(cx, |s, cx| {
        let game = LibraryGame::from_info(GameInfo {
            name: "Fixture".into(),
            path: "/fixture/Game.exe".into(),
            launcher: "PeliGames".into(),
            app_id: None,
            cover_url: None,
        });
        s.games = vec![game.clone()];
        s.route = Route::Game(0);
        s.details_runtime = State::for_game(Some(game.clone()));
        let token = s.details_runtime.request.clone();
        assert!(s.apply_details_banner(&game, &token, "/fixture/banner.png", cx));
        assert_eq!(
            s.games[0].banner_url.as_deref(),
            Some("/fixture/banner.png")
        );
        assert_eq!(
            s.details_runtime.selected.as_ref().unwrap().banner_url,
            s.games[0].banner_url
        );
        s.route = Route::Library;
        assert!(!s.apply_details_banner(&game, &token, "/fixture/stale.png", cx));
        s.route = Route::Game(0);
        s.details_runtime = State::for_game(Some(game.clone()));
        assert!(!s.apply_details_banner(&game, &token, "/fixture/stale.png", cx));
        let token = s.details_runtime.request.clone();
        s.games[0].info.name = "Renamed".into();
        assert!(!s.apply_details_banner(&game, &token, "/fixture/stale.png", cx));
        assert_eq!(
            s.games[0].banner_url.as_deref(),
            Some("/fixture/banner.png")
        );
        s.route = Route::Library;
    });
}
