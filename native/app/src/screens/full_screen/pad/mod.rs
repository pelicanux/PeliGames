//! The controller in the mode. It does what the keyboard does: the same commands over the screens
//! of the mode, the same keys over a screen of the window. There it also moves a pointer.
mod glyph;
mod pointer;
pub(super) use glyph::Glyph;

use super::{Event, FullScreen, input::Command, page_field::Pressed};
use crate::{state::Shell, widgets::focus_nav::Direction};
use gpui::*;
use peligames_desktop::gamepad::{
    self, Button, ButtonStyle, Link, Remote, Reports, Signal, Sticks,
};
use pointer::Pointer;
use std::time::Duration;

/// How long a direction is held before it repeats, and the pause between repetitions.
const HOLD: Duration = Duration::from_millis(400);
const REPEAT: Duration = Duration::from_millis(90);

pub(super) struct Pad {
    link: Link,
    /// Plays the part of the thread in the tests.
    #[cfg(test)]
    pub remote: Remote,
    /// The controllers of the last reading.
    known: Vec<String>,
    unavailable: bool,
    /// The last thing used was the controller, and not the keyboard or the mouse.
    pub in_use: bool,
    pub style: ButtonStyle,
    /// The event being handled was sent from here.
    sending: bool,
    directional: Option<gamepad::Direction>,
    stick: Option<gamepad::Direction>,
    sticks: Sticks,
    repeat: Option<Task<()>>,
    /// The key held down over a screen of the window by the button that confirms.
    key_down: bool,
    /// What the button that confirms pressed over a screen of the window.
    press: Option<Pressed>,
    /// The same once it was released, until the next frame sees what it did.
    pub pressed: Option<Pressed>,
    pub pointer: Pointer,
    mouse: Option<Point<Pixels>>,
}

impl Pad {
    pub fn new() -> (Self, Reports) {
        let (link, reports, remote) = gamepad::link();
        #[cfg(not(test))]
        start(remote);
        let pad = Self {
            link,
            #[cfg(test)]
            remote,
            known: vec![],
            unavailable: false,
            in_use: false,
            style: Default::default(),
            sending: false,
            directional: None,
            stick: None,
            sticks: Default::default(),
            repeat: None,
            key_down: false,
            press: None,
            pressed: None,
            pointer: Default::default(),
            mouse: None,
        };
        (pad, reports)
    }

    /// Where the right stick leans the cover in focus to.
    pub fn lean(&self) -> Option<(f32, f32)> {
        Some(self.sticks.right.motion()).filter(|lean| *lean != (0., 0.))
    }

    /// What the options say about what is connected.
    pub fn recognized(&self) -> Option<String> {
        (!self.known.is_empty()).then(|| self.known.join(", "))
    }
}

#[cfg(not(test))]
fn start(remote: Remote) {
    if let Err(error) = gamepad::spawn(remote) {
        eprintln!("gamepad: {error}");
    }
}

/// Hears the controller for as long as the launcher is open.
pub(super) fn attach(
    screen: &Entity<FullScreen>,
    mut reports: Reports,
    window: &mut Window,
    cx: &mut Context<Shell>,
) {
    screen.update(cx, |_, cx| {
        cx.spawn_in(window, async move |this, cx| {
            while let Some(report) = reports.recv().await {
                let heard = this.update_in(cx, |screen, window, cx| {
                    if let Some(signal) = screen.pad.link.accept(report) {
                        screen.hear(signal, window, cx);
                    }
                });
                if heard.is_err() {
                    break;
                }
            }
        })
        .detach();
    });
    cx.observe_window_activation(window, |shell, window, cx| shell.settle_controller(window, cx))
        .detach();
}

impl Shell {
    /// The controller belongs to the game while one is open, and to the other programs while the
    /// launcher is not in front.
    pub(super) fn settle_controller(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let playing =
            self.library_execution.statuses.iter().any(|status| status.state == "running");
        let style = self.preferences.button_style;
        self.full_screen.update(cx, |screen, cx| {
            let reading = screen.active && window.is_window_active() && !playing;
            screen.pad.style = style;
            if !window.is_window_active() {
                screen.cancel_press(cx);
            }
            if screen.pad.link.set_reading(reading) && !reading {
                screen.let_go(window, cx);
            }
        });
    }
}

