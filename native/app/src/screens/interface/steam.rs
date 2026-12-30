//! PeliGames in the Steam library: whether it is there, putting it there and taking it out.
use crate::state::Shell;
use gpui::*;
use peligames_desktop::{
    DesktopServices,
    steam_shortcut::{Presence, Status},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// What it needs from Steam. Tests never close nor change the one of the computer.
pub(crate) trait Backend: Send + Sync {
    fn status(&self) -> Result<Status, String>;
    fn add(&self) -> Result<(), String>;
    fn remove(&self) -> Result<(), String>;
}

#[cfg_attr(all(test, feature = "ui-tests"), allow(dead_code))]
struct System {
    services: DesktopServices,
    home: PathBuf,
}

impl Backend for System {
    fn status(&self) -> Result<Status, String> {
        self.services.steam_shortcut(&self.home)
    }
    fn add(&self) -> Result<(), String> {
        self.services.add_to_steam(&self.home)
    }
    fn remove(&self) -> Result<(), String> {
        self.services.remove_from_steam(&self.home)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Change {
    Add,
    Remove,
}

pub(crate) struct SteamLibrary {
    backend: Arc<dyn Backend>,
    /// None until it is read.
    pub status: Option<Status>,
    pub changing: Option<Change>,
    pub error: Option<String>,
    work: Option<Task<()>>,
}

/// Why the last change failed.
impl EventEmitter<String> for SteamLibrary {}

impl SteamLibrary {
    pub fn new(backend: Arc<dyn Backend>) -> Self {
        Self { backend, status: None, changing: None, error: None, work: None }
    }

    /// Steam may have been opened, closed or changed since the last time.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.changing.is_none() {
            self.run(None, cx);
        }
    }

    pub fn change(&mut self, change: Change, cx: &mut Context<Self>) {
        let there = matches!(
            self.status.map(|status| status.presence),
            Some(Presence::Absent | Presence::Added | Presence::Outdated)
        );
        if self.changing.is_none() && there {
            self.run(Some(change), cx);
        }
    }

    fn run(&mut self, change: Option<Change>, cx: &mut Context<Self>) {
        self.changing = change;
        self.error = None;
        let backend = self.backend.clone();
        let work = cx.background_executor().spawn(async move {
            let changed = match change {
                Some(Change::Add) => backend.add(),
                Some(Change::Remove) => backend.remove(),
                None => Ok(()),
            };
            (changed, backend.status())
        });
        self.work = Some(cx.spawn(async move |this, cx| {
            let (changed, status) = work.await;
            let _ = this.update(cx, |this, cx| {
                this.changing = None;
                if let Err(error) = &changed {
                    cx.emit(error.clone());
                }
                this.error = changed.and(status.as_ref().map(drop).map_err(Clone::clone)).err();
                this.status = status.ok();
                cx.notify();
            });
        }));
        cx.notify();
    }
}

pub(crate) fn attach(
    services: &DesktopServices,
    home: &Path,
    cx: &mut Context<Shell>,
) -> Entity<SteamLibrary> {
    #[cfg(all(test, feature = "ui-tests"))]
    let backend = {
        let _ = (services, home);
        Arc::new(super::tests::Computer::default())
    };
    #[cfg(not(all(test, feature = "ui-tests")))]
    let backend = Arc::new(System { services: services.clone(), home: home.into() });
    connect(backend, cx)
}

pub(super) fn connect(backend: Arc<dyn Backend>, cx: &mut Context<Shell>) -> Entity<SteamLibrary> {
    let steam = cx.new(|_| SteamLibrary::new(backend));
    cx.observe(&steam, |_, _, cx| cx.notify()).detach();
    cx.subscribe(&steam, |shell, _, error: &String, cx| {
        shell.push_notice("error", Some("Steam"), error.clone(), None, cx);
    })
    .detach();
    steam
}
