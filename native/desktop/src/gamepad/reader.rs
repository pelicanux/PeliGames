//! The controllers of the system. Only this file knows the library that reads them.
use super::{
    Button, Device, Direction,
    service::{Opened, Source},
    state::{Axis, Input, State},
};
use gilrs::{EventType, GamepadId, Gilrs, GilrsBuilder, MappingSource};
use std::time::{Duration, Instant};

/// Drivers of these makers say correctly which button is at the top. The others follow the names
/// X and Y, which the system crosses with left and top.
const NAMED_BY_POSITION: [u16; 2] = [0x054c, 0x057e];

pub(super) fn open() -> Result<Opened, String> {
    let gilrs = GilrsBuilder::new()
        .with_force_feedback(false)
        .build()
        .map_err(|error| error.to_string())?;
    let devices = gilrs.gamepads().map(|(id, _)| (id.into(), device(&gilrs, id))).collect();
    // Set by Steam in everything it starts.
    let from_steam =
        ["SteamGameId", "SteamAppId"].iter().any(|name| std::env::var_os(name).is_some());
    Ok((Box::new(Reader { gilrs }), State::new(from_steam, devices)))
}

struct Reader {
    gilrs: Gilrs,
}

impl Source for Reader {
    fn wait(&mut self, patience: Duration) -> Vec<(usize, Input)> {
        let started = Instant::now();
        let Some(first) = self.gilrs.next_event_blocking(Some(patience)) else {
            // A device being removed wakes the wait up at once until the system says it is gone.
            if started.elapsed() < Duration::from_millis(1) {
                std::thread::sleep(Duration::from_millis(5));
            }
            return vec![];
        };
        let mut inputs = vec![];
        let mut next = Some(first);
        while let Some(event) = next {
            let id = event.id;
            inputs.extend(self.translate(id, event.event).into_iter().map(|input| (id.into(), input)));
            // Enough for a stick at full rate; the rest waits for the next turn.
            next = if inputs.len() < 64 { self.gilrs.next_event() } else { None };
        }
        inputs
    }
}

impl Reader {
    fn translate(&self, id: GamepadId, event: EventType) -> Vec<Input> {
        match event {
            EventType::Connected => vec![Input::Connected(device(&self.gilrs, id))],
            EventType::Disconnected => vec![Input::Disconnected],
            EventType::ButtonPressed(button, code) => {
                self.button(id, button, code.into_u32(), true)
            }
            EventType::ButtonReleased(button, code) => {
                self.button(id, button, code.into_u32(), false)
            }
            EventType::AxisChanged(axis, value, _) => translate_axis(axis, value),
            _ => vec![],
        }
    }

    fn button(&self, id: GamepadId, button: gilrs::Button, code: u32, down: bool) -> Vec<Input> {
        let gamepad = self.gilrs.gamepad(id);
        let crossed = gamepad.mapping_source() == MappingSource::Driver
            && !gamepad.vendor_id().is_some_and(|vendor| NAMED_BY_POSITION.contains(&vendor));
        translate_button(button, code, down, crossed)
    }
}

pub(super) fn translate_button(
    button: gilrs::Button,
    code: u32,
    down: bool,
    crossed: bool,
) -> Vec<Input> {
    use gilrs::Button as B;
    let pad = |direction| vec![Input::Pad { direction, down }];
    let top = if crossed { B::West } else { B::North };
    let action = match button {
        B::DPadUp => return pad(Direction::Up),
        B::DPadDown => return pad(Direction::Down),
        B::DPadLeft => return pad(Direction::Left),
        B::DPadRight => return pad(Direction::Right),
        // Belongs to Steam and to the system.
        B::Mode => return vec![],
        B::South => Some(Button::South),
        B::East => Some(Button::East),
        B::Start => Some(Button::Start),
        // The library calls the shoulders triggers, and the triggers second ones.
        B::LeftTrigger => Some(Button::LeftShoulder),
        B::RightTrigger => Some(Button::RightShoulder),
        button if button == top => Some(Button::North),
        _ => None,
    };
    vec![Input::Button { code, action, down }]
}

pub(super) fn translate_axis(axis: gilrs::Axis, value: f32) -> Vec<Input> {
    use gilrs::Axis as A;
    // The library counts up as positive.
    let (axis, value) = match axis {
        A::LeftStickX => (Axis::LeftX, value),
        A::LeftStickY => (Axis::LeftY, -value),
        A::RightStickX => (Axis::RightX, value),
        A::RightStickY => (Axis::RightY, -value),
        // Most directional pads are a pair of axes. The library turns them into buttons, except
        // when the description it has of the controller is incomplete.
        A::DPadX => return pad_axis(Direction::Left, Direction::Right, value),
        A::DPadY => return pad_axis(Direction::Down, Direction::Up, value),
        _ => return vec![],
    };
    vec![Input::Axis { axis, value }]
}

fn pad_axis(negative: Direction, positive: Direction, value: f32) -> Vec<Input> {
    vec![
        Input::Pad { direction: negative, down: value < -0.5 },
        Input::Pad { direction: positive, down: value > 0.5 },
    ]
}

fn device(gilrs: &Gilrs, id: GamepadId) -> Device {
    use gilrs::{Axis as A, Button as B};
    let gamepad = gilrs.gamepad(id);
    let axis = |axis| gamepad.axis_code(axis).is_some();
    let button = |button| gamepad.button_code(button).is_some();
    Device {
        name: gamepad.name().trim().to_owned(),
        vendor: gamepad.vendor_id().unwrap_or_default(),
        product: gamepad.product_id().unwrap_or_default(),
        confirms: button(B::South),
        points: (axis(A::LeftStickX) && axis(A::LeftStickY))
            || (axis(A::DPadX) && axis(A::DPadY))
            || (button(B::DPadUp) && button(B::DPadDown)),
    }
}
