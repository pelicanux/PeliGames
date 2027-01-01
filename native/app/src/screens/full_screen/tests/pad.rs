//! Plays the part of the controller, from what the thread that reads it would say.
use super::*;
use crate::screens::full_screen::hints;
use gpui::{Modifiers, Point, point};
use peligames_desktop::{
    execution::ExecutionStatus,
    gamepad::{
        Button::{self, East, North, South, Start},
        ButtonStyle, Direction, Signal, Stick, Sticks,
    },
};

const POINTER: &str = "full-screen-pointer";
const NOTICE: &str = "full-screen-notice";

impl Mode<'_> {
    /// Whether the controllers are being read.
    fn read(&mut self) -> bool {
        self.pad(|pad| pad.remote.is_wanted())
    }

    fn pad<R>(&mut self, ask: impl FnOnce(&mut crate::screens::full_screen::pad::Pad) -> R) -> R {
        self.shell.update(self.cx, |shell, cx| {
            shell.full_screen.update(cx, |screen, _| ask(&mut screen.pad))
        })
    }

    pub(super) fn signal(&mut self, signal: Signal) {
        self.pad(|pad| {
            pad.remote.is_wanted();
            pad.remote.report(signal);
        });
        self.cx.run_until_parked();
    }

    pub(super) fn connect(&mut self, names: &[&str]) {
        let names = names.iter().map(|name| name.to_string()).collect();
        self.signal(Signal::Controllers(names));
    }

    pub(super) fn tap(&mut self, button: Button) {
        self.signal(Signal::Press(button));
        self.signal(Signal::Release(button));
        self.wait(100);
    }

    pub(super) fn aim(&mut self, direction: Direction) {
        self.signal(Signal::Pad(Some(direction)));
        self.signal(Signal::Pad(None));
        self.wait(100);
    }

    fn push(&mut self, left: (f32, f32), right: (f32, f32)) {
        let stick = |(x, y)| Stick { x, y };
        self.signal(Signal::Sticks(Sticks { left: stick(left), right: stick(right) }));
    }

    /// Puts the pointer over an element, as a person would with the stick.
    pub(super) fn point_at(&mut self, id: &'static str) {
        let target = self.cx.debug_bounds(id).unwrap_or_else(|| panic!("{id} is not shown")).center();
        for _ in 0..600 {
            let Point { x, y } = target - self.pointer().unwrap_or_default();
            if self.shows(POINTER) && x.abs() < px(5.) && y.abs() < px(5.) {
                break;
            }
            let way = |distance: Pixels| (f32::from(distance) / 60.).clamp(-0.6, 0.6);
            let least = |way: f32| if way.abs() < 0.22 { way.signum() * 0.22 } else { way };
            self.push((least(way(x)), least(way(y))), (0., 0.));
            self.wait(8);
        }
        self.push((0., 0.), (0., 0.));
        self.wait(20);
        let off = target - self.pointer().unwrap();
        assert!(off.x.abs() < px(8.) && off.y.abs() < px(8.), "{off:?} from {id}");
    }

    /// Where the window believes the mouse is.
    fn pointer(&mut self) -> Option<Point<Pixels>> {
        let position = self.cx.update(|window, _| window.mouse_position());
        self.shows(POINTER).then_some(position)
    }

    fn go_with_pad(&mut self, app: &str) {
        self.tap(Start);
        let id = format!("full-screen-menu-{app}");
        for _ in 0..20 {
            if self.focused() == id {
                break;
            }
            self.aim(Direction::Down);
        }
        assert_eq!(self.focused(), id);
        self.tap(South);
    }
}

#[gpui::test]
fn the_controller_does_what_the_keys_do(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad", games(8, 0), cx);
    mode.connect(&["Pad"]);
    let first = mode.focused();
    mode.aim(Direction::Right);
    let second = mode.focused();
    assert_ne!(second, first);
    mode.aim(Direction::Left);
    assert_eq!(mode.focused(), first);
    mode.tap(North);
    assert!(mode.shell.read_with(mode.cx, |shell, _| shell.games.iter().any(|game| game.favorite)));
    mode.tap(South);
    assert!(mode.shows("full-screen-card"));
    mode.tap(East);
    mode.settle();
    assert!(!mode.shows("full-screen-card"));
    mode.tap(Start);
    assert!(mode.shows("full-screen-menu"));
    mode.tap(East);
    assert!(!mode.shows("full-screen-menu"));
}

