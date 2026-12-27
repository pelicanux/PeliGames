use crate::{
    navigation::{GameTab, Route},
    state::Shell,
};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use peligames_desktop::{
    DesktopServices,
    library::LibraryGame,
    startup::{LaunchReport, Notes, OpenRequest},
};
use std::time::Duration;

struct Fixture(std::path::PathBuf);
impl Fixture {
    fn new(name: &str) -> Self {
        let root = format!("peligames-open-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(root))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn game(name: &str) -> LibraryGame {
    serde_json::from_value(serde_json::json!({
        "info": {"name": name, "path": format!("/games/{name}.exe"), "app_id": null, "cover_url": null, "launcher": "PeliGames"},
    }))
    .unwrap()
}

fn shell<'a>(
    Fixture(root): &Fixture,
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, &'a mut VisualTestContext) {
    let services = DesktopServices::open(root.join("config")).unwrap();
    let home = root.join("home");
    let (view, cx) = cx.add_window_view(|window, cx| Shell::new(services, home, window, cx));
    cx.run_until_parked();
    view.update(cx, |shell, cx| {
        shell.library_runtime.loaded = true;
        shell.library_scanning = false;
        shell.set_library_games(vec![game("first"), game("second")]);
        cx.notify();
    });
    cx.run_until_parked();
    (view, cx)
}

fn request(view: &Entity<Shell>, request: OpenRequest, cx: &mut VisualTestContext) {
    view.update(cx, |shell, cx| shell.handle_open_request(request, cx));
    cx.run_until_parked();
}

fn last_notice(view: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |shell, _| {
        shell
            .chrome_ui
            .toasts
            .last()
            .and_then(|notice| notice.message.clone())
    })
}

#[gpui::test]
fn a_shortcut_request_opens_its_game_after_the_scan(cx: &mut TestAppContext) {
    let root = Fixture::new("shortcut");
    let (view, cx) = shell(&root, cx);
    view.update(cx, |shell, _| shell.library_scanning = true);
    let second = || OpenRequest::ShowGame("/games/second.exe".into());
    request(&view, second(), cx);
    view.read_with(cx, |shell, _| assert_eq!(shell.route, Route::Library));
    // The scan reorders the library; the request still finds its own game.
    view.update(cx, |shell, _| {
        shell.set_library_games(vec![game("second"), game("first")]);
        shell.library_scanning = false;
    });
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    view.read_with(cx, |shell, _| {
        assert_eq!(shell.route, Route::Game(0));
        assert!(shell.showing_details_of(0));
    });
    // Asking again keeps the page as it is.
    view.update(cx, |shell, _| shell.tab = GameTab::Addon);
    request(&view, second(), cx);
    view.read_with(cx, |shell, _| {
        assert!(shell.tab == GameTab::Addon)
    });
}

#[gpui::test]
fn requests_that_cannot_be_met_are_visible(cx: &mut TestAppContext) {
    let root = Fixture::new("unmet");
    let (view, cx) = shell(&root, cx);
    request(&view, OpenRequest::ShowGame("/games/gone.exe".into()), cx);
    assert!(last_notice(&view, cx).unwrap().contains("não foi encontrado"));
    request(&view, OpenRequest::Unsupported("--other".into()), cx);
    assert!(last_notice(&view, cx).unwrap().contains("--other"));
    view.read_with(cx, |shell, _| assert_eq!(shell.route, Route::Library));
}

#[gpui::test]
fn a_link_for_a_missing_addon_is_reported_without_its_contents(cx: &mut TestAppContext) {
    let root = Fixture::new("link");
    let (view, cx) = shell(&root, cx);
    cx.executor().allow_parking();
    request(
        &view,
        OpenRequest::AddonLink {
            addon_id: "example-service".into(),
            link: "scheme://host/secret".into(),
        },
        cx,
    );
    let message = last_notice(&view, cx).unwrap();
    assert!(message.contains("example-service"), "{message}");
    assert!(!message.contains("secret"), "{message}");
}

#[gpui::test]
fn the_failure_of_the_shortcut_that_opened_the_launcher_can_be_dismissed(cx: &mut TestAppContext) {
    let root = Fixture::new("report");
    let (view, cx) = shell(&root, cx);
    cx.update(|window, cx| {
        view.update(cx, |shell, cx| {
            let notes = Notes {
                report: Some(LaunchReport {
                    entry: "/games/first.exe".into(),
                    error: "falhou".into(),
                    log: None,
                }),
                ..Notes::default()
            };
            shell.show_startup_notes(notes, window, cx);
        })
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("launch-report-dialog").is_some());
    let close = cx.debug_bounds("launch-report-dismiss").unwrap().center();
    cx.simulate_click(close, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("launch-report-dialog").is_none());
}
