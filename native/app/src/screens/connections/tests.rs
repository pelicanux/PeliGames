//! The screen of the accounts, which never reads the keyring here.
use crate::{
    navigation::{Route, SettingsPage},
    screens::{
        appimage::tests::{Computer, Profile, click, launcher},
        community::made_up,
    },
    state::Shell,
};
use gpui::{Entity, TestAppContext, VisualTestContext, px, size};
use peligames_desktop::connections::Service;

fn screen<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (Profile, Entity<Shell>, &'a mut VisualTestContext) {
    let (profile, shell, _, cx) = launcher(name, Computer::default(), cx);
    shell.update(cx, |s, cx| {
        s.connections.loaded = true;
        s.preferences.reduce_motion = true;
        s.settings_page = SettingsPage::Connections;
        s.navigate(Route::Settings, cx);
    });
    cx.simulate_resize(size(px(1400.), px(1400.)));
    cx.run_until_parked();
    (profile, shell, cx)
}

fn change(shell: &Entity<Shell>, cx: &mut VisualTestContext, with: impl FnOnce(&mut Shell)) {
    shell.update(cx, |s, cx| {
        with(s);
        cx.notify();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_accounts_are_side_by_side_and_stack_when_there_is_no_room(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = screen("connections-room", cx);
    let cards = |cx: &mut VisualTestContext| {
        ["connection-card-discord", "connection-card-matrix"]
            .map(|card| cx.debug_bounds(card).unwrap())
    };
    let [discord, matrix] = cards(cx);
    assert_eq!(discord.top(), matrix.top());
    assert_eq!(discord.size.width, matrix.size.width);
    assert!(discord.right() < matrix.left() && matrix.right() < px(1400.));
    cx.simulate_resize(size(px(800.), px(1400.)));
    change(&shell, cx, |s| s.preferences.scale = 1.3);
    let [discord, matrix] = cards(cx);
    assert!(discord.bottom() < matrix.top());
    assert!(discord.right() < px(800.));
}

#[gpui::test]
fn what_others_see_and_the_sound_are_saved(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = screen("connections-choices", cx);
    let saved = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| shell.read(cx).preferences.connections.clone())
    };
    let before = saved(cx);
    for switch in ["matrix-sharing", "matrix-covers", "matrix-sound"] {
        click(cx, switch);
    }
    let after = saved(cx);
    assert_eq!(after.matrix_sharing, !before.matrix_sharing);
    assert_eq!(after.matrix_covers, !before.matrix_covers);
    assert_eq!(after.sound_enabled, !before.sound_enabled);
    // The volume is only there with the sound on.
    for on in [true, false] {
        change(&shell, cx, |s| s.preferences.connections.sound_enabled = on);
        assert_eq!(cx.debug_bounds("matrix-volume").is_some(), on);
    }
}

#[gpui::test]
fn the_menu_has_what_the_account_allows(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = screen("connections-menu", cx);
    assert!(cx.debug_bounds("connection-login-discord").is_some());
    assert!(cx.debug_bounds("connection-refresh-discord").is_none());
    click(cx, "connection-more-discord");
    assert!(cx.debug_bounds("connection-storage-discord-true").is_some());
    assert!(cx.debug_bounds("connection-disconnect-discord").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("connection-menu").is_none());

    change(&shell, cx, |s| s.connections.cards[Service::Discord.index()].connected = true);
    assert!(cx.debug_bounds("connection-login-discord").is_none());
    assert!(cx.debug_bounds("connection-refresh-discord").is_some());
    click(cx, "connection-more-discord");
    assert!(cx.debug_bounds("connection-disconnect-discord").is_some());
    // How the sign-in is kept is not changed while it is in use.
    click(cx, "connection-storage-discord-true");
    assert!(cx.debug_bounds("connection-menu").is_some());
    cx.update(|_, cx| {
        assert!(!shell.read(cx).connections.cards[Service::Discord.index()].temporary);
    });
    click(cx, "matrix-covers");
    assert!(cx.debug_bounds("connection-menu").is_none());
}

#[gpui::test]
fn waiting_for_the_browser_can_be_given_up(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = screen("connections-waiting", cx);
    change(&shell, cx, |s| s.connections.cards[Service::Discord.index()].pending = true);
    assert!(cx.debug_bounds("connection-login-discord").is_none());
    assert!(cx.debug_bounds("connection-cancel-discord").is_some());
}

#[gpui::test]
fn the_benefits_say_what_is_missing(cx: &mut TestAppContext) {
    let (_profile, shell, cx) = screen("connections-benefits", cx);
    assert!(cx.debug_bounds("connections-benefits-off").is_some());
    assert!(cx.debug_bounds("connections-join").is_some());
    assert!(cx.debug_bounds("connections-server").is_none());
    change(&shell, cx, |s| s.connections.cards[Service::Discord.index()].connected = true);
    assert!(cx.debug_bounds("connections-server").is_some());
    change(&shell, cx, |s| made_up::entitle(s, "youtube"));
    assert!(cx.debug_bounds("connections-benefits-on").is_some());
    for gone in ["connections-join", "connections-server"] {
        assert!(cx.debug_bounds(gone).is_none(), "{gone}");
    }
}