#[gpui::test]
fn a_held_direction_repeats_until_it_is_released(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad-repeat", games(30, 0), cx);
    mode.connect(&["Pad"]);
    let mut places = vec![mode.focused()];
    mode.push((1., 0.), (0., 0.));
    places.push(mode.focused());
    mode.wait(390);
    assert_eq!(mode.focused(), places[1], "still the first step");
    mode.wait(20);
    places.push(mode.focused());
    mode.wait(90);
    places.push(mode.focused());
    places.dedup();
    assert_eq!(places.len(), 4, "{places:?}");
    mode.push((0., 0.), (0., 0.));
    mode.wait(1_000);
    assert_eq!(mode.focused(), places[3]);

    mode.tap(South);
    mode.aim(Direction::Down);
    mode.signal(Signal::Press(South));
    mode.wait(2_000);
    assert!(mode.visiting() && matches!(mode.route(), Route::Game(_)), "a button held does not repeat");
}

#[gpui::test]
fn the_controllers_are_read_only_when_they_belong_to_the_launcher(cx: &mut TestAppContext) {
    let mut mode = Mode::window("full-screen-pad-rules", games(8, 0), cx);
    assert!(!mode.read(), "the window does not read them");
    mode.press("f11");
    assert!(mode.read());
    mode.signal(Signal::Pad(Some(Direction::Right)));
    mode.change(|shell, _| {
        shell.library_execution.statuses = vec![ExecutionStatus {
            id: "test".into(),
            path: "/fixture/1".into(),
            state: "running".into(),
            log: String::new(),
            error: None,
        }];
    });
    assert!(!mode.read(), "they belong to the game");
    let place = mode.focused();
    mode.wait(1_000);
    assert_eq!(mode.focused(), place, "what was held does not go on");
    mode.change(|shell, _| shell.library_execution.statuses[0].state = "starting".into());
    assert!(mode.read(), "a game being prepared can still be cancelled");
    mode.change(|shell, _| shell.library_execution.statuses.clear());

    mode.cx.deactivate_window();
    mode.cx.run_until_parked();
    assert!(!mode.read(), "they belong to the program in front");
    mode.cx.update(|window, _| window.activate_window());
    mode.cx.run_until_parked();
    assert!(mode.read());
    mode.press("f11");
    assert!(!mode.read());
}

#[gpui::test]
fn what_is_connected_is_said_once(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad-notice", games(8, 0), cx);
    let notice = |mode: &mut Mode| {
        mode.change(|shell, cx| shell.standing_notice(cx).map(|notice| notice.message.to_string()))
    };
    mode.connect(&[]);
    assert!(!mode.shows(NOTICE));
    mode.connect(&["GameSir Nova Lite"]);
    assert_eq!(notice(&mut mode).unwrap(), "Controle conectado: GameSir Nova Lite");
    mode.press("escape");
    assert!(mode.shows("full-screen-controller"));
    assert_eq!(mode.pad(|pad| pad.recognized()).unwrap(), "GameSir Nova Lite");
    mode.press("escape");
    mode.wait(20_000);
    assert!(!mode.shows(NOTICE));

    mode.cx.deactivate_window();
    mode.cx.update(|window, _| window.activate_window());
    mode.cx.run_until_parked();
    mode.connect(&["GameSir Nova Lite"]);
    assert!(!mode.shows(NOTICE), "the same one is not news");
    mode.aim(Direction::Right);
    let place = mode.focused();
    mode.connect(&[]);
    assert_eq!(notice(&mut mode).unwrap(), "Controle desconectado");
    assert_eq!(mode.focused(), place);
    assert!(!mode.shows("full-screen-pad-a"), "the hints go back to the keys");
}

#[gpui::test]
fn the_hints_follow_what_was_used_last_and_the_style(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad-hints", games(8, 0), cx);
    mode.connect(&["Pad"]);
    assert!(!mode.shows("full-screen-pad-a"));
    mode.aim(Direction::Right);
    assert!(mode.shows("full-screen-pad-a") && mode.shows("full-screen-pad-y"));
    mode.press("right");
    assert!(!mode.shows("full-screen-pad-a"));

    mode.tap(East);
    for _ in 0..2 {
        mode.aim(Direction::Down);
    }
    assert_eq!(mode.focused(), "full-screen-at-start");
    mode.tap(South);
    mode.aim(Direction::Down);
    mode.aim(Direction::Down);
    assert_eq!(mode.focused(), "full-screen-button-style");
    mode.tap(South);
    assert!(mode.shows("full-screen-pad-cross") && !mode.shows("full-screen-pad-a"), "at once");
    let saved = mode.shell.read_with(mode.cx, |shell, _| shell.services.preferences().unwrap());
    assert_eq!(saved.button_style, ButtonStyle::PlayStation);
    assert!(saved.full_screen.at_start);
    mode.tap(South);
    assert!(mode.shows("full-screen-pad-a"));

    // The options show the buttons whatever is used.
    mode.tap(East);
    let place = mode.cx.update(|window, _| window.viewport_size()).center();
    mode.cx.simulate_mouse_move(place, None, Modifiers::default());
    assert!(mode.shows("full-screen-pad-b"), "the first position says nothing");
    mode.cx.simulate_mouse_move(place + point(px(3.), px(0.)), None, Modifiers::default());
    mode.cx.run_until_parked();
    assert!(!mode.shows("full-screen-pad-b"));
}

