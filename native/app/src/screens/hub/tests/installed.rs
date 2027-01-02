//! Managing the installed add-ons from their cards.
use super::store::{change, enter, install, install_current, resize, store};
use crate::screens::{appimage::tests::click, hub::View};
use gpui::{TestAppContext, VisualTestContext, px};
use std::time::Duration;

#[gpui::test]
fn only_the_installed_tab_has_the_switch(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("installed-switch", cx);
    change(&shell, cx, |shell| {
        install_current(shell, "nexus");
        let overview = shell.hub.overview.as_mut().unwrap();
        overview.state.addons.get_mut("nexus").unwrap().enabled = false;
    });
    let controls = |cx: &mut VisualTestContext| {
        ["hub-card-enable-nexus", "hub-card-action-nexus"].map(|id| cx.debug_bounds(id).is_some())
    };
    assert_eq!(controls(cx), [false, true], "the pill turns it on in the store");
    click(cx, "hub-view-installed_filter");
    assert_eq!(controls(cx), [true, false]);
    assert_eq!(cx.debug_bounds("hub-card-nexus").unwrap().size.height, px(172.));
    change(&shell, cx, |shell| {
        let overview = shell.hub.overview.as_mut().unwrap();
        overview.state.addons.get_mut("nexus").unwrap().enabled = true;
    });
    assert_eq!(controls(cx), [true, true], "what is on can be set up");
}

#[gpui::test]
fn the_switch_moves_at_once_and_returns_when_it_fails(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("installed-optimistic", cx);
    change(&shell, cx, |shell| {
        install_current(shell, "nexus");
        shell.hub.view = View::Installed;
        // Registered as disabled, but without its package.
        let state = &mut shell.hub.overview.as_mut().unwrap().state;
        state.addons.get_mut("nexus").unwrap().enabled = false;
        let file = shell.services.root().join("settings/addons.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, serde_json::to_vec(state).unwrap()).unwrap();
    });
    let knob = |cx: &mut VisualTestContext| {
        let switch = cx.debug_bounds("hub-card-enable-nexus").unwrap();
        cx.debug_bounds("hub-card-rail-nexus-knob").unwrap().left() - switch.left()
    };
    let off = knob(cx);
    click(cx, "hub-card-enable-nexus");
    assert_eq!(knob(cx) - off, px(25.), "on before the service answers");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.hub.switching, Some(("nexus".into(), true)));
        assert!(shell.hub.busy && shell.hub.details.selected.is_none());
    });
    assert!(cx.debug_bounds("hub-card-enable-nexus").is_some());
    assert!(cx.debug_bounds("hub-card-progress-nexus").is_none());
    // There is nothing to run, so the service refuses.
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert!(shell.hub.error.is_some() && !shell.hub.busy);
        assert_eq!(shell.hub.switching, None);
        assert!(!shell.hub.overview.as_ref().unwrap().state.addons["nexus"].enabled);
    });
    assert_eq!(knob(cx), off, "off again");
    assert!(cx.debug_bounds("hub-messages").is_some());
}

#[gpui::test]
fn the_version_is_a_choice_only_among_several(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("installed-versions", cx);
    change(&shell, cx, |shell| {
        install_current(shell, "nexus");
        shell.hub.view = View::Installed;
    });
    assert!(cx.debug_bounds("hub-version-nexus").is_none());
    change(&shell, cx, |shell| {
        let overview = shell.hub.overview.as_mut().unwrap();
        install(overview, "nexus", &["0.0.9", "0.0.10", "0.0.2"]);
    });
    let open = |cx: &mut VisualTestContext| cx.debug_bounds("hub-version-menu-nexus").is_some();
    click(cx, "hub-version-nexus");
    assert!(open(cx));
    let tops = ["0.0.10", "0.0.9", "0.0.2"].map(|version| {
        let id: &'static str = Box::leak(format!("hub-version-nexus-{version}").into_boxed_str());
        cx.debug_bounds(id).unwrap().top()
    });
    assert!(tops[0] < tops[1] && tops[1] < tops[2], "the newest first: {tops:?}");
    click(cx, "hub-version-nexus");
    assert!(!open(cx));
    // The version in use has the focus, and the arrows follow the order on screen.
    enter(cx);
    cx.simulate_keystrokes("down");
    cx.update(|window, cx| {
        assert!(shell.read(cx).hub.focus["hub-version-nexus-0.0.2"].is_focused(window));
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!open(cx));
    click(cx, "hub-version-nexus");
    click(cx, "hub-version-nexus-0.0.10");
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.hub.busy_id.as_deref(), Some("nexus"));
        assert!(shell.hub.menu.is_none() && shell.hub.details.selected.is_none());
    });
}

