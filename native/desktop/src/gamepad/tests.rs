//! Plays the part of the devices: no controller of the computer is opened.
use super::{
    Button::{East, South},
    Direction::{Down, Right, Up},
    *,
    service::{CLOSINGS, Opened, Service, Source},
    state::{Axis, Input, State},
};
use std::{cell::RefCell, collections::VecDeque, rc::Rc, time::Duration};

fn controller(name: &str) -> Device {
    Device { name: name.into(), vendor: 0x3537, product: 0x1040, confirms: true, points: true }
}

fn steam_virtual() -> Device {
    Device { vendor: 0x28de, product: 0x11ff, ..controller("Steam") }
}

fn button(action: Button, down: bool) -> Input {
    Input::Button { code: action as u32, action: Some(action), down }
}

fn axis(axis: Axis, value: f32) -> Input {
    Input::Axis { axis, value }
}

fn names(names: &[&str]) -> Signal {
    Signal::Controllers(names.iter().map(|name| name.to_string()).collect())
}

#[test]
fn what_cannot_go_around_and_confirm_is_not_a_controller() {
    // A light controller: axes and buttons, none of them the one that confirms.
    let lights = Device { confirms: false, ..controller("lights") };
    // A virtual mouse: two axes and the buttons of a mouse.
    let mouse = Device { confirms: false, ..controller("mouse") };
    let pedals = Device { points: false, ..controller("pedals") };
    let devices = [lights, mouse, pedals, controller("pad")];
    let mut state = State::new(false, devices.into_iter().enumerate().collect());
    assert_eq!(state.controllers(), names(&["pad"]));
    assert_eq!(state.apply(0, button(South, true)), []);
    assert_eq!(state.apply(1, axis(Axis::LeftX, 0.1)), []);
    assert_eq!(state.apply(1, axis(Axis::LeftX, 1.)), []);
    assert_eq!(state.apply(3, button(South, true)), [Signal::Press(South)]);
}

#[test]
fn only_one_of_the_virtual_and_the_real_controller_counts() {
    let both = || vec![(0, controller("real")), (1, steam_virtual())];
    let mut alone = State::new(false, both());
    assert_eq!(alone.controllers(), names(&["real"]));
    assert_eq!(alone.apply(1, button(South, true)), []);

    let mut steam = State::new(true, both());
    assert_eq!(steam.controllers(), names(&["Steam"]));
    assert_eq!(steam.apply(0, button(South, true)), []);
    assert_eq!(steam.apply(1, button(South, true)), [Signal::Press(South)]);
    let gone = steam.apply(1, Input::Disconnected);
    assert_eq!(gone, [Signal::Release(South), names(&["real"])], "the real one takes over");
}

#[cfg(feature = "gamepad")]
#[test]
fn the_buttons_follow_their_position() {
    use super::{Button::{LeftShoulder, North, Start}, reader::translate_button};
    use gilrs::Button as B;
    let action = |button, crossed| match translate_button(button, 7, true, crossed).as_slice() {
        [Input::Button { action, .. }] => *action,
        other => panic!("{other:?}"),
    };
    for (button, expected) in [(B::South, South), (B::East, East), (B::Start, Start)] {
        assert_eq!(action(button, true), Some(expected));
    }
    assert_eq!(action(B::North, false), Some(North));
    assert_eq!((action(B::West, true), action(B::North, true)), (Some(North), None));
    assert_eq!(action(B::LeftTrigger, false), Some(LeftShoulder));
    assert_eq!(action(B::LeftTrigger2, false), None, "held, but without an action");
    assert_eq!(translate_button(B::Mode, 7, true, false), []);
}

#[cfg(feature = "gamepad")]
#[test]
fn a_directional_pad_made_of_axes_points() {
    use super::{Direction::Left, reader::translate_axis};
    use gilrs::Axis as A;
    let mut state = State::new(false, vec![(0, controller("pad"))]);
    let mut play = |axis, value| {
        let inputs = translate_axis(axis, value);
        inputs.into_iter().flat_map(|input| state.apply(0, input)).collect::<Vec<_>>()
    };
    assert_eq!(play(A::DPadX, 1.), [Signal::Pad(Some(Right))]);
    assert_eq!(play(A::DPadX, -1.).last(), Some(&Signal::Pad(Some(Left))));
    assert_eq!(play(A::DPadY, 1.), [Signal::Pad(Some(Up))], "the last one pressed wins");
    assert_eq!(play(A::DPadY, 0.), [Signal::Pad(Some(Left))]);
    assert_eq!(play(A::DPadX, 0.), [Signal::Pad(None)]);
    let up = translate_axis(A::LeftStickY, 1.);
    assert_eq!(up, [axis(Axis::LeftY, -1.)]);
}

#[test]
fn a_stick_pushed_since_before_the_reading_does_not_count() {
    let mut state = State::new(false, vec![(0, controller("pad"))]);
    assert_eq!(state.apply(0, axis(Axis::LeftY, 0.9)), []);
    assert_eq!(state.apply(0, axis(Axis::LeftY, 0.)), []);
    let [Signal::Sticks(sticks)] = state.apply(0, axis(Axis::LeftY, 0.9))[..] else {
        panic!("the stick was released once");
    };
    assert_eq!(sticks.left.direction(None), Some(Down));
}