#[gpui::test]
fn the_pointer_clicks_and_scrolls_a_page_of_the_window(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad-pointer", games(8, 0), cx);
    mode.connect(&["Pad"]);
    mode.go_with_pad("Settings");
    assert!(mode.visiting() && !mode.shows(POINTER));
    mode.push((0.5, 0.), (0., 0.));
    mode.wait(50);
    assert!(mode.shows(POINTER));
    let before = mode.pointer().unwrap();
    mode.wait(100);
    assert!(mode.pointer().unwrap().x > before.x);
    mode.push((0., 0.), (0., 0.));
    mode.wait(20);
    let still = mode.pointer();
    mode.wait(500);
    assert_eq!(mode.pointer(), still);

    mode.point_at("full-screen-brand");
    mode.tap(South);
    assert!(mode.shows("full-screen-menu") && !mode.shows(POINTER), "the menu takes directions");
    mode.tap(East);
    assert!(mode.visiting() && !mode.shows("full-screen-menu"));
    mode.point_at("full-screen-return");
    mode.tap(South);
    assert!(!mode.visiting() && !mode.shows(POINTER));
}

#[gpui::test]
fn the_other_stick_scrolls_under_the_pointer(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad-scroll", games(8, 0), cx);
    mode.connect(&["Pad"]);
    mode.cx.simulate_resize(size(px(960.), px(500.)));
    mode.go_with_pad("Hub");
    let scrolled = |mode: &mut Mode| {
        mode.shell.read_with(mode.cx, |shell, _| shell.hub.scroll.offset().y)
    };
    mode.push((0., 0.), (0., 1.));
    mode.wait(20);
    let place = mode.pointer().unwrap();
    for _ in 0..20 {
        mode.wait(8);
    }
    assert!(scrolled(&mut mode) < px(-20.), "{:?}", scrolled(&mut mode));
    assert_eq!(mode.pointer().unwrap(), place);
    mode.push((0., 0.), (0., -1.));
    mode.wait(1_000);
    for _ in 0..60 {
        mode.wait(8);
    }
    assert_eq!(scrolled(&mut mode), px(0.));
}

#[gpui::test]
fn the_pointer_gives_way_to_the_keys_and_to_the_directions(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad-ways", games(8, 0), cx);
    mode.connect(&["Pad"]);
    mode.go_with_pad("Hub");
    let control = |mode: &mut Mode| mode.cx.update(|window, cx| window.focused(cx));
    mode.tap(South);
    assert!(mode.shows(POINTER), "nothing in focus: the button shows what reaches the page");
    mode.tap(East);
    assert!(!mode.visiting() && !mode.shows(POINTER));

    for _ in 0..2 {
        mode.tap(South);
        mode.aim(Direction::Down);
    }
    for _ in 0..2 {
        mode.aim(Direction::Right);
    }
    mode.tap(South);
    assert!(mode.visiting());
    let page = control(&mut mode);
    mode.aim(Direction::Down);
    assert_ne!(control(&mut mode), page, "the directions go through the controls");
    assert!(!mode.shows(POINTER) && mode.shows("full-screen-pad-a"));
    mode.push((0.5, 0.5), (0., 0.));
    mode.wait(50);
    assert!(mode.shows(POINTER));
    mode.push((0., 0.), (0., 0.));
    mode.press("down");
    assert!(!mode.shows(POINTER) && !mode.shows("full-screen-pad-a"));
    mode.tap(East);
    assert!(!mode.visiting());
}

#[gpui::test]
fn a_page_without_directions_gets_the_pointer(cx: &mut TestAppContext) {
    let mut mode = Mode::open("full-screen-pad-reach", games(8, 0), cx);
    mode.connect(&["Pad"]);
    mode.go_with_pad("Discord");
    mode.aim(Direction::Down);
    assert!(mode.shows(POINTER) && !mode.shows("full-screen-mouse-only"));
}

#[gpui::test]
fn every_key_of_the_pointer_hints_has_a_button(_: &mut TestAppContext) {
    for (key, _) in hints::POINTER.iter().chain(hints::MENU) {
        assert!(crate::screens::full_screen::pad::Glyph::of_key(key).is_some(), "{key}");
    }
}
