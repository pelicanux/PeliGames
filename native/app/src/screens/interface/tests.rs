//! Drives the tab of consoles over a pretended Steam.
use super::{InterfaceTab, steam};
use crate::{
    navigation::{Route, SettingsPage},
    state::Shell,
};
use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use peligames_desktop::{
    DesktopServices,
    steam_shortcut::{Presence, Status},
};
use std::sync::{Arc, Mutex};

/// A computer whose Steam never closes nor changes for real.
pub(crate) struct Computer {
    presence: Mutex<Presence>,
    failure: Option<&'static str>,
}

impl Default for Computer {
    fn default() -> Self {
        Self { presence: Mutex::new(Presence::Absent), failure: None }
    }
}

impl Computer {
    fn becomes(&self, presence: Presence) -> Result<(), String> {
        if let Some(failure) = self.failure {
            return Err(failure.into());
        }
        *self.presence.lock().unwrap() = presence;
        Ok(())
    }
}

impl steam::Backend for Computer {
    fn status(&self) -> Result<Status, String> {
        Ok(Status { presence: *self.presence.lock().unwrap(), steam_open: true })
    }
    fn add(&self) -> Result<(), String> {
        self.becomes(Presence::Added)
    }
    fn remove(&self) -> Result<(), String> {
        self.becomes(Presence::Absent)
    }
}

pub(super) fn console(
    name: &str,
    computer: Computer,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &'static mut VisualTestContext) {
    let root =
        std::env::temp_dir().join(format!("peligames-console-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    cx.update(crate::widgets::input::init);
    let services = DesktopServices::open(root.join("config")).unwrap();
    let (shell, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.clone(), window, cx));
    let cx: &'static mut VisualTestContext = Box::leak(Box::new(cx.clone()));
    shell.update(cx, |shell, cx| {
        shell.steam_library = steam::connect(Arc::new(computer), cx);
        shell.preferences.welcome_completed = true;
        shell.settings_page = SettingsPage::Interface;
        shell.navigate(Route::Settings, cx);
        shell.show_interface_tab(InterfaceTab::Console, cx);
    });
    cx.simulate_resize(size(px(1280.), px(900.)));
    cx.run_until_parked();
    (shell, cx)
}

pub(super) fn click(cx: &mut VisualTestContext, id: &'static str) {
    let at = cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}")).center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn the_launcher_is_added_to_steam_and_removed(cx: &mut TestAppContext) {
    let (_, cx) = console("steam", Computer::default(), cx);
    assert!(cx.debug_bounds("console-steam-absent-state").is_some());
    assert!(cx.debug_bounds("console-steam-remove").is_none());
    click(cx, "console-steam-add");
    assert!(cx.debug_bounds("console-steam-added-state").is_some());
    assert!(cx.debug_bounds("console-steam-add").is_none(), "there is nothing to add");
    click(cx, "console-steam-remove");
    assert!(cx.debug_bounds("console-steam-absent-state").is_some());
}

#[gpui::test]
fn a_failure_is_said_beside_the_button(cx: &mut TestAppContext) {
    let computer = Computer { failure: Some("Feche os jogos"), ..Default::default() };
    let (_, cx) = console("failure", computer, cx);
    click(cx, "console-steam-add");
    assert!(cx.debug_bounds("console-steam-error").is_some());
    assert!(cx.debug_bounds("console-steam-add").is_some(), "it can be tried again");
}

#[gpui::test]
fn the_launcher_is_told_to_open_in_full_screen(cx: &mut TestAppContext) {
    let (shell, cx) = console("start", Computer::default(), cx);
    click(cx, "console-at-start");
    let kept = shell.read_with(cx, |shell, _| {
        peligames_desktop::preferences::read(shell.services.root()).unwrap()
    });
    assert!(kept.full_screen.at_start);
    let asked = peligames_desktop::startup::OpenRequest::FullScreen;
    for _ in 0..2 {
        cx.update(|window, cx| {
            shell.update(cx, |shell, cx| shell.answer_open_request(asked.clone(), window, cx));
        });
        cx.run_until_parked();
        let active = shell.read_with(cx, |shell, cx| shell.full_screen.read(cx).is_active());
        assert!(active, "asking again does not leave it");
    }
}
