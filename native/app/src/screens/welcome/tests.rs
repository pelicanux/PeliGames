//! Drives the tour as a person does, with the pointer and the keyboard.
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    screens::appimage::tests::{Computer, click, launcher},
    state::Shell,
};
use gpui::{Entity, KeyUpEvent, Keystroke, TestAppContext, VisualTestContext, px, size};

fn open(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| shell.open_welcome(cx));
    cx.run_until_parked();
}

fn shown(cx: &mut VisualTestContext) -> Vec<&'static str> {
    [
        "welcome-slide-appimage",
        "welcome-slide-welcome",
        "welcome-slide-addons",
        "welcome-slide-library",
        "welcome-slide-storage",
        "welcome-slide-game-details",
        "welcome-slide-themes",
        "welcome-slide-community",
    ]
    .into_iter()
    .filter(|id| cx.debug_bounds(id).is_some())
    .collect()
}

/// A control is activated when the key is released, which `simulate_keystrokes` leaves out.
fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_steps_move_with_the_buttons_and_the_indicators(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("steps", Computer::default(), cx);
    shell.update(cx, |shell, cx| shell.greet(false, cx));
    cx.run_until_parked();
    assert_eq!(shown(cx), ["welcome-slide-welcome"]);
    click(cx, "welcome-back");
    assert_eq!(shown(cx), ["welcome-slide-welcome"], "there is nothing before it");
    click(cx, "welcome-next");
    assert_eq!(shown(cx), ["welcome-slide-addons"]);
    click(cx, "welcome-step-6");
    assert_eq!(shown(cx), ["welcome-slide-community"]);
    assert!(cx.debug_bounds("welcome-step-7").is_none());
    assert!(cx.debug_bounds("welcome-matrix").is_some());
    click(cx, "welcome-back");
    assert_eq!(shown(cx), ["welcome-slide-themes"]);
    click(cx, "welcome-next");
    click(cx, "welcome-next");
    assert!(shown(cx).is_empty(), "the last step finishes the tour");
    shell.read_with(cx, |shell, _| {
        assert!(shell.preferences.welcome_completed);
        // Without a choice of add-ons yet, the Hub explains itself.
        assert!(shell.route == Route::AddonHub && shell.hub.guide.is_open());
    });
    shell.update(cx, |shell, cx| shell.greet(false, cx));
    cx.run_until_parked();
    assert!(shown(cx).is_empty(), "it opens by itself only once");
}

#[gpui::test]
fn the_dialog_fits_the_window_and_keeps_its_controls_visible(cx: &mut TestAppContext) {
    let loose = Computer {
        appimage: true,
        ..Default::default()
    };
    let (_profile, shell, _, cx) = launcher("sizes", loose, cx);
    open(&shell, cx);
    for (width, height) in [(1920., 1080.), (1200., 820.), (960., 640.)] {
        cx.simulate_resize(size(px(width), px(height)));
        for step in ["welcome-step-0", "welcome-step-1", "welcome-step-7"] {
            click(cx, step);
            let dialog = cx.debug_bounds("welcome-tour").unwrap();
            assert!(dialog.size.width <= px(1180.) && dialog.left() >= px(0.));
            assert!(dialog.bottom() <= px(height) && dialog.right() <= px(width));
            let next = cx.debug_bounds("welcome-next").unwrap();
            assert!(dialog.bottom() - next.bottom() < px(20.), "nothing is left below the buttons");
            for control in ["welcome-skip", "welcome-next", "welcome-language"] {
                let control = cx.debug_bounds(control).unwrap();
                assert!(dialog.contains(&control.origin) && dialog.contains(&control.bottom_right()));
            }
        }
    }
}

