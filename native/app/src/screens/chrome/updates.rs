//! Update of the launcher itself: useLauncherUpdate.ts, LauncherUpdateIndicator.tsx and
//! AppUpdateModal.tsx. `Updater` owns the state and the tasks; the window only shows them.
mod dialog;
mod notes;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;

use crate::{i18n::Translations, state::Shell, widgets::scrollbar::ScrollbarState};
use gpui::{AppContext, Context, Entity, EventEmitter, Window};
use peligames_desktop::{
    DesktopServices,
    launcher_updates::{Downloaded, Progress, UpdateInfo},
};
use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Keeps the answer to a click visible even when GitHub responds before the first frames.
const FEEDBACK: Duration = Duration::from_secs(3);
const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);

/// What the update needs from the system. Tests never reach the network nor an installer.
trait Backend: Send + Sync {
    fn recent(&self) -> Option<UpdateInfo>;
    fn check(&self) -> Result<UpdateInfo, String>;
    fn download(
        &self,
        id: u64,
        cancel: &AtomicBool,
        emit: &(dyn Fn(Progress) + Sync),
    ) -> Result<Downloaded, String>;
    fn install(&self, package: &Downloaded) -> Result<(), String>;
}

impl Backend for DesktopServices {
    fn recent(&self) -> Option<UpdateInfo> {
        self.recent_launcher_update()
    }
    fn check(&self) -> Result<UpdateInfo, String> {
        self.check_launcher_update()
    }
    fn download(
        &self,
        id: u64,
        cancel: &AtomicBool,
        emit: &(dyn Fn(Progress) + Sync),
    ) -> Result<Downloaded, String> {
        self.download_launcher_update(id, cancel, emit)
    }
    fn install(&self, package: &Downloaded) -> Result<(), String> {
        self.install_launcher_update(package)
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Operation {
    #[default]
    Idle,
    Checking,
    Downloading(Progress),
    Installing,
}

/// What the title bar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    NotChecked,
    Checking,
    Available,
    Current,
    Failed,
}

pub(crate) enum Event {
    /// GitHub answered, now or earlier today.
    Checked,
    /// The new version is starting and waits for this one to close.
    Replaced,
}

pub(crate) struct Updater {
    backend: Arc<dyn Backend>,
    info: Option<UpdateInfo>,
    operation: Operation,
    check_failed: bool,
    error: Option<String>,
    downloaded: Option<Downloaded>,
    confirming: bool,
    cancel: Arc<AtomicBool>,
    /// Whether the pointer is over the button that shows the download.
    stopping: bool,
    notes_scroll: ScrollbarState,
}
impl EventEmitter<Event> for Updater {}
impl Drop for Updater {
    fn drop(&mut self) {
        self.cancel_download();
    }
}

impl Updater {
    fn new(backend: Arc<dyn Backend>) -> Self {
        Self {
            backend,
            info: None,
            operation: Operation::Idle,
            check_failed: false,
            error: None,
            downloaded: None,
            confirming: false,
            cancel: Default::default(),
            stopping: false,
            notes_scroll: ScrollbarState::always_visible(),
        }
    }

    /// At most one automatic request a day; reopening reuses the last answer.
    pub(crate) fn start(&mut self, cx: &mut Context<Self>) {
        self.info = self.backend.recent();
        if self.info.is_some() {
            cx.emit(Event::Checked);
            cx.notify();
        } else if !cfg!(feature = "ui-tests") {
            self.check(false, cx);
        }
    }

