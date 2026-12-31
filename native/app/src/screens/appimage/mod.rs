//! The AppImage this launcher may be running from: installing it for the user, the question asked
//! when it opens and its removal. `Integration` owns the state and the tasks.
mod prompt;
mod removal;
#[cfg(all(test, feature = "ui-tests"))]
pub(crate) mod tests;

use crate::{i18n::Translations, state::Shell, widgets::dialog};
use dialog::modern::Controls;
use gpui::*;
use peligames_desktop::{
    DesktopServices,
    appimage::{AppImageStatus, WORK_IN_PROGRESS},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// What the integration needs from the system. Tests never install nor remove anything.
pub(crate) trait Backend: Send + Sync {
    fn status(&self) -> Result<AppImageStatus, String>;
    fn install(&self) -> Result<(), String>;
    fn removal(&self) -> Result<Vec<PathBuf>, String>;
    fn remove(&self, confirmed: &[PathBuf]) -> Result<(), String>;
}

#[cfg_attr(all(test, feature = "ui-tests"), allow(dead_code))]
struct System {
    services: DesktopServices,
    home: PathBuf,
}

impl Backend for System {
    fn status(&self) -> Result<AppImageStatus, String> {
        self.services.appimage_status()
    }
    fn install(&self) -> Result<(), String> {
        self.services.install_appimage(&self.home)
    }
    fn removal(&self) -> Result<Vec<PathBuf>, String> {
        self.services.appimage_removal()
    }
    fn remove(&self, confirmed: &[PathBuf]) -> Result<(), String> {
        self.services.remove_appimage(&self.home, confirmed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Operation {
    Installing,
    Reviewing,
    Removing,
}

/// What the owner of the integration does about it.
pub(crate) enum Event {
    /// The installed copy will open in place of this one.
    Installing,
    Failed(Operation, String),
    /// The removal was confirmed; only the owner knows whether the launcher may close now.
    Removing,
    /// "Don't ask again" about installing.
    Dismissed,
    /// The installed copy, or the removal, waits for this process to end.
    Finished,
}

pub(crate) struct Integration {
    backend: Arc<dyn Backend>,
    status: Option<AppImageStatus>,
    operation: Option<Operation>,
    /// Why the last installation failed.
    error: Option<String>,
    prompt: Option<prompt::Prompt>,
    removal: Option<removal::Removal>,
    controls: Controls,
    focus: FocusHandle,
    material: dialog::Material,
}
impl EventEmitter<Event> for Integration {}

impl Integration {
    pub(crate) fn new(backend: Arc<dyn Backend>, cx: &mut Context<Self>) -> Self {
        Self {
            status: backend.status().ok(),
            backend,
            operation: None,
            error: None,
            prompt: None,
            removal: None,
            controls: Default::default(),
            focus: cx.focus_handle(),
            material: Default::default(),
        }
    }

    /// Whether this launcher came from an AppImage, installed or only opened.
    pub(crate) fn from_appimage(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|status| status.appimage || status.installed)
    }

    /// Where the AppImage would be installed, when it was only opened.
    pub(crate) fn offer(&self) -> Option<&str> {
        self.status
            .as_ref()
            .filter(|status| status.appimage && !status.installed)
            .map(|status| status.target.as_str())
    }

    pub(crate) fn installing(&self) -> bool {
        self.operation == Some(Operation::Installing)
    }

    pub(crate) fn busy(&self) -> bool {
        self.operation.is_some()
    }

    pub(crate) fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub(crate) fn forget_error(&mut self) {
        self.error = None;
    }

    pub(crate) fn has_dialog(&self) -> bool {
        self.prompt.is_some() || self.removal.is_some()
    }

    pub(crate) fn install(&mut self, cx: &mut Context<Self>) {
        if self.busy() || self.offer().is_none() {
            return;
        }
        self.error = None;
        cx.emit(Event::Installing);
        self.run(Operation::Installing, cx, |backend| backend.install(), |this, result, cx| {
            match result {
                Ok(()) => this.finish(cx),
                Err(error) => {
                    this.error = Some(error.clone());
                    cx.emit(Event::Failed(Operation::Installing, error));
                }
            }
        });
    }

    /// Stays busy until the window closes.
    fn finish(&mut self, cx: &mut Context<Self>) {
        self.operation = Some(Operation::Installing);
        cx.emit(Event::Finished);
    }

    fn run<T: Send + 'static>(
        &mut self,
        operation: Operation,
        cx: &mut Context<Self>,
        work: impl FnOnce(&dyn Backend) -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        self.operation = Some(operation);
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { work(&*backend) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.operation = None;
                done(this, result, cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

pub(crate) fn attach(
    services: &DesktopServices,
    home: &Path,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Entity<Integration> {
    #[cfg(all(test, feature = "ui-tests"))]
    let backend = {
        let _ = (services, home);
        Arc::new(tests::Computer::default())
    };
    #[cfg(not(all(test, feature = "ui-tests")))]
    let backend = Arc::new(System {
        services: services.clone(),
        home: home.into(),
    });
    connect(backend, window, cx)
}

fn connect(
    backend: Arc<dyn Backend>,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Entity<Integration> {
    let integration = cx.new(|cx| Integration::new(backend, cx));
    cx.observe(&integration, |_, _, cx| cx.notify()).detach();
    cx.subscribe_in(&integration, window, |shell, integration, event, window, cx| match event {
        Event::Installing => shell.complete_welcome(cx),
        Event::Removing => {
            let working = shell.work_in_progress(cx);
            integration.update(cx, |integration, cx| {
                if working {
                    integration.refuse_removal(WORK_IN_PROGRESS.into(), cx);
                } else {
                    integration.remove(cx);
                }
            });
        }
        Event::Dismissed => {
            shell.preferences.appimage_prompt_dismissed = true;
            shell.save_preferences(cx);
        }
        Event::Failed(operation, error) => {
            let title = match operation {
                Operation::Installing => shell.i18n.section("welcome", "installTitle"),
                _ => removal::text(&shell.i18n, "uninstall_appimage"),
            };
            shell.push_notice("error", Some(&title), error.clone(), None, cx);
        }
        Event::Finished => window.remove_window(),
    })
    .detach();
    integration
}

impl Shell {
    /// Whether closing now would interrupt an installation or a download of the launcher.
    fn work_in_progress(&self, cx: &App) -> bool {
        self.installation_busy
            || self.launcher_wizard.as_ref().is_some_and(|wizard| wizard.busy)
            || self.library_mutation_busy()
            || self.services.game_copy_busy()
            || self.protons.read(cx).busy()
            || self.launcher_updates.read(cx).busy()
            || self.battle_net.read(cx).busy()
    }

    /// The welcome goes first, and what is already over the page is answered before.
    pub(crate) fn appimage_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.welcome.read(cx).is_open() || self.chrome_ui.modal.is_some() {
            return None;
        }
        self.appimage
            .update(cx, |appimage, cx| appimage.layer(&self.i18n, window, cx))
    }
}

impl Integration {
    fn layer(
        &mut self,
        i18n: &Translations,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.removal.is_some() {
            return Some(self.removal_dialog(i18n, window, cx));
        }
        self.prompt
            .is_some()
            .then(|| self.prompt_dialog(i18n, window, cx))
    }
}
