//! The guide over the store, with the pointer and the keyboard.
use super::store::{WIDTHS, act, change, enter, resize, search, store};
use crate::{
    navigation::Route,
    screens::{appimage::tests::click, hub::{Action, View}},
    state::Shell,
};
use gpui::{Entity, TestAppContext, VisualTestContext, px};
use peligames_desktop::interface::Appearance;
use std::time::Duration;

/// Records that the add-ons were already chosen, or that they were not.
fn chosen(shell: &Entity<Shell>, cx: &mut VisualTestContext, done: bool) {
    change(shell, cx, |shell| {
        shell.hub.overview.as_mut().unwrap().state.selection_completed = done;
    });
}

fn shown(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("hub-guide").is_some()
}

/// Lets the operation that the guide started finish.
fn finish(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
}

#[gpui::test]
fn it_opens_over_the_hub_and_gives_the_focus_back(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-open", cx);
    for close in ["escape", "hub-guide-close"] {
        click(cx, "hub-help");
        assert!(shown(cx) && cx.debug_bounds("addon-hub-page").is_some());
        if close == "escape" {
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
        } else {
            click(cx, close);
        }
        assert!(!shown(cx), "{close}");
        cx.update(|window, cx| {
            let shell = shell.read(cx);
            assert!(shell.route == Route::AddonHub && !shell.hub.busy);
            assert!(!shell.hub.chose_addons(), "closing answers nothing");
            assert!(shell.hub.focus["hub-help"].is_focused(window));
        });
    }
}

#[gpui::test]
fn only_the_first_time_asks_whether_to_explore(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-again", cx);
    chosen(&shell, cx, true);
    click(cx, "hub-help");
    assert!(cx.debug_bounds("hub-guide-skip").is_none());
    click(cx, "hub-guide-open");
    assert!(!shown(cx));
    shell.read_with(cx, |shell, _| assert!(shell.route == Route::AddonHub && !shell.hub.busy));

    chosen(&shell, cx, false);
    click(cx, "hub-help");
    assert!(cx.debug_bounds("hub-guide-skip").is_some());
    click(cx, "hub-guide-open");
    finish(cx);
    assert!(!shown(cx));
    shell.read_with(cx, |shell, _| {
        assert!(shell.route == Route::AddonHub && shell.hub.chose_addons());
    });

    chosen(&shell, cx, false);
    click(cx, "hub-help");
    click(cx, "hub-guide-skip");
    finish(cx);
    assert!(!shown(cx));
    shell.read_with(cx, |shell, _| {
        assert!(shell.route == Route::Library && shell.hub.chose_addons());
    });
}

#[gpui::test]
fn what_was_open_behind_it_stays(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-behind", cx);
    click(cx, "hub-card-nexus");
    click(cx, "hub-help");
    click(cx, "hub-guide-close");
    assert!(cx.debug_bounds("hub-addon-details").is_some());
    change(&shell, cx, |shell| shell.hub.configure = Some("nexus".into()));
    click(cx, "hub-help");
    assert!(shown(cx) && cx.debug_bounds("native-addon-panel").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.hub.configure.as_deref(), Some("nexus"));
        assert_eq!(shell.hub.details.selected.as_deref(), Some("nexus"));
    });
    // Leaving the Hub closes it.
    click(cx, "hub-help");
    shell.update(cx, |shell, cx| shell.navigate(Route::Library, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(!shell.hub.guide.is_open()));
}

#[gpui::test]
fn nothing_of_the_page_is_drawn_over_it(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-over", cx);
    click(cx, "hub-card-nexus");
    search(&shell, cx, "opti");
    assert!(cx.debug_bounds("hub-search-results").is_some());
    click(cx, "hub-help");
    assert!(shown(cx) && cx.debug_bounds("hub-search-results").is_none());
    click(cx, "hub-guide-close");
    assert!(cx.debug_bounds("hub-search-results").is_none());
    act(&shell, cx, Action::List);
    search(&shell, cx, "");
    act(&shell, cx, Action::Categories);
    change(&shell, cx, |shell| shell.hub.hovered_title = Some("hub-card-title-nexus".into()));
    act(&shell, cx, Action::Guide);
    assert!(shown(cx) && cx.debug_bounds("hub-category-menu").is_none());
    shell.read_with(cx, |shell, _| assert_eq!(shell.hub.hovered_title, None));
}