#[gpui::test]
fn each_shortcut_opens_its_page(cx: &mut TestAppContext) {
    let loose = Computer {
        appimage: true,
        ..Default::default()
    };
    let (_profile, shell, _, cx) = launcher("shortcuts", loose, cx);
    for (step, page) in [
        ("welcome-step-0", Some(SettingsPage::Tools)),
        ("welcome-step-4", Some(SettingsPage::Storage)),
        ("welcome-step-6", Some(SettingsPage::Interface)),
        ("welcome-step-7", Some(SettingsPage::Connections)),
        ("welcome-step-2", None),
    ] {
        open(&shell, cx);
        click(cx, step);
        click(cx, "welcome-shortcut");
        assert!(shown(cx).is_empty());
        shell.read_with(cx, |shell, _| match page {
            Some(page) => assert!(shell.route == Route::Settings && shell.settings_page == page),
            None => assert!(shell.route == Route::AddonHub && !shell.hub.guide.is_open()),
        });
    }
    open(&shell, cx);
    click(cx, "welcome-step-5");
    click(cx, "welcome-shortcut");
    shell.read_with(cx, |shell, _| assert!(shell.route == Route::Library));
    open(&shell, cx);
    click(cx, "welcome-step-3");
    click(cx, "welcome-shortcut");
    shell.read_with(cx, |shell, _| assert!(shell.route == Route::Install));
}

#[gpui::test]
fn the_keyboard_stays_in_the_tour_and_escape_skips_it(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("keyboard", Computer::default(), cx);
    open(&shell, cx);
    // The first control is the language and the last one is "Next".
    cx.simulate_keystrokes("shift-tab");
    enter(cx);
    assert_eq!(shown(cx), ["welcome-slide-addons"]);
    cx.simulate_keystrokes("tab");
    enter(cx);
    assert!(cx.debug_bounds("welcome-languages").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("welcome-languages").is_none());
    assert_eq!(shown(cx), ["welcome-slide-addons"]);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(shown(cx).is_empty());
    assert!(shell.read_with(cx, |shell, _| shell.preferences.welcome_completed));
}

#[gpui::test]
fn the_language_changes_without_leaving_the_step(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("language", Computer::default(), cx);
    open(&shell, cx);
    click(cx, "welcome-next");
    for (option, language) in [("welcome-language-en", "en"), ("welcome-language-pt-BR", "pt-BR")] {
        click(cx, "welcome-language");
        click(cx, option);
        assert_eq!(shown(cx), ["welcome-slide-addons"]);
        assert!(cx.debug_bounds("welcome-languages").is_none());
        shell.read_with(cx, |shell, _| {
            assert_eq!(shell.preferences.language, language);
            assert_eq!(shell.preferences.language_selection.as_deref(), Some(language));
        });
    }
    // The list closes by pressing its control again or anywhere else.
    click(cx, "welcome-language");
    click(cx, "welcome-language");
    assert!(cx.debug_bounds("welcome-languages").is_none());
}

#[gpui::test]
fn only_the_tour_opens_maintenance_at_its_end(cx: &mut TestAppContext) {
    let loose = Computer {
        appimage: true,
        ..Default::default()
    };
    let (_profile, shell, _, cx) = launcher("scroll", loose, cx);
    cx.simulate_resize(size(px(1200.), px(640.)));
    let visit = |cx: &mut VisualTestContext, route| {
        shell.update(cx, |shell, cx| shell.activate_navigation(route, cx));
        cx.run_until_parked();
    };
    let first_section = |cx: &mut VisualTestContext| {
        // What scrolling asked for is applied by the next frame.
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        cx.debug_bounds("maintenance-logs").unwrap().top()
    };
    let maintenance = NavDestination::Settings(SettingsPage::Tools);
    visit(cx, maintenance);
    let top = first_section(cx);
    open(&shell, cx);
    click(cx, "welcome-shortcut");
    assert!(first_section(cx) < top, "the AppImage options are the last ones");
    visit(cx, NavDestination::Page(Route::Library));
    visit(cx, maintenance);
    assert_eq!(first_section(cx), top);
}