    pub(crate) fn check(&mut self, requested: bool, cx: &mut Context<Self>) {
        if self.operation != Operation::Idle {
            return;
        }
        self.operation = Operation::Checking;
        self.check_failed = false;
        self.error = None;
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let started = Instant::now();
            let result = cx
                .background_executor()
                .spawn(async move { backend.check() })
                .await;
            if requested {
                cx.background_executor()
                    .timer(FEEDBACK.saturating_sub(started.elapsed()))
                    .await;
            }
            let _ = this.update(cx, |updater, cx| {
                updater.operation = Operation::Idle;
                match result {
                    Ok(info) => {
                        updater.info = Some(info);
                        updater.downloaded = None;
                        cx.emit(Event::Checked);
                    }
                    Err(error) => {
                        updater.check_failed = true;
                        updater.error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn download(&mut self, cx: &mut Context<Self>) {
        let Some(package) = self.offer().and_then(UpdateInfo::package) else {
            return;
        };
        if self.operation != Operation::Idle {
            return;
        }
        let id = package.id;
        self.operation = Operation::Downloading(Progress {
            total: package.size,
            ..Progress::default()
        });
        self.error = None;
        self.downloaded = None;
        self.cancel = Default::default();
        self.stopping = false;
        let (backend, cancel) = (self.backend.clone(), self.cancel.clone());
        let latest = Arc::new(Mutex::new(None));
        let sent = latest.clone();
        let work = cx.background_executor().spawn(async move {
            backend.download(id, &cancel, &|progress| {
                *sent.lock().unwrap_or_else(PoisonError::into_inner) = Some(progress);
            })
        });
        let progress = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(PROGRESS_INTERVAL).await;
                let step = latest.lock().unwrap_or_else(PoisonError::into_inner).take();
                let Some(step) = step else { continue };
                let shown = this.update(cx, |updater, cx| {
                    updater.operation = Operation::Downloading(step);
                    cx.notify();
                });
                if shown.is_err() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            drop(progress);
            let _ = this.update(cx, |updater, cx| {
                updater.operation = Operation::Idle;
                match result {
                    Ok(package) => updater.downloaded = Some(package),
                    Err(error) if error == "cancelled" => {}
                    Err(error) => updater.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn cancel_download(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// The thumb of the notes follows the mouse, which may be anywhere over the dialog.
    pub(super) fn drag_notes(&self, mouse_y: f32, cx: &mut Context<Self>) {
        if self.notes_scroll.is_dragging() {
            self.notes_scroll.drag_to(mouse_y);
            cx.notify();
        }
    }

    pub(super) fn release_notes(&self) {
        self.notes_scroll.end_thumb_drag();
    }

    fn install(&mut self, cx: &mut Context<Self>) {
        let Some(package) = self.downloaded.clone() else {
            return;
        };
        if self.operation != Operation::Idle {
            return;
        }
        self.confirming = false;
        self.operation = Operation::Installing;
        self.error = None;
        let backend = self.backend.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { backend.install(&package) })
                .await;
            let _ = this.update(cx, |updater, cx| {
                match result {
                    // Stays busy until the window closes.
                    Ok(()) => cx.emit(Event::Replaced),
                    Err(error) => {
                        updater.operation = Operation::Idle;
                        updater.error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The answer, when it brings a newer version.
    fn offer(&self) -> Option<&UpdateInfo> {
        self.info.as_ref().filter(|info| info.available)
    }

    pub(crate) fn available(&self) -> bool {
        self.status() == Status::Available
    }

    pub(crate) fn checking(&self) -> bool {
        self.operation == Operation::Checking
    }

    pub(crate) fn downloading(&self) -> Option<Progress> {
        match self.operation {
            Operation::Downloading(progress) => Some(progress),
            _ => None,
        }
    }

    pub(crate) fn busy(&self) -> bool {
        self.operation != Operation::Idle
    }

    fn status(&self) -> Status {
        match &self.info {
            _ if self.checking() => Status::Checking,
            _ if self.check_failed => Status::Failed,
            Some(info) if info.available => Status::Available,
            Some(_) => Status::Current,
            None => Status::NotChecked,
        }
    }

    /// Tooltip of the title bar button.
    pub(crate) fn tip(&self, i18n: &Translations, language: &str) -> String {
        let text = |key| i18n.section("launcherUpdate", key);
        if let Some(progress) = self.downloading() {
            return format!(
                "{} {}% · {}",
                text("downloading"),
                progress.percent,
                speed(progress.bytes_per_second, language)
            );
        }
        text(match self.status() {
            Status::NotChecked => "notChecked",
            Status::Checking => "checking",
            Status::Available => "updateNotification",
            Status::Current => "noneAvailable",
            Status::Failed => "checkFailed",
        })
    }
}

pub(crate) fn speed(bytes_per_second: f64, language: &str) -> String {
    let speed = if bytes_per_second.is_finite() {
        bytes_per_second.max(0.)
    } else {
        0.
    };
    let units = ["B/s", "KB/s", "MB/s", "GB/s"];
    let unit = ((speed.max(1.).log10() / 3.) as usize).min(3);
    let value = speed / 1000_f64.powi(unit as i32);
    let mut number = if unit == 0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    };
    if let Some(whole) = number.strip_suffix(".0") {
        number.truncate(whole.len());
    }
    if language.starts_with("pt") {
        number = number.replace('.', ",");
    }
    format!("{number} {}", units[unit])
}

pub(crate) fn attach(
    services: &DesktopServices,
    window: &mut Window,
    cx: &mut Context<Shell>,
) -> Entity<Updater> {
    #[cfg(not(all(test, feature = "ui-tests")))]
    let backend = Arc::new(services.clone());
    #[cfg(all(test, feature = "ui-tests"))]
    let backend = {
        let _ = services;
        Arc::new(tests::Offline)
    };
    let updater = cx.new(|_| Updater::new(backend));
    cx.observe(&updater, |_, _, cx| cx.notify()).detach();
    cx.subscribe_in(
        &updater,
        window,
        |shell, updater, event, window, cx| match event {
            Event::Checked => {
                let version = updater
                    .read(cx)
                    .offer()
                    .and_then(|info| info.latest.clone());
                shell.notify_component_update("launcher", version.as_deref(), cx);
            }
            Event::Replaced => window.remove_window(),
        },
    )
    .detach();
    updater
}
