//! Drives the question, the installation and the removal over a pretended AppImage.
use super::Backend;
use crate::state::Shell;
use gpui::{Context, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use peligames_desktop::{DesktopServices, appimage::AppImageStatus};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub(crate) const TARGET: &str = "/home/jogador/.local/share/PeliGames";

/// A computer where nothing is installed nor removed.
#[derive(Default)]
pub(crate) struct Computer {
    pub appimage: bool,
    pub installed: bool,
    pub failure: Option<&'static str>,
    pub calls: Mutex<Vec<String>>,
}

impl Computer {
    fn answer(&self, call: String) -> Result<(), String> {
        self.calls.lock().unwrap().push(call);
        self.failure.map_or(Ok(()), |error| Err(error.into()))
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

impl Backend for Computer {
    fn status(&self) -> Result<AppImageStatus, String> {
        Ok(AppImageStatus {
            appimage: self.appimage,
            installed: self.installed,
            target: TARGET.into(),
        })
    }
    fn install(&self) -> Result<(), String> {
        self.answer("install".into())
    }
    fn removal(&self) -> Result<Vec<PathBuf>, String> {
        Ok(vec![format!("{TARGET}/app").into(), format!("{TARGET}/peligames").into()])
    }
    fn remove(&self, confirmed: &[PathBuf]) -> Result<(), String> {
        self.answer(format!("remove {}", confirmed.len()))
    }
}

pub(crate) struct Profile(PathBuf);
impl Profile {
    pub(crate) fn new(name: &str) -> Self {
        let name = format!("peligames-welcome-ui-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}
impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Moves the launcher to another computer.
pub(crate) fn on(shell: &Shell, computer: Computer, cx: &mut Context<Shell>) -> Arc<Computer> {
    let computer = Arc::new(computer);
    shell.appimage.update(cx, |appimage, cx| {
        appimage.status = computer.status().ok();
        appimage.backend = computer.clone();
        cx.notify();
    });
    computer
}

/// The launcher over a private profile, on the given computer.
pub(crate) fn launcher<'a>(
    name: &str,
    computer: Computer,
    cx: &'a mut TestAppContext,
) -> (Profile, Entity<Shell>, Arc<Computer>, &'a mut VisualTestContext) {
    let profile = Profile::new(name);
    let root = profile.path().to_path_buf();
    let services = DesktopServices::open(root.join("config")).unwrap();
    let (shell, cx) =
        cx.add_window_view(|window, cx| Shell::new(services, root.join("home"), window, cx));
    let computer = shell.update(cx, |shell, cx| {
        shell.preferences.reduce_motion = true;
        shell.save_preferences(cx);
        on(shell, computer, cx)
    });
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (profile, shell, computer, cx)
}

pub(crate) fn click(cx: &mut VisualTestContext, id: &'static str) {
    let bounds = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is not shown"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn the_question_is_asked_after_the_tour_and_remembers_the_answer_only_when_told_to(
    cx: &mut TestAppContext,
) {
    let loose = Computer {
        appimage: true,
        ..Default::default()
    };
    let (_profile, shell, computer, cx) = launcher("prompt", loose, cx);
    shell.update(cx, |shell, cx| shell.greet(false, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("appimage-prompt").is_none());
    click(cx, "welcome-skip");
    assert!(cx.debug_bounds("welcome-tour").is_none());
    assert!(cx.debug_bounds("appimage-prompt").is_some());
    let dismissed = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.preferences.appimage_prompt_dismissed)
    };

    click(cx, "appimage-prompt-skip");
    assert!(cx.debug_bounds("appimage-prompt").is_none());
    assert!(!dismissed(cx));

    shell.update(cx, |shell, cx| shell.greet(false, cx));
    cx.run_until_parked();
    click(cx, "appimage-prompt-remember");
    assert!(!dismissed(cx), "only closing the question saves it");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("appimage-prompt").is_none());
    assert!(dismissed(cx));
    shell.update(cx, |shell, cx| shell.greet(false, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("appimage-prompt").is_none());
    assert!(computer.calls().is_empty());
}

#[gpui::test]
fn a_failed_installation_stays_open_with_the_reason(cx: &mut TestAppContext) {
    let broken = Computer {
        appimage: true,
        failure: Some("no space left"),
        ..Default::default()
    };
    let (_profile, shell, computer, cx) = launcher("failure", broken, cx);
    shell.update(cx, |shell, cx| {
        shell.appimage.update(cx, |appimage, cx| appimage.ask(cx))
    });
    cx.run_until_parked();
    click(cx, "appimage-prompt-install");
    assert_eq!(computer.calls(), ["install"]);
    assert!(cx.debug_bounds("appimage-prompt").is_some());
    shell.read_with(cx, |shell, cx| {
        let appimage = shell.appimage.read(cx);
        assert!(!appimage.busy());
        assert_eq!(appimage.error(), Some("no space left"));
        assert!(shell
            .chrome_ui
            .store
            .items
            .iter()
            .any(|notice| notice.message.as_deref() == Some("no space left")));
    });
}

#[gpui::test]
fn installing_closes_this_launcher_for_the_installed_one(cx: &mut TestAppContext) {
    let loose = Computer {
        appimage: true,
        ..Default::default()
    };
    let (_profile, shell, computer, cx) = launcher("install", loose, cx);
    shell.update(cx, |shell, cx| shell.greet(false, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("welcome-slide-appimage").is_some());
    click(cx, "welcome-install");
    assert_eq!(computer.calls(), ["install"]);
    assert!(cx.windows().is_empty());
    assert!(shell.read_with(&cx.cx, |shell, _| shell.preferences.welcome_completed));
}

#[gpui::test]
fn the_removal_shows_its_folders_and_waits_for_the_confirmation(cx: &mut TestAppContext) {
    let installed = Computer {
        appimage: true,
        installed: true,
        ..Default::default()
    };
    let (_profile, shell, computer, cx) = launcher("removal", installed, cx);
    shell.update(cx, |shell, cx| {
        shell.activate_navigation(
            crate::navigation::NavDestination::Settings(crate::navigation::SettingsPage::Tools),
            cx,
        );
        shell.maintenance.show_appimage();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("maintenance-appimage-install").is_none());
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    click(cx, "maintenance-appimage-remove");
    assert!(cx.debug_bounds("appimage-removal").is_some());
    click(cx, "appimage-removal-confirm");
    assert!(computer.calls().is_empty(), "it was not accepted yet");
    click(cx, "appimage-removal-cancel");
    assert!(cx.debug_bounds("appimage-removal").is_none());

    click(cx, "maintenance-appimage-remove");
    click(cx, "appimage-removal-accept");
    shell.update(cx, |shell, _| shell.installation_busy = true);
    click(cx, "appimage-removal-confirm");
    assert!(computer.calls().is_empty(), "an installation is running");
    assert!(cx.debug_bounds("appimage-removal").is_some());
    shell.update(cx, |shell, _| {
        let refusal = shell.chrome_ui.store.items.iter().any(|notice| {
            notice.message.as_deref() == Some(peligames_desktop::appimage::WORK_IN_PROGRESS)
        });
        assert!(refusal);
        shell.installation_busy = false;
    });
    click(cx, "appimage-removal-confirm");
    assert_eq!(computer.calls(), ["remove 2"]);
    assert!(cx.windows().is_empty());
}

#[gpui::test]
fn a_launcher_from_a_package_offers_nothing_about_the_appimage(cx: &mut TestAppContext) {
    let (_profile, shell, _, cx) = launcher("package", Computer::default(), cx);
    shell.update(cx, |shell, cx| {
        shell.appimage.update(cx, |appimage, cx| appimage.ask(cx));
        shell.activate_navigation(
            crate::navigation::NavDestination::Settings(crate::navigation::SettingsPage::Tools),
            cx,
        );
    });
    cx.run_until_parked();
    for id in ["appimage-prompt", "maintenance-appimage-install", "maintenance-appimage-remove"] {
        assert!(cx.debug_bounds(id).is_none(), "{id}");
    }
}