impl FullScreen {
    /// Whether the controller goes around a screen of the window, and not one of the mode.
    pub(super) fn over_page(&self) -> bool {
        self.visiting && self.menu.is_none() && self.search.letters.is_none()
    }

    fn hear(&mut self, signal: Signal, window: &mut Window, cx: &mut Context<Self>) {
        let pressed = matches!(signal, Signal::Press(_) | Signal::Other | Signal::Pad(Some(_)));
        if pressed && self.skip_opening(cx) {
            self.pad.in_use = true;
            return;
        }
        match signal {
            Signal::Controllers(names) => self.controllers_changed(names, cx),
            Signal::Unavailable(error) => {
                if !std::mem::replace(&mut self.pad.unavailable, true) {
                    cx.emit(Event::ControllerFailed(error));
                }
            }
            Signal::Press(button) => {
                self.pad.in_use = true;
                self.press_button(button, window, cx);
            }
            Signal::Release(Button::South) => {
                self.release_game(cx);
                self.release(window, cx);
            }
            Signal::Release(_) | Signal::Other => {}
            Signal::Pad(direction) => {
                self.pad.in_use |= direction.is_some();
                self.pad.directional = direction;
                self.steer(window, cx);
            }
            Signal::Sticks(sticks) => {
                let before = self.pad.stick;
                self.pad.sticks = sticks;
                self.pad.stick = sticks.left.direction(before);
                if self.over_page() {
                    self.drive_pointer(window, cx);
                } else {
                    self.pad.in_use |= self.pad.stick.is_some() || self.pad.lean().is_some();
                    if self.pad.stick != before {
                        self.steer(window, cx);
                    }
                }
            }
        }
        cx.notify();
    }

    fn controllers_changed(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        let before = std::mem::replace(&mut self.pad.known, names);
        let missing = |from: &[String], others: &[String]| {
            let mut others = others.to_vec();
            from.iter()
                .find(|name| match others.iter().position(|other| other == *name) {
                    Some(index) => {
                        others.remove(index);
                        false
                    }
                    None => true,
                })
                .cloned()
        };
        if let Some(name) = missing(&self.pad.known, &before) {
            let text = self.text("controller_connected", cx).replace("{name}", &name);
            cx.emit(Event::Say(text));
        } else if missing(&before, &self.pad.known).is_some() {
            cx.emit(Event::Say(self.text("controller_disconnected", cx)));
        }
        if self.pad.known.is_empty() {
            self.pad.in_use = false;
            self.pad.pointer.hide();
        }
    }

    fn press_button(&mut self, button: Button, window: &mut Window, cx: &mut Context<Self>) {
        if !self.over_page() {
            match Command::from_button(button) {
                Command::Confirm if !self.search.typing => self.press_confirm(cx),
                command => self.command(command, cx),
            }
            return;
        }
        if button == Button::South {
            self.pad.press = Some(self.pressed_now(window, cx));
        }
        match button {
            Button::South if self.pad.pointer.is_shown() => self.pointer_down(window, cx),
            // Nothing is in focus to be confirmed: the pointer is what reaches this screen.
            Button::South if window.focused(cx).is_none_or(|focus| focus == self.page_focus) => {
                self.show_pointer(window, cx);
            }
            Button::South if self.answer_field(window, cx) => self.pad.press = None,
            Button::South => {
                self.pad.key_down = true;
                self.send_key("enter", true, false, window, cx);
            }
            Button::East => {
                self.release(window, cx);
                self.send_key("escape", true, false, window, cx);
                self.send_key("escape", false, false, window, cx);
            }
            Button::Start => {
                self.pad.pointer.hide();
                self.run(Command::Menu, cx);
            }
            Button::North => drop(self.write_on_page(window, cx)),
            Button::LeftShoulder | Button::RightShoulder => {}
        }
    }