#[gpui::test]
fn a_long_list_of_versions_stays_in_the_window(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("installed-many", cx);
    resize(cx, 760., 420.);
    let versions: Vec<_> = (1..=30).map(|patch| format!("0.0.{patch}")).collect();
    change(&shell, cx, |shell| {
        let versions: Vec<_> = versions.iter().map(String::as_str).collect();
        install(shell.hub.overview.as_mut().unwrap(), "nexus", &versions);
        shell.hub.view = View::Installed;
    });
    click(cx, "hub-version-nexus");
    let menu = cx.debug_bounds("hub-version-menu-nexus").unwrap();
    assert!(menu.size.height <= px(240.) && menu.bottom() <= px(420.), "{menu:?}");
    // 0.0.1 is in use, at the end of the list.
    let shown = |cx: &mut VisualTestContext, id| {
        let option = cx.debug_bounds(id).unwrap();
        assert!(
            option.top() >= menu.top() && option.bottom() <= menu.bottom(),
            "{id}: {option:?} {menu:?}"
        );
    };
    shown(cx, "hub-version-nexus-0.0.1");
    cx.simulate_keystrokes("home");
    cx.run_until_parked();
    shown(cx, "hub-version-nexus-0.0.30");
}

#[gpui::test]
fn a_version_of_the_previous_interface_is_not_a_choice(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("installed-old", cx);
    let previous = |shell: &mut crate::state::Shell, version: &str| {
        let addons = &mut shell.hub.overview.as_mut().unwrap().state.addons;
        let versions = &mut addons.get_mut("nexus").unwrap().versions;
        let manifest = &mut versions.get_mut(version).unwrap().manifest;
        manifest.entrypoints.ui = Some("ui/index.js".into());
    };
    change(&shell, cx, |shell| {
        install(shell.hub.overview.as_mut().unwrap(), "nexus", &["0.0.9", "0.0.8", "0.0.2"]);
        previous(shell, "0.0.2");
        shell.hub.view = View::Installed;
    });
    click(cx, "hub-version-nexus");
    assert!(cx.debug_bounds("hub-version-nexus-0.0.8").is_some());
    assert!(cx.debug_bounds("hub-version-nexus-0.0.2").is_none());
    // In use, it leaves nothing here to manage.
    change(&shell, cx, |shell| previous(shell, "0.0.9"));
    assert!(cx.debug_bounds("hub-card-nexus").is_none());
}

#[gpui::test]
fn an_update_does_not_take_the_settings_away(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = store("installed-update", cx);
    change(&shell, cx, |shell| {
        install(shell.hub.overview.as_mut().unwrap(), "nexus", &["0.0.9"]);
    });
    assert!(cx.debug_bounds("hub-card-action-nexus").is_some());
    assert!(cx.debug_bounds("hub-card-configure-nexus").is_none(), "one pill in the store");
    click(cx, "hub-view-installed_filter");
    for width in [1600., 960., 760.] {
        resize(cx, width, 640.);
        let [card, switch, settings, update] = [
            "hub-card-nexus",
            "hub-card-enable-nexus",
            "hub-card-configure-nexus",
            "hub-card-action-nexus",
        ]
        .map(|id| cx.debug_bounds(id).unwrap());
        assert!(
            switch.right() <= settings.left()
                && settings.right() <= update.left()
                && update.right() < card.right(),
            "at {width}: {switch:?} {settings:?} {update:?}"
        );
        // The rail and some of the text.
        assert!(switch.size.width >= px(76.), "at {width}: {switch:?}");
        assert_eq!(card.size.height, px(172.));
    }
    click(cx, "hub-card-configure-nexus");
    shell.read_with(cx, |shell, _| assert_eq!(shell.hub.configure.as_deref(), Some("nexus")));
    click(cx, "hub-back");
    change(&shell, cx, |shell| {
        let overview = shell.hub.overview.as_mut().unwrap();
        overview.state.addons.get_mut("nexus").unwrap().enabled = false;
    });
    assert!(cx.debug_bounds("hub-card-configure-nexus").is_none(), "nothing to set up while off");
}