#[test]
fn after_a_restart_everything_is_released_before_the_first_command() {
    let mut state = State::new(false, vec![(0, controller("pad"))]);
    state.apply(0, button(South, true));
    state.apply(0, Input::Pad { direction: Up, down: true });
    state.restart();
    assert_eq!(state.apply(0, button(East, true)), []);
    assert_eq!(state.apply(0, button(South, false)), []);
    assert_eq!(state.apply(0, button(East, false)), []);
    assert_eq!(state.apply(0, Input::Pad { direction: Up, down: false }), []);
    assert_eq!(state.apply(0, button(South, true)), [Signal::Press(South)]);
}

#[test]
fn a_stick_at_the_limit_keeps_its_direction() {
    let at = |x, y| Stick { x, y };
    assert_eq!(at(0.5, 0.).direction(None), None);
    assert_eq!(at(0.6, 0.).direction(None), Some(Right));
    assert_eq!(at(0.45, 0.).direction(Some(Right)), Some(Right));
    assert_eq!(at(0.3, 0.).direction(Some(Right)), None);
    assert_eq!(at(0.6, 0.65).direction(Some(Right)), Some(Right));
    assert_eq!(at(0.2, 0.9).direction(Some(Right)), Some(Down));
    assert_eq!(at(0.1, 0.05).motion(), (0., 0.));
    let (slow, fast) = (at(0.4, 0.).motion().0, at(1., 0.).motion().0);
    assert!(slow > 0. && slow < 0.4 && (fast - 1.).abs() < 0.001);
}

/// What the fake devices will do, and how many times they were opened and are open.
#[derive(Clone, Default)]
struct Bench {
    inputs: Rc<RefCell<VecDeque<(usize, Input)>>>,
    openings: Rc<RefCell<usize>>,
    open: Rc<RefCell<usize>>,
}

struct Fake(Bench);

impl Source for Fake {
    fn wait(&mut self, _: Duration) -> Vec<(usize, Input)> {
        self.0.inputs.borrow_mut().drain(..).collect()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        *self.0.open.borrow_mut() -= 1;
    }
}

impl Bench {
    fn open(&self) -> Result<Opened, String> {
        *self.openings.borrow_mut() += 1;
        *self.open.borrow_mut() += 1;
        let state = State::new(false, vec![(0, controller("pad"))]);
        Ok((Box::new(Fake(self.clone())), state))
    }

    fn does(&self, input: Input) {
        self.inputs.borrow_mut().push_back((0, input));
    }
}

fn received(link: &Link, reports: &mut Reports) -> Vec<Signal> {
    std::iter::from_fn(|| reports.try_recv().ok()).filter_map(|report| link.accept(report)).collect()
}

#[test]
fn the_devices_are_open_only_while_they_are_read() {
    let (mut link, mut reports, remote) = link();
    let bench = Bench::default();
    let devices = bench.clone();
    let mut service = Service::new(remote, move || devices.open());
    service.turn();
    assert!(!service.is_open());

    assert!(link.set_reading(true) && !link.set_reading(true));
    bench.does(button(South, true));
    service.turn();
    assert_eq!(received(&link, &mut reports), [names(&["pad"]), Signal::Press(South)]);

    bench.does(button(East, true));
    service.turn();
    link.set_reading(false);
    link.set_reading(true);
    assert_eq!(received(&link, &mut reports), [], "it belongs to the reading that ended");
    link.set_reading(false);
    service.turn();
    assert_eq!((service.is_open(), *bench.open.borrow()), (false, 0));
}

#[test]
fn what_the_library_leaves_behind_has_a_limit() {
    let (mut link, mut reports, remote) = link();
    let bench = Bench::default();
    let devices = bench.clone();
    let mut service = Service::new(remote, move || devices.open());
    let mut cycle = |service: &mut Service<_>| {
        link.set_reading(true);
        service.turn();
        let heard = received(&link, &mut reports);
        link.set_reading(false);
        service.turn();
        heard
    };
    for _ in 0..CLOSINGS + 5 {
        assert_eq!(cycle(&mut service), [names(&["pad"])]);
    }
    assert!(service.is_open());
    assert_eq!(*bench.openings.borrow(), CLOSINGS + 1);
    // Held while nobody was reading, and still held when the reading comes back.
    bench.does(button(South, true));
    service.turn();
    bench.does(button(East, true));
    assert_eq!(cycle(&mut service), [names(&["pad"])]);
}

#[test]
fn a_system_without_controllers_says_why() {
    let (mut link, mut reports, remote) = link();
    let mut service = Service::new(remote, || Err("no udev".into()));
    link.set_reading(true);
    service.turn();
    assert_eq!(received(&link, &mut reports), [Signal::Unavailable("no udev".into())]);
}
