//! What the interface remembers for each game between two requests, never written to disk.
use peligames_mako::{flatpak, Settings};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialog {
    Reset,
    Flatpak,
}

#[derive(Clone, Default)]
pub(super) struct Draft {
    /// Settings that wait for the Lossless.dll, or for the launcher to reach it, to be saved.
    pub pending: Option<Settings>,
    /// Last answer about the game's Flatpak launcher.
    pub flatpak: Option<flatpak::Status>,
    pub dialog: Option<Dialog>,
    jump: Option<&'static str>,
}

impl Draft {
    /// The last check found something missing in the Flatpak launcher.
    pub fn unprepared(&self) -> bool {
        let status = self.flatpak.as_ref();
        status.is_some_and(|status| status.missing.is_some())
    }
}

#[derive(Clone, Default)]
pub(crate) struct Drafts(Arc<Mutex<BTreeMap<String, Draft>>>);

impl Drafts {
    fn all(&self) -> MutexGuard<'_, BTreeMap<String, Draft>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn read(&self, game: &str) -> Draft {
        self.all().get(game).cloned().unwrap_or_default()
    }

    pub(super) fn update(&self, game: &str, change: impl FnOnce(&mut Draft)) {
        change(self.all().entry(game.into()).or_default());
    }

    /// Opens this tab in the next view, once.
    pub(super) fn jump(&self, game: &str, tab: &'static str) {
        self.update(game, |draft| draft.jump = Some(tab));
    }

    pub(super) fn take_jump(&self, game: &str) -> Option<&'static str> {
        self.all().get_mut(game)?.jump.take()
    }
}