    /// Lets go of what the button that confirms holds down.
    fn release(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pointer_up(window, cx);
        self.pad.pressed = self.pad.press.take();
        if std::mem::take(&mut self.pad.key_down) {
            self.send_key("enter", false, false, window, cx);
        }
    }

    fn let_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.release(window, cx);
        let pad = &mut self.pad;
        (pad.directional, pad.stick, pad.repeat) = (None, None, None);
        pad.sticks = Default::default();
        pad.pointer.hide();
        cx.notify();
    }

    /// Where the controller points to. Over a screen of the window the stick is the pointer.
    fn heading(&self) -> Option<gamepad::Direction> {
        self.pad.directional.or(self.pad.stick.filter(|_| !self.over_page()))
    }

    /// Follows the direction that changed, and repeats it while it is held.
    fn steer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pad.repeat = None;
        if !self.go(false, window, cx) {
            return;
        }
        self.pad.repeat = Some(cx.spawn_in(window, async move |this, cx| {
            let mut pause = HOLD;
            loop {
                cx.background_executor().timer(pause).await;
                pause = REPEAT;
                if !this.update_in(cx, |s, window, cx| s.go(true, window, cx)).unwrap_or(false) {
                    break;
                }
            }
        }));
    }

    /// Goes one step to where the controller points. Returns whether it points anywhere.
    fn go(&mut self, repeated: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(direction) = self.heading() else {
            return false;
        };
        if self.over_page() {
            self.pad.pointer.hide();
            let key = match direction {
                gamepad::Direction::Up => "up",
                gamepad::Direction::Down => "down",
                gamepad::Direction::Left => "left",
                gamepad::Direction::Right => "right",
            };
            self.send_key(key, true, repeated, window, cx);
            self.send_key(key, false, false, window, cx);
        } else {
            self.command(Command::Move(direction.into()), cx);
        }
        true
    }

    fn send_key(
        &self,
        key: &str,
        down: bool,
        is_held: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = Keystroke { key: key.into(), ..Default::default() };
        let event = if down {
            PlatformInput::KeyDown(KeyDownEvent { keystroke, is_held })
        } else {
            PlatformInput::KeyUp(KeyUpEvent { keystroke })
        };
        send(&cx.entity(), window, cx, move |window, cx| {
            window.dispatch_event(event, cx);
        });
    }

    /// A key arrived at the window.
    pub(super) fn key_used(&mut self, cx: &mut Context<Self>) {
        if !self.pad.sending {
            // The field already has the keyboard of the person.
            self.search.leave_page();
            self.controller_left_for_others(cx);
        }
    }

    /// The system repeats the position of a mouse that did not move when the window changes.
    fn mouse_used(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.pad.sending
            && self.pad.mouse.replace(position).is_some_and(|before| before != position)
        {
            self.controller_left_for_others(cx);
        }
    }

    fn controller_left_for_others(&mut self, cx: &mut Context<Self>) {
        if self.pad.in_use {
            self.pad.in_use = false;
            self.pad.pointer.hide();
            cx.notify();
        }
    }
}

/// Sends something to the window as soon as nothing is being changed, marked as not coming from
/// the keyboard or the mouse of the person.
pub(super) fn send(
    screen: &Entity<FullScreen>,
    window: &Window,
    cx: &mut App,
    dispatch: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let screen = screen.clone();
    window.defer(cx, move |window, cx| {
        screen.update(cx, |screen, _| screen.pad.sending = true);
        dispatch(window, cx);
        screen.update(cx, |screen, _| screen.pad.sending = false);
    });
}

impl From<gamepad::Direction> for Direction {
    fn from(direction: gamepad::Direction) -> Self {
        match direction {
            gamepad::Direction::Up => Self::Up,
            gamepad::Direction::Down => Self::Down,
            gamepad::Direction::Left => Self::Left,
            gamepad::Direction::Right => Self::Right,
        }
    }
}
