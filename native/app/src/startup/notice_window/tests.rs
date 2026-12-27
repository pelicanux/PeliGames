use super::{NoticeWindow, SIZE};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext};
use peligames_desktop::{
    preferences::Preferences,
    startup::{Blocked, LaunchReport, Reason},
};

fn open(reason: Reason, cx: &mut TestAppContext) -> (Entity<NoticeWindow>, &mut VisualTestContext) {
    let blocked = Blocked {
        reason,
        requests: None,
    };
    let (view, cx) = cx.add_window_view(|window, cx| {
        NoticeWindow::new(blocked, &Preferences::default(), window, cx)
    });
    cx.simulate_resize(SIZE);
    cx.run_until_parked();
    (view, cx)
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("missing {id}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn shortcut() -> Reason {
    Reason::Shortcut(LaunchReport {
        entry: "/games/Example/game.exe".into(),
        error: "falhou".into(),
        log: Some("/logs/game.log".into()),
    })
}

#[gpui::test]
fn every_reason_fits_the_window_and_can_be_closed(cx: &mut TestAppContext) {
    for (reason, buttons) in [
        (shortcut(), ["startup-close", "startup-open-launcher"]),
        (
            Reason::Storage {
                root: "/config/PeliGames".into(),
                error: "ocupado".into(),
            },
            ["startup-close", "startup-retry"],
        ),
        (
            Reason::Reset {
                root: "/missing/.config/PeliGames".into(),
                error: "interrompida".into(),
            },
            ["startup-new-profile", "startup-restore"],
        ),
        (
            Reason::Unavailable("sem acesso ".repeat(400)),
            ["startup-close", "startup-restart"],
        ),
    ] {
        let (_, cx) = open(reason, cx);
        // A long error scrolls; it never pushes the actions out of the window.
        for id in buttons {
            let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("missing {id}"));
            assert!(bounds.bottom() <= SIZE.height, "{id} is outside the window");
            assert!(bounds.right() <= SIZE.width, "{id} is outside the window");
        }
        click("startup-window-close", cx);
        assert!(cx.windows().is_empty());
    }
}

#[gpui::test]
fn shortcut_failure_names_the_game_its_error_and_its_log(cx: &mut TestAppContext) {
    let (view, cx) = open(shortcut(), cx);
    let content = view.read_with(cx, |notice, _| notice.content());
    let (_, name, path) = content.card.unwrap();
    assert_eq!(name, "game.exe");
    assert_eq!(path.as_deref(), Some("/games/Example/game.exe"));
    assert_eq!(content.title, "O jogo não abriu");
    assert_eq!(content.error, "falhou");
    assert_eq!(content.log.as_deref(), Some("/logs/game.log"));
}

#[gpui::test]
fn the_new_profile_cannot_be_chosen_when_it_is_not_safe(cx: &mut TestAppContext) {
    // Without a readable journal nothing proves that the previous files are still there.
    let reason = Reason::Reset {
        root: "/missing/.config/PeliGames".into(),
        error: "interrompida".into(),
    };
    let (view, cx) = open(reason, cx);
    assert!(view.read_with(cx, |notice, _| notice.refusal.is_some()));
    click("startup-new-profile", cx);
    view.read_with(cx, |notice, _| {
        assert!(!notice.busy);
        assert_eq!(notice.error, None);
    });
}

#[gpui::test]
fn a_refused_action_stays_in_the_window_with_its_error(cx: &mut TestAppContext) {
    let (view, cx) = open(
        Reason::Storage {
            root: "/config/PeliGames".into(),
            error: "primeiro erro".into(),
        },
        cx,
    );
    view.update(cx, |notice, cx| {
        notice.then_restart(|| Err("segundo erro".into()), cx);
        assert!(notice.busy);
    });
    cx.run_until_parked();
    view.read_with(cx, |notice, _| {
        assert!(!notice.busy);
        assert_eq!(notice.error.as_deref(), Some("segundo erro"));
    });
    assert!(cx.debug_bounds("startup-error").is_some());
}
