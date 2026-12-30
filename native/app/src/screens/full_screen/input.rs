//! From the keyboard and the controller to what the mode understands.
use crate::widgets::focus_nav::Direction;
use gpui::{KeyDownEvent, Keystroke};
use peligames_desktop::gamepad::Button;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    Move(Direction),
    /// Goes through everything in reading order.
    Cycle {
        backwards: bool,
    },
    Confirm,
    Back,
    Favorite,
    /// Goes to the title beside the current one.
    Title {
        backwards: bool,
    },
    Menu,
    Leave,
    /// Shows or hides the letters on the screen.
    Letters,
}

impl Command {
    pub fn from_key(stroke: &Keystroke) -> Option<Self> {
        let held = &stroke.modifiers;
        if held.control || held.alt || held.platform {
            return None;
        }
        Some(match stroke.key.as_str() {
            "up" => Self::Move(Direction::Up),
            "down" => Self::Move(Direction::Down),
            "left" => Self::Move(Direction::Left),
            "right" => Self::Move(Direction::Right),
            "tab" => Self::Cycle { backwards: held.shift },
            "enter" | "space" => Self::Confirm,
            "escape" | "backspace" => Self::Back,
            "f" => Self::Favorite,
            "q" => Self::Title { backwards: true },
            "e" => Self::Title { backwards: false },
            "f2" => Self::Letters,
            "f10" => Self::Menu,
            "f11" => Self::Leave,
            _ => return None,
        })
    }

    pub fn from_button(button: Button) -> Self {
        match button {
            Button::South => Self::Confirm,
            Button::East => Self::Back,
            Button::North => Self::Favorite,
            Button::Start => Self::Menu,
            Button::LeftShoulder => Self::Title { backwards: true },
            Button::RightShoulder => Self::Title { backwards: false },
        }
    }

    /// Holding the key only repeats what moves the focus: an Enter held on a cover must not
    /// also press what the next screen puts in focus.
    fn repeats(self) -> bool {
        matches!(self, Self::Move(_) | Self::Cycle { .. })
    }
}

/// X11 repeats a held key as releases followed at once by presses, without saying so.
pub(super) const REPEAT: Duration = Duration::from_millis(40);
/// How long a key is held before it starts repeating, on common desktops.
const HOLD: Duration = Duration::from_millis(700);

#[derive(Default)]
pub(super) struct Keys {
    released: Option<(String, Instant)>,
    toggled: Option<Instant>,
}

impl Keys {
    pub fn command(&self, event: &KeyDownEvent, now: Instant) -> Option<Command> {
        let command = Command::from_key(&event.keystroke)?;
        (command.repeats() || !self.is_repeat(event, now)).then_some(command)
    }

    /// Whether F11 is still down since the last time. The window may not be told when it goes
    /// up, so only the time since then says it.
    pub fn holds_toggle(&mut self, now: Instant) -> bool {
        let last = self.toggled.replace(now);
        last.is_some_and(|last| now.saturating_duration_since(last) < HOLD)
    }

    fn is_repeat(&self, event: &KeyDownEvent, now: Instant) -> bool {
        event.is_held
            || self.released.as_ref().is_some_and(|(key, at)| {
                *key == event.keystroke.key && now.saturating_duration_since(*at) < REPEAT
            })
    }

    pub fn released(&mut self, stroke: &Keystroke, now: Instant) {
        self.released = Some((stroke.key.clone(), now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str, is_held: bool) -> KeyDownEvent {
        KeyDownEvent { keystroke: Keystroke::parse(key).unwrap(), is_held }
    }

    #[test]
    fn a_held_key_moves_the_focus_but_confirms_only_once() {
        let mut keys = Keys::default();
        let now = Instant::now();
        assert_eq!(keys.command(&press("enter", false), now), Some(Command::Confirm));
        assert_eq!(keys.command(&press("enter", true), now), None);
        let down = Some(Command::Move(Direction::Down));
        assert_eq!(keys.command(&press("down", true), now), down);

        keys.released(&press("enter", false).keystroke, now);
        assert_eq!(keys.command(&press("enter", false), now), None, "an X11 repeat");
        assert_eq!(keys.command(&press("escape", false), now), Some(Command::Back));
        let later = now + REPEAT;
        assert_eq!(keys.command(&press("enter", false), later), Some(Command::Confirm));
    }

    #[test]
    fn shortcuts_of_the_system_are_not_commands() {
        let command = |key| Command::from_key(&press(key, false).keystroke);
        assert_eq!(command("ctrl-f"), None);
        assert_eq!(command("alt-enter"), None);
        assert_eq!(command("z"), None);
        assert_eq!(command("q"), Some(Command::Title { backwards: true }));
        assert_eq!(command("shift-tab"), Some(Command::Cycle { backwards: true }));
        assert_eq!(command("f10"), Some(Command::Menu));
        assert_eq!(command("f11"), Some(Command::Leave));
    }
}
