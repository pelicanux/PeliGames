//! From what the devices report to what the interface receives.
use super::{Button, Device, Direction, Signal, Stick, Sticks};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    LeftX,
    LeftY,
    RightX,
    RightY,
}

/// What happened to the device with that number.
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Connected(Device),
    Disconnected,
    /// Any button, known by its code. Those with an action also say which one.
    Button { code: u32, action: Option<Button>, down: bool },
    Pad { direction: Direction, down: bool },
    Axis { axis: Axis, value: f32 },
}

/// Whether `device` is read, given everything connected. Opened by Steam, the launcher receives
/// each press from the virtual controller and maybe also from the real one: only one can count.
fn is_read(device: &Device, all: &[&Device], from_steam: bool) -> bool {
    let virtual_one = from_steam
        && all.iter().any(|other| other.is_controller() && other.is_steam_virtual());
    device.is_controller() && device.is_steam_virtual() == virtual_one
}

/// Below this a stick counts as released.
const RELEASED: f32 = 0.35;

#[derive(Default)]
struct Pad {
    device: Device,
    held: BTreeSet<u32>,
    pointed: Vec<Direction>,
    axes: [f32; 4],
    /// The axes seen released. A stick already pushed when the reading starts is not a command.
    trusted: [bool; 4],
}

impl Pad {
    fn sticks(&self) -> Sticks {
        let axis = |axis: Axis| {
            let index = axis as usize;
            if self.trusted[index] { self.axes[index] } else { 0. }
        };
        Sticks {
            left: Stick { x: axis(Axis::LeftX), y: axis(Axis::LeftY) },
            right: Stick { x: axis(Axis::RightX), y: axis(Axis::RightY) },
        }
    }

    fn is_released(&self) -> bool {
        self.held.is_empty()
            && self.pointed.is_empty()
            && self.axes.iter().all(|value| value.abs() < RELEASED)
    }
}

pub struct State {
    from_steam: bool,
    pads: BTreeMap<usize, Pad>,
    /// Something was held when the reading came back: nothing is a command until all is released.
    waiting: bool,
    pressed: BTreeSet<(usize, Button)>,
    pointed: Option<Direction>,
    sticks: Sticks,
}

impl State {
    /// A button already held in a device just opened needs no care: the system only tells its
    /// release, which is not a command.
    pub fn new(from_steam: bool, devices: Vec<(usize, Device)>) -> Self {
        let pad = |device| Pad { device, ..Default::default() };
        Self {
            from_steam,
            pads: devices.into_iter().map(|(id, device)| (id, pad(device))).collect(),
            waiting: false,
            pressed: Default::default(),
            pointed: None,
            sticks: Default::default(),
        }
    }

    /// The names of the controllers being read.
    pub fn controllers(&self) -> Signal {
        let read = self.pads.iter().filter(|(id, _)| self.reads(**id));
        Signal::Controllers(read.map(|(_, pad)| pad.device.name.clone()).collect())
    }

    /// Starts over, as if nothing had been pressed.
    pub fn restart(&mut self) {
        let released = self.read_pads().all(Pad::is_released);
        self.waiting = !released;
        self.pressed.clear();
        self.pointed = None;
        self.sticks = Default::default();
    }

    pub fn apply(&mut self, id: usize, input: Input) -> Vec<Signal> {
        let mut signals = vec![];
        match input {
            Input::Connected(device) => {
                self.pads.insert(id, Pad { device, ..Default::default() });
                self.drop_unread(&mut signals);
                signals.push(self.controllers());
            }
            Input::Disconnected => {
                self.pads.remove(&id);
                self.drop_unread(&mut signals);
                signals.push(self.controllers());
            }
            Input::Button { code, action, down } => {
                let Some(pad) = self.pads.get_mut(&id) else { return signals };
                if down {
                    pad.held.insert(code);
                } else {
                    pad.held.remove(&code);
                }
                if let Some(button) = action {
                    if !down {
                        if self.pressed.remove(&(id, button)) {
                            signals.push(Signal::Release(button));
                        }
                    } else if !self.waiting && self.reads(id) && self.pressed.insert((id, button)) {
                        signals.push(Signal::Press(button));
                    }
                } else if down && !self.waiting && self.reads(id) {
                    signals.push(Signal::Other);
                }
            }
            Input::Pad { direction, down } => {
                let Some(pad) = self.pads.get_mut(&id) else { return signals };
                pad.pointed.retain(|held| *held != direction);
                if down {
                    pad.pointed.push(direction);
                }
            }
            Input::Axis { axis, value } => {
                let Some(pad) = self.pads.get_mut(&id) else { return signals };
                pad.axes[axis as usize] = value;
                pad.trusted[axis as usize] |= value.abs() < RELEASED;
            }
        }
        self.settle(&mut signals);
        signals
    }

    fn reads(&self, id: usize) -> bool {
        let all: Vec<_> = self.pads.values().map(|pad| &pad.device).collect();
        self.pads.get(&id).is_some_and(|pad| is_read(&pad.device, &all, self.from_steam))
    }

    fn read_pads(&self) -> impl Iterator<Item = &Pad> {
        self.pads.iter().filter(|(id, _)| self.reads(**id)).map(|(_, pad)| pad)
    }

    /// Releases what was pressed in devices that are no longer read.
    fn drop_unread(&mut self, signals: &mut Vec<Signal>) {
        let pressed = std::mem::take(&mut self.pressed);
        for (id, button) in pressed {
            if self.reads(id) {
                self.pressed.insert((id, button));
            } else {
                signals.push(Signal::Release(button));
            }
        }
    }

    /// Says where the pad and the sticks point now, when it changed.
    fn settle(&mut self, signals: &mut Vec<Signal>) {
        if self.waiting {
            let released = self.read_pads().all(Pad::is_released);
            self.waiting = !released;
            return;
        }
        let pointed = self.read_pads().find_map(|pad| pad.pointed.last().copied());
        if pointed != self.pointed {
            self.pointed = pointed;
            signals.push(Signal::Pad(pointed));
        }
        let farthest = |a: Stick, b: Stick| if b.reach() > a.reach() { b } else { a };
        let sticks = self.read_pads().map(Pad::sticks).fold(Sticks::default(), |all, one| Sticks {
            left: farthest(all.left, one.left),
            right: farthest(all.right, one.right),
        });
        if sticks != self.sticks {
            self.sticks = sticks;
            signals.push(Signal::Sticks(sticks));
        }
    }
}
