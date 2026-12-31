//! Battle.net in the dialog that installs a game: the native client or the one for Windows.
//! `BattleNet` owns the state and the tasks of the native one; `view` only shows them.
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
mod dialog;
mod view;

use crate::{state::Shell, widgets::transfer::{Report, Transfer}};
use gpui::{App, AppContext, Context, Entity, FocusHandle};
use peligames_desktop::{
    DesktopServices,
    openbattlenet::{Installed, Package, Progress, UpdateInfo},
};
use std::{
    path::Path,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// What the native client needs from the system. Tests never reach the network nor an installer.
trait Backend: Send + Sync {
    fn installed(&self) -> Option<Installed>;
    fn check(&self, installed: Option<&Installed>) -> Result<UpdateInfo, String>;
    fn install(
        &self,
        id: u64,
        cancel: &AtomicBool,
        emit: &(dyn Fn(Progress) + Sync),
        installing: &dyn Fn(),
    ) -> Result<(), String>;
    fn open(&self, program: &Path) -> Result<(), String>;
}

impl Backend for DesktopServices {
    fn installed(&self) -> Option<Installed> {
        self.openbattlenet()
    }
    fn check(&self, installed: Option<&Installed>) -> Result<UpdateInfo, String> {
        self.check_openbattlenet(installed)
    }
    fn install(
        &self,
        id: u64,
        cancel: &AtomicBool,
        emit: &(dyn Fn(Progress) + Sync),
        installing: &dyn Fn(),
    ) -> Result<(), String> {
        self.install_openbattlenet(id, cancel, emit, installing)
    }
    fn open(&self, program: &Path) -> Result<(), String> {
        self.open_openbattlenet(program)
    }
}

#[derive(Default)]
enum Work {
    #[default]
    Idle,
    Checking,
    Downloading(Transfer),
    /// The package manager is working, which cannot be stopped.
    Installing(Instant),
}

/// What the main button of the native client does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    Install,
    Open,
    /// The system has no package: the page of the project explains the other ways.
    Project,
    Retry,
}

/// A step of the installation, sent by its thread.
enum Step {
    Download(Progress),
    Install,
}

pub(crate) struct BattleNet {
    backend: Arc<dyn Backend>,
    /// The dialog is open.
    choosing: bool,
    focus: FocusHandle,
    material: crate::widgets::dialog::Material,
    installed: Option<Installed>,
    info: Option<UpdateInfo>,
    work: Work,
    error: Option<String>,
    cancel: Arc<AtomicBool>,
    /// The pointer is over the button with the progress, which then offers to cancel.
    stopping: bool,
}

impl Drop for BattleNet {
    fn drop(&mut self) {
        self.cancel_download();
    }
}

impl BattleNet {
    fn new(backend: Arc<dyn Backend>, cx: &App) -> Self {
        Self {
            backend,
            choosing: false,
            focus: cx.focus_handle(),
            material: Default::default(),
            installed: None,
            info: None,
            work: Work::Idle,
            error: None,
            cancel: Default::default(),
            stopping: false,
        }
    }

    pub(crate) fn busy(&self) -> bool {
        matches!(self.work, Work::Downloading(_) | Work::Installing(_))
    }

    pub(super) fn choosing(&self) -> bool {
        self.choosing
    }

    pub(super) fn choose(&mut self, cx: &mut Context<Self>) {
        self.choosing = true;
        self.check(cx);
    }

    pub(crate) fn leave(&mut self, cx: &mut Context<Self>) {
        self.choosing = false;
        cx.notify();
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.work, Work::Idle) {
            return;
        }
        self.work = Work::Checking;
        self.error = None;
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let (installed, checked) = cx
                .background_executor()
                .spawn(async move {
                    let installed = backend.installed();
                    let checked = backend.check(installed.as_ref());
                    (installed, checked)
                })
                .await;
            let _ = this.update(cx, |state, cx| {
                state.work = Work::Idle;
                state.installed = installed;
                match checked {
                    Ok(info) => state.info = Some(info),
                    Err(error) => {
                        state.info = None;
                        state.error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn package(&self) -> Option<&Package> {
        self.info.as_ref().filter(|info| info.available)?.packages.first()
    }

    /// A newer release than the installed one, when its version is known.
    fn update(&self) -> Option<&Package> {
        self.installed.as_ref()?.version.as_ref()?;
        self.package()
    }

    fn offer(&self) -> Offer {
        match () {
            _ if self.installed.is_some() => Offer::Open,
            _ if self.package().is_some() => Offer::Install,
            _ if self.info.is_some() => Offer::Project,
            _ => Offer::Retry,
        }
    }

    fn install(&mut self, cx: &mut Context<Self>) {
        let Some(package) = self.package() else {
            return;
        };
        if !matches!(self.work, Work::Idle) {
            return;
        }
        let id = package.id;
        self.work = Work::Downloading(Transfer::default());
        self.error = None;
        self.stopping = false;
        self.cancel = Default::default();
        let (backend, cancel) = (self.backend.clone(), self.cancel.clone());
        let latest = Arc::new(Mutex::new(None));
        let sent = latest.clone();
        let send = move |step| *sent.lock().unwrap_or_else(PoisonError::into_inner) = Some(step);
        let work = cx.background_executor().spawn(async move {
            let result = backend.install(
                id,
                &cancel,
                &|progress| send(Step::Download(progress)),
                &|| send(Step::Install),
            );
            (backend.installed(), result)
        });
        let progress = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PROGRESS_INTERVAL).await;
                let step = latest.lock().unwrap_or_else(PoisonError::into_inner).take();
                let Some(step) = step else { continue };
                if this.update(cx, |state, cx| state.advance(step, cx)).is_err() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let (installed, result) = work.await;
            drop(progress);
            let _ = this.update(cx, |state, cx| {
                state.work = Work::Idle;
                state.installed = installed;
                match result {
                    Ok(()) => state.info = state.info.take().map(|info| UpdateInfo { available: false, ..info }),
                    Err(error) if error == "cancelled" => {}
                    Err(error) => state.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn advance(&mut self, step: Step, cx: &mut Context<Self>) {
        match (step, &mut self.work) {
            (Step::Download(progress), Work::Downloading(transfer)) => {
                let report = Report {
                    phase: "downloading".into(),
                    done: progress.received,
                    total: Some(progress.total),
                };
                transfer.update(report, Instant::now());
            }
            (Step::Install, _) => self.work = Work::Installing(Instant::now()),
            _ => {}
        }
        cx.notify();
    }

    fn cancel_download(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Whether the client opened.
    fn open(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(installed) = &self.installed else {
            return false;
        };
        let opened = self.backend.open(&installed.program);
        self.error = opened.err().map(|error| format!("open|{error}"));
        cx.notify();
        self.error.is_none()
    }
}

pub(crate) fn attach(services: &DesktopServices, cx: &mut Context<Shell>) -> Entity<BattleNet> {
    #[cfg(not(all(test, feature = "ui-tests")))]
    let backend = Arc::new(services.clone());
    #[cfg(all(test, feature = "ui-tests"))]
    let backend = {
        let _ = services;
        Arc::new(tests::Offline)
    };
    let state = cx.new(|cx| BattleNet::new(backend, cx));
    cx.observe(&state, |_, _, cx| cx.notify()).detach();
    state
}
