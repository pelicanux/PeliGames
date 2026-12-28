//! The thread that opens and closes the controllers.
#[cfg(feature = "gamepad")]
use super::reader;
use super::{
    Remote, Signal,
    state::{Input, State},
};
use std::time::Duration;

/// How long the thread takes, at most, to notice that the reading ended.
const PATIENCE: Duration = Duration::from_millis(50);

/// The library leaves a thread behind each time it is closed, until a controller is connected or
/// disconnected. After this many, the devices stay open and what they report is thrown away.
pub(super) const CLOSINGS: usize = 32;

/// Something that reports what the devices do.
pub(super) trait Source {
    /// Waits for something to happen, up to `patience`, and returns all that happened.
    fn wait(&mut self, patience: Duration) -> Vec<(usize, Input)>;
}

pub(super) type Opened = (Box<dyn Source>, State);

/// Starts the thread, which ends with the `Link`.
#[cfg(feature = "gamepad")]
pub fn spawn(remote: Remote) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("gamepad".into())
        .spawn(move || Service::new(remote, reader::open).run())
        .map(drop)
}

pub(super) struct Service<Open> {
    remote: Remote,
    open: Open,
    opened: Option<Opened>,
    /// The reading being answered.
    current: Option<u64>,
    closings: usize,
}

impl<Open: FnMut() -> Result<Opened, String>> Service<Open> {
    pub fn new(remote: Remote, open: Open) -> Self {
        Self { remote, open, opened: None, current: None, closings: 0 }
    }

    #[cfg(feature = "gamepad")]
    fn run(mut self) {
        loop {
            if self.opened.is_none() {
                let Ok(order) = self.remote.orders.recv() else { return };
                self.remote.follow(order);
            }
            self.turn();
        }
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.opened.is_some()
    }

    /// Follows the orders that arrived and reports what happened since the last time.
    pub fn turn(&mut self) {
        let wanted = self.remote.is_wanted();
        if self.remote.reading != self.current {
            self.current = self.remote.reading;
            if wanted {
                self.start();
            } else if self.closings < CLOSINGS {
                self.closings += usize::from(self.opened.take().is_some());
            }
        }
        let Some((source, state)) = &mut self.opened else { return };
        for (id, input) in source.wait(PATIENCE) {
            if matches!(input, Input::Connected(_) | Input::Disconnected) {
                self.closings = 0;
            }
            for signal in state.apply(id, input) {
                self.remote.report(signal);
            }
        }
    }

    fn start(&mut self) {
        match &mut self.opened {
            Some((_, state)) => state.restart(),
            None => match (self.open)() {
                Ok(opened) => self.opened = Some(opened),
                Err(error) => {
                    self.remote.report(Signal::Unavailable(error));
                    return;
                }
            },
        }
        if let Some((_, state)) = &self.opened {
            self.remote.report(state.controllers());
        }
    }
}
