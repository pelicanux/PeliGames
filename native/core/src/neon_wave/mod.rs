//! Levels of the default audio output for the background of the Neon Wave theme.
//! Nothing is recorded and the microphone is never opened.
mod bands;
mod monitor;
mod response;

use response::Response;
use std::{
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

/// Levels older than this mean that the sound stopped.
const STALE: Duration = Duration::from_millis(350);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Connecting,
    Listening,
    Unavailable(String),
}

/// Listens on its own thread until dropped.
pub struct Session(Arc<Shared>);

struct Shared {
    cancel: AtomicBool,
    state: Mutex<State>,
}

struct State {
    status: Status,
    levels: [f32; 3],
    received: Instant,
}

impl Shared {
    fn new() -> Self {
        Self {
            cancel: AtomicBool::new(false),
            state: Mutex::new(State {
                status: Status::Connecting,
                levels: [0.; 3],
                received: Instant::now(),
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Session {
    pub fn start() -> Self {
        let shared = Arc::new(Shared::new());
        let worker = shared.clone();
        let spawned = std::thread::Builder::new()
            .name("neon-wave-audio".into())
            .spawn(move || {
                let mut response = Response::default();
                let result = monitor::monitor(&worker.cancel, |levels| {
                    let now = Instant::now();
                    let levels = response.update(levels, now);
                    let mut state = worker.state();
                    state.status = Status::Listening;
                    state.levels = levels;
                    state.received = now;
                });
                if let Err(error) = result {
                    worker.state().status = Status::Unavailable(error);
                }
            });
        if let Err(error) = spawned {
            shared.state().status = Status::Unavailable(error.to_string());
        }
        Self(shared)
    }

    pub fn status(&self) -> Status {
        self.0.state().status.clone()
    }

    /// Bass, mid and treble, from 0 to 1.
    pub fn levels(&self) -> [f32; 3] {
        let state = self.0.state();
        if state.received.elapsed() > STALE {
            [0.; 3]
        } else {
            state.levels
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.0.cancel.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_disappear_when_the_sound_stops() {
        let session = Session(Arc::new(Shared::new()));
        session.0.state().levels = [0.5; 3];
        assert_eq!(session.levels(), [0.5; 3]);
        session.0.state().received = Instant::now() - STALE * 2;
        assert_eq!(session.levels(), [0.; 3]);
    }

    #[test]
    fn dropping_the_session_stops_the_worker() {
        let shared = Arc::new(Shared::new());
        drop(Session(shared.clone()));
        assert!(shared.cancel.load(Ordering::Acquire));
    }
}
