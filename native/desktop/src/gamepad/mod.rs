//! Game controllers, read only while somebody asks for it.
//!
//! The reading happens in a thread of its own, started by `spawn`. The interface holds a `Link`
//! to it: it says when to read and receives `Report`s. A `Remote` in other hands plays the part
//! of the thread, which is how the tests work without a controller.
mod device;
#[cfg(feature = "gamepad")]
mod reader;
#[cfg(any(feature = "gamepad", test))]
mod service;
#[cfg(any(feature = "gamepad", test))]
mod state;
#[cfg(test)]
mod tests;

pub use device::Device;
#[cfg(feature = "gamepad")]
pub use service::spawn;

use serde::{Deserialize, Serialize};
use std::sync::mpsc;
use tokio::sync::mpsc as reports;

/// The buttons with an action, by position and not by the letter printed on them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Button {
    South,
    East,
    North,
    Start,
    LeftShoulder,
    RightShoulder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// How the interface draws the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ButtonStyle {
    #[default]
    Xbox,
    PlayStation,
}

impl ButtonStyle {
    pub fn other(self) -> Self {
        match self {
            Self::Xbox => Self::PlayStation,
            Self::PlayStation => Self::Xbox,
        }
    }
}

/// Where a stick is, from -1 to 1. Down and right are positive, as on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    pub x: f32,
    pub y: f32,
}

impl Stick {
    /// Leaves out what a stick reports at rest.
    const REST: f32 = 0.15;
    const ENTER: f32 = 0.55;
    const KEEP: f32 = 0.4;

    fn reach(self) -> f32 {
        self.x.hypot(self.y).min(1.)
    }

    /// How much to move on each axis, slower near the centre to be precise.
    pub fn motion(self) -> (f32, f32) {
        let reach = self.reach();
        if reach <= Self::REST {
            return (0., 0.);
        }
        let pushed = (reach - Self::REST) / (1. - Self::REST);
        let gain = pushed * pushed / self.x.hypot(self.y);
        (self.x * gain, self.y * gain)
    }

    /// The direction it is pushed to. The one it had needs less to be kept, so that a stick at
    /// the limit does not repeat the move.
    pub fn direction(self, previous: Option<Direction>) -> Option<Direction> {
        let towards = |direction| match direction {
            Direction::Up => -self.y,
            Direction::Down => self.y,
            Direction::Left => -self.x,
            Direction::Right => self.x,
        };
        let across = self.x.abs().min(self.y.abs());
        if let Some(previous) = previous
            && towards(previous) > Self::KEEP.max(across * 0.8)
        {
            return Some(previous);
        }
        [Direction::Up, Direction::Down, Direction::Left, Direction::Right]
            .into_iter()
            .find(|direction| towards(*direction) >= Self::ENTER.max(across))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sticks {
    pub left: Stick,
    pub right: Stick,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Signal {
    /// The names of the controllers being read. Always the first signal of a reading.
    Controllers(Vec<String>),
    /// The system does not let controllers be read.
    Unavailable(String),
    Press(Button),
    Release(Button),
    /// A button without an action was pressed.
    Other,
    /// What the directional pad points to.
    Pad(Option<Direction>),
    Sticks(Sticks),
}

/// A signal and the reading it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    reading: u64,
    pub signal: Signal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Order {
    Read(u64),
    Stop,
}

/// The side of the interface.
pub struct Link {
    orders: mpsc::Sender<Order>,
    reading: bool,
    count: u64,
}

impl Link {
    pub fn is_reading(&self) -> bool {
        self.reading
    }

    /// Opens the controllers or closes them. Returns whether that is a change.
    pub fn set_reading(&mut self, reading: bool) -> bool {
        if self.reading == reading {
            return false;
        }
        self.reading = reading;
        self.count += u64::from(reading);
        let order = if reading { Order::Read(self.count) } else { Order::Stop };
        // Without the thread nothing is ever reported.
        let _ = self.orders.send(order);
        true
    }

    /// The signal, unless it was on its way when the reading it belongs to ended.
    pub fn accept(&self, report: Report) -> Option<Signal> {
        (self.reading && report.reading == self.count).then_some(report.signal)
    }
}

/// The side of the thread.
pub struct Remote {
    orders: mpsc::Receiver<Order>,
    reports: reports::UnboundedSender<Report>,
    reading: Option<u64>,
}

impl Remote {
    /// Takes the orders that arrived. Returns whether the controllers are wanted now.
    pub fn is_wanted(&mut self) -> bool {
        while let Ok(order) = self.orders.try_recv() {
            self.follow(order);
        }
        self.reading.is_some()
    }

    fn follow(&mut self, order: Order) {
        self.reading = match order {
            Order::Read(reading) => Some(reading),
            Order::Stop => None,
        };
    }

    pub fn report(&self, signal: Signal) {
        if let Some(reading) = self.reading {
            let _ = self.reports.send(Report { reading, signal });
        }
    }
}

pub type Reports = reports::UnboundedReceiver<Report>;

pub fn link() -> (Link, Reports, Remote) {
    let (orders, received) = mpsc::channel();
    let (sender, reports) = reports::unbounded_channel();
    let link = Link { orders, reading: false, count: 0 };
    (link, reports, Remote { orders: received, reports: sender, reading: None })
}