#[gpui::test]
fn exploring_leads_to_the_first_page_of_the_store(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-explore", cx);
    chosen(&shell, cx, false);
    change(&shell, cx, |shell| {
        shell.hub.view = View::Installed;
        shell.hub.category = "mods".into();
    });
    act(&shell, cx, Action::Details("nexus".into()));
    search(&shell, cx, "opti");
    click(cx, "hub-help");
    click(cx, "hub-guide-open");
    finish(cx);
    assert!(!shown(cx) && cx.debug_bounds("addon-hub-banner").is_some());
    shell.read_with(cx, |shell, cx| {
        assert!(shell.hub.view == View::Explore && shell.hub.details.selected.is_none());
        assert_eq!(shell.hub.category, "all");
        assert!(shell.hub.search.read(cx).content.is_empty());
    });
}

#[gpui::test]
fn it_leaves_the_focus_to_the_import_of_a_dropped_file(cx: &mut TestAppContext) {
    let (profile, shell, cx) = store("guide-drop", cx);
    click(cx, "hub-help");
    let dropped = profile.path().join("Game.exe");
    std::fs::write(&dropped, b"game").unwrap();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.open_dropped_path(dropped, window, cx));
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        let import = shell.read(cx).drop_import.as_ref().unwrap();
        assert!(import.focus.contains_focused(window, cx));
    });
}

#[gpui::test]
fn the_keyboard_stays_in_it(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-keys", cx);
    chosen(&shell, cx, true);
    let help = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let focus = shell.read(cx).hub.focus["hub-help"].clone();
            window.focus(&focus);
        });
        cx.run_until_parked();
        enter(cx);
        assert!(shown(cx), "releasing the key that opened it does not close it");
    };
    // Close, then the main button, then around again.
    for keys in ["tab", "shift-tab", "tab tab", "tab tab tab"] {
        help(cx);
        cx.simulate_keystrokes(keys);
        enter(cx);
        assert!(!shown(cx), "{keys}");
    }
}

#[gpui::test]
fn it_waits_for_what_the_hub_is_doing(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-busy", cx);
    click(cx, "hub-help");
    change(&shell, cx, |shell| shell.hub.busy = true);
    cx.simulate_keystrokes("escape");
    click(cx, "hub-guide-close");
    click(cx, "hub-guide-skip");
    assert!(shown(cx));
    change(&shell, cx, |shell| {
        shell.hub.busy = false;
        shell.hub.error = Some("failure".into());
    });
    // In the smallest window, without scrolling.
    resize(cx, 960., 640.);
    let guide = cx.debug_bounds("hub-guide").unwrap();
    let error = cx.debug_bounds("hub-guide-error").unwrap();
    let open = cx.debug_bounds("hub-guide-open").unwrap();
    assert!(guide.contains(&error.origin) && error.bottom() <= open.top(), "{error:?} {guide:?}");
    click(cx, "hub-guide-close");
    assert!(!shown(cx));
}

#[gpui::test]
fn it_fits_the_window_in_every_language_and_appearance(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("guide-sizes", cx);
    change(&shell, cx, |shell| shell.hub.guide.show());
    for (language, appearance) in [("pt-BR", Appearance::Dark), ("en", Appearance::Light)] {
        shell.update(cx, |shell, cx| {
            shell.select_language(language, cx);
            shell.preferences.interface.appearance = appearance;
            crate::widgets::theme::install(&shell.preferences, cx);
            cx.notify();
        });
        for (width, height) in [(WIDTHS[0], 1000.), (960., 640.), (760., 640.), (720., 640.)] {
            resize(cx, width, height);
            let guide = cx.debug_bounds("hub-guide").unwrap();
            assert!(guide.left() >= px(0.) && guide.right() <= px(width));
            assert!(guide.top() >= px(44.) && guide.bottom() <= px(height));
            for control in ["hub-guide-close", "hub-guide-skip", "hub-guide-open"] {
                let control = cx.debug_bounds(control).unwrap();
                assert!(guide.contains(&control.origin) && guide.contains(&control.bottom_right()));
            }
            if height == 1000. {
                let notes = cx.debug_bounds("hub-guide-notes").unwrap();
                let open = cx.debug_bounds("hub-guide-open").unwrap();
                assert!(
                    notes.bottom() < open.top(),
                    "{language} at {width}x{height}: {notes:?} {open:?}"
                );
            }
        }
    }
}
