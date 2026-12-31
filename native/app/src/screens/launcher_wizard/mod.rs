//! Installs the launcher of another store: one screen where everything is already chosen, and what
//! is going on while it installs.
mod installed;
mod view;

pub(crate) use installed::InstalledLaunchers;

use crate::{
    navigation::Route,
    state::Shell,
    widgets::{
        dialog,
        input::TextInput,
        transfer::{Report, Transfer},
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::installation::{
    DownloadedInstaller, LauncherInstallRequest, LauncherRecipe, LauncherStep,
};
use std::{
    collections::BTreeSet,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

pub struct LauncherWizardState {
    pub recipe: LauncherRecipe,
    pub destination: Entity<TextInput>,
    pub selected_deps: BTreeSet<String>,
    /// The versions of Proton are listed, to take another one.
    choosing_proton: bool,
    /// The folder and what else can be changed are in sight.
    options: bool,
    /// Another copy was asked for, although the launcher is installed.
    another: bool,
    pub busy: bool,
    step: LauncherStep,
    transfer: Transfer,
    /// The pointer is over the button with the progress, which then offers to cancel.
    stopping: bool,
    pub cancelling: bool,
    pub cancel: Option<Arc<AtomicBool>>,
    pub error: Option<String>,
    pub completed: bool,
    pub installer_override: Option<DownloadedInstaller>,
    pub focus: FocusHandle,
    pub material: dialog::Material,
}

impl LauncherWizardState {
    fn advance(&mut self, step: LauncherStep, preparing: String, setup: String) {
        let (phase, done, total) = match step {
            LauncherStep::Downloading { received, total } => {
                ("downloading".into(), received, total)
            }
            LauncherStep::Preparing => (preparing, 0, None),
            LauncherStep::Setup => (setup, 0, None),
        };
        self.step = step;
        self.transfer.update(Report { phase, done, total }, Instant::now());
    }
}

impl Shell {
    fn wizard_text(&self, key: &str) -> String {
        self.i18n.section("ui-launcher-install-wizard", key)
    }

    pub fn open_launcher_wizard(
        &mut self,
        recipe_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recipe = match self.services.launcher_recipes().and_then(|recipes| {
            recipes
                .into_iter()
                .find(|r| r.id == recipe_id)
                .ok_or_else(|| format!("Receita de launcher desconhecida: {recipe_id}."))
        }) {
            Ok(recipe) => recipe,
            Err(err) => {
                self.message = Some(err);
                cx.notify();
                return;
            }
        };
        let placeholder = self.wizard_text("folder");
        let destination = cx.new(|cx| TextInput::new(placeholder, cx));
        let focus = cx.focus_handle();
        window.focus(&focus);
        self.close_battle_net_choice(cx);
        let installing = recipe.clone();
        self.launcher_wizard = Some(LauncherWizardState {
            recipe,
            destination,
            selected_deps: BTreeSet::new(),
            choosing_proton: false,
            options: false,
            another: false,
            busy: false,
            step: LauncherStep::Preparing,
            transfer: Transfer::default(),
            stopping: false,
            cancelling: false,
            cancel: None,
            error: None,
            completed: false,
            installer_override: None,
            focus,
            material: dialog::Material::default(),
        });
        self.refresh_installation_runners(cx);
        cx.notify();

        let service = self.services.clone();
        let home = self.isolated_home.clone();
        cx.spawn(async move |this, cx| {
            let folder = cx
                .background_executor()
                .spawn(async move { service.default_launcher_folder(&home, &installing) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let Some(wizard) = s.launcher_wizard.as_mut() else {
                    return;
                };
                match folder {
                    Ok(folder) => wizard.destination.clone().update(cx, |input, cx| {
                        if input.content.trim().is_empty() {
                            input.set_content(folder.to_string_lossy().into_owned(), cx);
                        }
                    }),
                    Err(error) => wizard.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn close_launcher_wizard(&mut self, cx: &mut Context<Self>) {
        if self.launcher_wizard.as_ref().is_some_and(|w| w.busy) {
            return;
        }
        self.launcher_wizard = None;
        cx.notify();
    }

    pub fn pick_launcher_destination(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.launcher_wizard.as_ref() else {
            return;
        };
        if wizard.busy {
            return;
        }
        let title = self.wizard_text("choose_where_to_install_the_launcher");
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: false,
            directories: true,
            multiple: false,
            accept_label: None,
            title: Some(title.into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = prompt.await else {
                return;
            };
            let Some(chosen) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |s, cx| {
                let Some(wizard) = s.launcher_wizard.as_mut() else {
                    return;
                };
                let entity = wizard.destination.clone();
                let next = chosen.to_string_lossy().into_owned();
                entity.update(cx, |input, cx| input.set_content(next, cx));
                cx.notify();
            });
        })
        .detach();
    }

    /// Everything that the installation needs is there.
    fn launcher_wizard_ready(&self, wizard: &LauncherWizardState, cx: &App) -> bool {
        !wizard.busy
            && !self.installation_proton.is_empty()
            && !wizard.destination.read(cx).content.trim().is_empty()
    }

    pub fn start_launcher_install(&mut self, cx: &mut Context<Self>) {
        let ready =
            self.launcher_wizard.as_ref().is_some_and(|w| self.launcher_wizard_ready(w, cx));
        let proton = self.installation_proton.clone();
        let Some(wizard) = self.launcher_wizard.as_mut().filter(|_| ready) else {
            return;
        };
        let cancel = Arc::new(AtomicBool::new(false));
        wizard.busy = true;
        wizard.step = LauncherStep::Downloading { received: 0, total: None };
        wizard.transfer = Transfer::default();
        let connecting = Report { phase: "connecting".into(), ..Default::default() };
        wizard.transfer.update(connecting, Instant::now());
        wizard.stopping = false;
        wizard.cancelling = false;
        wizard.cancel = Some(cancel.clone());
        wizard.error = None;

        let request = LauncherInstallRequest {
            recipe_id: wizard.recipe.id.clone(),
            directory: wizard.destination.read(cx).content.trim().to_string(),
            proton,
            dependencies: wizard.selected_deps.iter().cloned().collect(),
            installer_override: wizard.installer_override.clone(),
        };
        let service = self.services.clone();
        let home = self.isolated_home.clone();
        cx.notify();

        let latest = Arc::new(Mutex::new(None));
        let sent = latest.clone();
        let work = cx.background_executor().spawn(async move {
            let tell = |step| *sent.lock().unwrap_or_else(PoisonError::into_inner) = Some(step);
            service.install_launcher(&home, request, cancel, &tell)
        });
        let progress = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PROGRESS_INTERVAL).await;
                let step = latest.lock().unwrap_or_else(PoisonError::into_inner).take();
                let Some(step) = step else { continue };
                let shown = this.update(cx, |s, cx| {
                    let (preparing, setup) = (s.wizard_text("preparing"), s.wizard_text("setup"));
                    if let Some(wizard) = s.launcher_wizard.as_mut() {
                        wizard.advance(step, preparing, setup);
                        cx.notify();
                    }
                });
                if shown.is_err() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            drop(progress);
            let _ = this.update(cx, |s, cx| {
                let error = match result {
                    Ok((_, games)) => {
                        s.set_library_games(games);
                        s.library_filter = "Launchers".into();
                        None
                    }
                    Err(error) => Some(error),
                };
                if let Some(wizard) = s.launcher_wizard.as_mut() {
                    let cancelled = std::mem::take(&mut wizard.cancelling);
                    wizard.busy = false;
                    wizard.cancel = None;
                    wizard.completed = error.is_none();
                    wizard.error = error.filter(|_| !cancelled);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cancel_launcher_install(&mut self, cx: &mut Context<Self>) {
        if let Some(wizard) = self.launcher_wizard.as_mut()
            && let Some(cancel) = wizard.cancel.as_ref()
        {
            wizard.cancelling = true;
            cancel.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    fn finish_launcher_wizard(&mut self, cx: &mut Context<Self>) {
        self.launcher_wizard = None;
        self.navigate(Route::Library, cx);
        cx.notify();
    }
}
