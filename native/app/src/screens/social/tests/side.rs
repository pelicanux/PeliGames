//! The members always in sight.
use super::*;
use crate::screens::social::View;
use gpui::size;

const BAR: &str = "members-bar";

#[gpui::test]
fn the_members_stay_on_the_side_without_the_dock(cx: &mut TestAppContext) {
    let mut window = window("members-side", cx);
    assert!(!window.shows(BAR));
    window.click("members-pin");
    assert!(!window.shows(PANEL), "only the members were asked for");
    let bar = window.cx.debug_bounds(BAR).unwrap();
    assert_eq!((bar.right(), bar.bottom()), (px(1279.), px(819.)));
    assert!(window.shell.read_with(window.cx, |shell, _| shell.preferences.matrix.members_pinned));

    window.shell.update(window.cx, |shell, cx| {
        made_up::entitle(shell, "owner");
        shell.preferences.dock.position = Position::Right;
        cx.notify();
    });
    window.cx.run_until_parked();
    assert_eq!(window.cx.debug_bounds(BAR).unwrap().left(), px(1.));

    window.cx.simulate_resize(size(px(860.), px(820.)));
    window.cx.run_until_parked();
    assert!(!window.shows(BAR), "the page needs the room");
    window.cx.simulate_resize(size(px(1280.), px(820.)));
    window.cx.run_until_parked();
    window.click("members-pin");
    assert!(!window.shows(BAR));
}

#[gpui::test]
fn the_bar_of_the_library_fits_beside_the_members(cx: &mut TestAppContext) {
    let mut window = window("members-toolbar", cx);
    for pinned in [false, true] {
        if pinned {
            window.click("members-pin");
        }
        for width in (860..1700).step_by(10) {
            window.cx.simulate_resize(size(px(width as f32), px(820.)));
            window.cx.run_until_parked();
            let mut bounds = |id| window.cx.debug_bounds(id);
            let (social, pin) = (bounds("social").unwrap(), bounds("members-pin").unwrap());
            let bar = bounds(BAR);
            // Over the members when they are there, or in the library.
            let end = bar.map_or(px(width as f32 - 20.), |bar| bar.right());
            assert!(pin.right() <= social.right(), "{width}: {pin:?} in {social:?}");
            let last = bounds("library-toolbar-end").unwrap();
            let library = bar.map_or(px(width as f32), |bar| bar.left());
            assert!(last.right() <= library - px(20.), "{width}: {last:?} before {library:?}");
            assert!(social.size.width >= px(66.), "{width}: {social:?}");
            assert!(social.right() <= end, "{width}: {social:?} before {end:?}");
        }
    }
}

#[gpui::test]
fn a_member_on_the_side_opens_where_to_talk(cx: &mut TestAppContext) {
    let mut window = window("members-open", cx);
    window.click("members-pin");
    assert!(window.shows("members-bar-@ana:example.org"));
    assert!(!window.shows("members-bar-@clara:example.org"), "who is away is put away");
    window.click("members-bar-away");
    assert!(window.shows("members-bar-@clara:example.org"));
    assert!(!window.shows("members-bar-@_discord_42:example.org"), "it is not a person");

    assert!(!window.shows("members-bar-@jogador:example.org"), "the person is at the top");
    window.click("members-bar-@fabio:example.org");
    assert!(window.social(|social, _| matches!(social.view, View::Members(_))));
    window.click("social-close");
    window.click("members-bar-@ana:example.org");
    assert!(window.social(|social, _| social.looks_at("@ana:example.org")));
}

#[gpui::test]
fn the_title_bar_opens_the_community_away_from_the_library(cx: &mut TestAppContext) {
    let mut window = window("social-title-bar", cx);
    assert!(!window.shows("titlebar-social"));
    window.shell.update(window.cx, |s, cx| s.navigate(crate::navigation::Route::Settings, cx));
    window.cx.run_until_parked();
    window.click("titlebar-social");
    assert!(window.shows("social-panel"));
}
