//! What the screens remember between two views.
use super::{probe::Probe, start::Start};
use peligames_gpu_screen_recorder::{
    capture::{self, CaptureSupport},
    capture_runtime::{self, RuntimeStatus},
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

const RECORDER_AGE: Duration = Duration::from_secs(30);

#[derive(Clone, Default)]
pub(crate) struct State {
    pub(super) support: Probe<CaptureSupport>,
    pub(super) runtime: Probe<RuntimeStatus>,
    pub(super) start: Start,
    /// Game whose recorder download just ended; its next view opens the capture tab.
    downloaded: Arc<Mutex<Option<String>>>,
}

impl State {
    pub(super) fn support(&self) -> Option<Result<CaptureSupport, String>> {
        self.support.read(RECORDER_AGE, capture::support)
    }

    pub(super) fn runtime(&self) -> Option<RuntimeStatus> {
        self.runtime
            .read(RECORDER_AGE, capture_runtime::status)
            .and_then(Result::ok)
    }

    pub(super) fn recorder_changed(&self) {
        self.support.forget();
        self.runtime.forget();
    }

    pub(super) fn announce_download(&self, game: Option<String>) {
        *self.downloaded.lock().unwrap() = game;
    }

    pub(super) fn take_download(&self, game: &str) -> bool {
        let mut downloaded = self.downloaded.lock().unwrap();
        let matches = downloaded.as_deref() == Some(game);
        if matches {
            *downloaded = None;
        }
        matches
    }
}
