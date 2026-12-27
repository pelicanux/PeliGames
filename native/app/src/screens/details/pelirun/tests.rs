//! The options card, its popup and the panel slot, over an isolated profile folder.
use super::super::tests::fixture;
use super::{HostSlot, Instructions, Panel, instructions::Target};
use crate::{
    navigation::{GameTab, Route},
    state::Shell,
};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

struct Cleanup(std::path::PathBuf);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open_options<'a>(
    name: &str,
    cx: &'a mut TestAppContext,
) -> (Cleanup, Entity<Shell>, &'a mut VisualTestContext) {
    let (root, host) = fixture(name);
    std::fs::create_dir_all(root.join("prefix")).unwrap();
    let home = root.join("home");
    let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, home, w, cx));
    cx.simulate_resize(size(px(1280.), px(1600.)));
    view.update(cx, |s, cx| {
        s.library_runtime.loaded = true;
        s.route = Route::Game(0);
        s.tab = GameTab::Options;
        cx.notify();
    });
    cx.run_until_parked();
    (Cleanup(root), view, cx)
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn instructions(view: &Entity<Shell>, cx: &mut VisualTestContext) -> Entity<Instructions> {
    view.read_with(cx, |s, _| {
        s.details_runtime
            .pelirun
            .popup
            .as_ref()
            .expect("popup closed")
            .view
            .clone()
    })
}

fn clipboard(cx: &mut VisualTestContext) -> String {
    cx.read_from_clipboard()
        .and_then(|item| item.text())
        .unwrap_or_default()
}

#[gpui::test]
fn popup_opens_over_a_ready_profile_and_keeps_copied_per_target(cx: &mut TestAppContext) {
    let (root, view, cx) = open_options("pelirun-popup", cx);
    click("opts-pelirun-btn", cx);
    assert!(cx.debug_bounds("details-pelirun-modal").is_some());
    let profiles = root.0.join("config/pelirun");
    assert!(profiles.join("profiles/details-fixture.json").is_file());
    let binary = profiles.join("pelirun").to_string_lossy().into_owned();

    // A PeliGames game starts on the generic launcher; Steam adds its placeholder.
    let popup = instructions(&view, cx);
    popup.read_with(cx, |p, _| assert_eq!(p.target, Target::Outro));
    let line = format!("'{binary}' --profile details-fixture --");
    click("pelirun-copy-line", cx);
    assert_eq!(clipboard(cx), line);
    click("pelirun-target-Steam", cx);
    click("pelirun-copy-line", cx);
    assert_eq!(clipboard(cx), format!("{line} %command%"));

    // Heroic asks for the program and its arguments; what was copied is still remembered.
    click("pelirun-target-Heroic", cx);
    assert!(cx.debug_bounds("pelirun-copy-line").is_none());
    popup.read_with(cx, |p, _| assert_eq!(p.copied.as_deref(), Some("Steam:line")));
    click("pelirun-copy-binary", cx);
    assert_eq!(clipboard(cx), binary);
    click("pelirun-copy-args", cx);
    assert_eq!(clipboard(cx), "--profile details-fixture --");

    // Refreshing keeps the launcher and forgets the copy.
    click("pelirun-refresh", cx);
    popup.read_with(cx, |p, _| {
        assert_eq!(p.target, Target::Heroic);
        assert!(p.copied.is_none());
    });

    // Escape closes only the popup.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("details-pelirun-modal").is_none());
    view.read_with(cx, |s, _| assert!(matches!(s.route, Route::Game(_))));
}

#[gpui::test]
fn an_addon_panel_receives_the_instructions_in_place_of_its_button(cx: &mut TestAppContext) {
    let (_root, view, cx) = open_options("pelirun-panel", cx);
    let panel = view.update(cx, |s, cx| {
        let host = s.services.clone();
        let panel = cx.new(|cx| {
            Panel::new(
                host,
                "example".into(),
                peligames_addon_kit::manifest::Target::GameMods,
                "game".into(),
                Default::default(),
                cx,
            )
        });
        s.show_pelirun_in_panel(&panel, "pelirun", cx);
        assert!(matches!(
            panel.read(cx).host_slot("pelirun"),
            Some(HostSlot::Pending(_))
        ));
        panel
    });
    cx.run_until_parked();
    panel.read_with(cx, |panel, _| {
        assert!(matches!(
            panel.host_slot("pelirun"),
            Some(HostSlot::Content(_))
        ));
    });
    assert!(cx.debug_bounds("details-pelirun-modal").is_none());
}

#[gpui::test]
fn the_command_field_selects_everything_and_cannot_be_edited(cx: &mut TestAppContext) {
    let (_root, _view, cx) = open_options("pelirun-field", cx);
    cx.update(|_, cx| crate::widgets::input::init(cx));
    click("opts-pelirun-btn", cx);
    click("pelirun-copy-line", cx);
    let line = clipboard(cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string("other".into()));
    click("pelirun-field-line", cx);
    cx.simulate_keystrokes("backspace ctrl-v ctrl-x");
    assert_eq!(clipboard(cx), "other");
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(clipboard(cx), line);
}

#[gpui::test]
fn a_failed_export_becomes_a_notification_without_a_popup(cx: &mut TestAppContext) {
    let (root, view, cx) = open_options("pelirun-failure", cx);
    // The helper cannot be written where a folder already exists.
    std::fs::create_dir_all(root.0.join("config/pelirun/pelirun")).unwrap();
    click("opts-pelirun-btn", cx);
    assert!(cx.debug_bounds("details-pelirun-modal").is_none());
    view.read_with(cx, |s, _| {
        assert!(s.details_runtime.pelirun.preparing.is_none());
        let notice = &s.chrome_ui.store.items.first().expect("no notification");
        assert_eq!(notice.source.as_deref(), Some("PeliRun"));
    });
}
