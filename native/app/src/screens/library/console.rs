//! The console that holds the cover of an open game, which goes into it like a cartridge.
use super::*;
use crate::widgets::typography::RETRO;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// The drawing, in points.
pub(crate) const POINTS: Size<f32> = Size { width: 88., height: 34. };
/// Where the cover disappears, from the top of the drawing.
pub(crate) const SLOT: f32 = 5.;
/// Of the cover while it is in the console.
const SIZE: f32 = 0.88;
/// How far it goes down for that, in widths of the cover.
const DROP: f32 = 0.05;
const INSERTING: Duration = Duration::from_millis(520);

const OUTLINE: u32 = 0x070b18;
const SHADE: u32 = 0x101a34;
const FACE: u32 = 0x1a2748;
const TOP: u32 = 0x24345e;
const EDGE: u32 = 0x4a6ab0;
const HOLE: u32 = 0x14131d;
const STOP: u32 = 0xef4444;

/// The covers that are in a console, or on the way in or out of it.
#[derive(Default)]
pub(crate) struct Seats(std::cell::RefCell<HashMap<String, Seat>>);

struct Seat {
    open: bool,
    since: Instant,
}

impl Seats {
    /// From 0, out of the console, to 1. `None` when there is no console to draw.
    fn at(&self, id: &str, open: bool, still: bool, now: Instant) -> Option<f32> {
        let mut seats = self.0.borrow_mut();
        if !open && (still || !seats.contains_key(id)) {
            seats.remove(id);
            return None;
        }
        let seat = seats.entry(id.to_owned()).or_insert(Seat { open, since: now });
        let gone = now.saturating_duration_since(seat.since).min(INSERTING);
        if seat.open != open {
            // It turns back from where it is.
            *seat = Seat { open, since: now.checked_sub(INSERTING - gone).unwrap_or(now) };
        }
        let gone = now.saturating_duration_since(seat.since).as_secs_f32();
        let done = if still { 1. } else { (gone / INSERTING.as_secs_f32()).min(1.) };
        if !open && done >= 1. {
            seats.remove(id);
            return None;
        }
        Some(if open { done } else { 1. - done })
    }
}

pub(crate) struct Console {
    seat: f32,
    status: Option<&'static str>,
    /// How long the game is open for or, before and after that, what is happening.
    label: String,
    pub can_stop: bool,
    clock: f64,
    still: bool,
}

impl Shell {
    /// `None` for a game that is closed.
    pub(crate) fn console(&self, id: &str) -> Option<Console> {
        let status = self.game_status(id);
        let still = self.preferences.reduce_motion;
        let seat = self.library_runtime.seats.at(id, status.is_some(), still, Instant::now())?;
        let label = status.map(|status| {
            self.game_elapsed(id).unwrap_or_else(|| self.i18n.section("gameExecution", status))
        });
        Some(Console {
            seat,
            status,
            label: label.unwrap_or_default(),
            can_stop: !matches!(status, None | Some("stopping" | "loading")),
            clock: self.motion_time(),
            still,
        })
    }
}

/// What the console shows in its lights and in its key.
#[derive(Clone, Copy)]
pub(crate) struct Lights {
    pub line: Hsla,
    pub key: Hsla,
    pub lamp: Hsla,
}

impl Console {
    /// How much of its size the cover has now.
    pub fn zoom(&self) -> f32 {
        1. - (1. - SIZE) * self.inserted()
    }

    /// How far the top corners of the cover are from the ones of its `room`: to the inside and down.
    pub fn corner(&self, room: Size<Pixels>) -> (Pixels, Pixels) {
        (room.width * ((1. - self.zoom()) / 2.), self.top(room))
    }

    fn top(&self, room: Size<Pixels>) -> Pixels {
        room.width * (DROP * self.inserted())
    }

    /// Whether the game is really open, and not on the way.
    fn running(&self) -> bool {
        self.status == Some("running")
    }

    /// The console comes first and then the cover goes into it.
    fn arrived(&self) -> f32 {
        (self.seat / 0.4).min(1.)
    }

    /// It goes a little too far and comes back, like a cartridge that is pressed.
    fn inserted(&self) -> f32 {
        let rest = 1. - ((self.seat - 0.25) / 0.75).clamp(0., 1.);
        1. + rest * rest * (1.7 - 2.7 * rest)
    }

    fn moving(&self) -> bool {
        self.seat < 1. || self.status.is_none()
    }

    fn lights(&self, pointed: bool, cx: &App) -> Lights {
        let accent = Hsla::from(rgb(palette(cx).accent));
        let lamp = Hsla::from(rgb(match self.status {
            Some("running") => 0x5affb0,
            Some("stopping") => 0xf0a54d,
            Some(_) => 0xffd24a,
            None => 0x2a3a5a,
        }));
        let lit = self.still || self.clock.rem_euclid(self.blink()) < self.blink() * 0.7;
        let dim = |color: Hsla| if lit { color } else { Hsla::from(rgb(OUTLINE)).blend(color.opacity(0.4)) };
        Lights {
            line: if self.running() { accent } else { dim(accent) },
            key: if pointed && self.can_stop { rgb(STOP).into() } else { accent },
            lamp: dim(lamp),
        }
    }

    /// The seconds of a blink of the lamp, that is in a hurry while the game is not open.
    fn blink(&self) -> f64 {
        if self.running() { 2. } else { 0.7 }
    }

    /// The next frame of what moves here.
    fn next(&self) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static {
        let moving = self.moving() && !self.still;
        let blink = self.blink();
        let place = self.clock.rem_euclid(blink);
        let change = if place < blink * 0.7 { blink * 0.7 } else { blink } - place;
        let still = self.still;
        move |bounds, window, cx| {
            if moving {
                window.request_animation_frame();
            } else if !still {
                window.request_frame_after(Duration::from_secs_f64(change + 0.01), bounds, cx);
            }
        }
    }

    /// `picture`, that has the size of `zoom`, in the console. Both take the place of a cover
    /// of `room`. `pointed` is for whoever can stop the game there.
    pub fn hold(
        &self,
        picture: impl IntoElement,
        room: Size<Pixels>,
        pointed: bool,
        cx: &App,
    ) -> Div {
        let side = room.width / POINTS.width;
        let (arrived, zoom) = (self.arrived(), self.zoom());
        let slot = room.height - side * (POINTS.height - SLOT);
        let top = self.top(room);
        let seen = slot + (room.height - slot) * (1. - arrived);
        let accent = Hsla::from(rgb(palette(cx).accent));
        let glow = room.width * if pointed { 0.62 } else { 0.45 };
        let lights = self.lights(pointed, cx);
        let next = self.next();
        let (width, height) = (room.width * zoom, room.height * zoom);
        div()
            .debug_selector(|| "running-console".into())
            .relative()
            .w(room.width)
            .h(room.height)
            .child(
                div().absolute().top_0().left_0().w(room.width).h(seen).overflow_hidden().child(
                    div()
                        .absolute()
                        .top(top)
                        .left((room.width - width) / 2.)
                        .w(width)
                        .h(height)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(picture)
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .top(slot - top - glow)
                                .h(glow)
                                .opacity(arrived)
                                .bg(linear_gradient(
                                    180.,
                                    linear_color_stop(accent.opacity(0.), 0.),
                                    linear_color_stop(accent.opacity(0.6), 1.),
                                )),
                        ),
                ),
            )
            .child(
                canvas(
                    move |bounds, window, cx| next(bounds, window, cx),
                    move |bounds, _, window, _| paint_console(bounds, lights, window),
                )
                .absolute()
                .left_0()
                .bottom_0()
                .w(room.width)
                .h(side * POINTS.height)
                .opacity(arrived),
            )
            .when(!(pointed && self.can_stop), |d| {
                let letters = room.width * if self.running() { 0.17 } else { 0.125 };
                let line = letters * 1.1;
                d.child(
                    div()
                        .absolute()
                        .left(side * 6.)
                        .right(side * 6.)
                        .top(slot - line - side * 3.)
                        .h(line)
                        .opacity(arrived)
                        .child(retro(&self.label, letters, line)),
                )
            })
    }

    /// Where the key that stops the game is, over the slot of a cover of `room`.
    pub fn key_bottom(room: Size<Pixels>) -> Pixels {
        room.width / POINTS.width * (POINTS.height - SLOT + 4.)
    }
}

/// Letters of a game over a picture, with their shadow.
fn retro(text: &str, letters: Pixels, line: Pixels) -> Div {
    let copy = |color: Hsla, moved: Pixels| {
        div()
            .absolute()
            .left(moved)
            .right(-moved)
            .top(moved)
            .truncate()
            .text_center()
            .text_color(color)
            .child(text.to_owned())
    };
    div()
        .relative()
        .size_full()
        .font_family(RETRO)
        .text_size(letters)
        .line_height(line)
        .child(copy(rgb(0x0a0c18).into(), letters * 0.08))
        .child(copy(white(), px(0.)))
}

/// Paints in points of the drawing, without lines between one and the other.
pub(crate) struct Pen<'a> {
    pub origin: Point<Pixels>,
    pub side: Pixels,
    pub window: &'a mut Window,
}

impl Pen<'_> {
    pub fn spot(&mut self, x: f32, y: f32, width: f32, height: f32, color: impl Into<Hsla>) {
        let dots = self.window.scale_factor();
        let snap = |place: Pixels| px((f32::from(place) * dots).round() / dots);
        let at = |x: f32, y: f32| {
            point(snap(self.origin.x + self.side * x), snap(self.origin.y + self.side * y))
        };
        let area = Bounds::from_corners(at(x, y), at(x + width, y + height));
        self.window.paint_quad(fill(area, color.into()));
    }
}

pub(crate) fn paint_console(bounds: Bounds<Pixels>, lights: Lights, window: &mut Window) {
    let side = bounds.size.width / POINTS.width;
    let mut pen = Pen { origin: bounds.origin, side, window };
    let mut spot = |x, y, w, h, color: Hsla| pen.spot(x, y, w, h, color);
    let ink = |color: u32| Hsla::from(rgb(color));
    // What is in front of the cover: the top with the slot, over what was drawn of it.
    for (x, y, w, h, color) in [
        (4., 5., 80., 4., OUTLINE),
        (5., 5., 78., 4., TOP),
        (5., 6., 78., 1., EDGE),
        (3., 4., 1., 5., OUTLINE),
        (84., 4., 1., 5., OUTLINE),
        (4., 4., 1., 5., TOP),
        (83., 4., 1., 5., TOP),
        // The front.
        (1., 9., 86., 21., OUTLINE),
        (0., 10., 88., 19., OUTLINE),
        (2., 9., 84., 20., FACE),
        (1., 10., 86., 18., FACE),
        (2., 9., 84., 1., EDGE),
        (1., 10., 1., 18., EDGE),
        (86., 10., 1., 18., SHADE),
        (2., 27., 84., 2., SHADE),
        // The feet.
        (8., 30., 12., 2., OUTLINE),
        (68., 30., 12., 2., OUTLINE),
        // The key that turns it on, before its color.
        (6., 13., 13., 7., OUTLINE),
        (7., 14., 11., 5., HOLE),
        (21., 15., 5., 4., HOLE),
    ] {
        spot(x, y, w, h, ink(color));
    }
    spot(1., 23., 86., 1., lights.line);
    spot(12., 14., 6., 5., lights.key);
    spot(12., 14., 6., 1., lights.key.blend(white().opacity(0.55)));
    spot(12., 18., 6., 1., lights.key.blend(black().opacity(0.4)));
    spot(14., 16., 1., 2., lights.key.blend(black().opacity(0.4)));
    spot(16., 16., 1., 2., lights.key.blend(black().opacity(0.4)));
    spot(22., 16., 3., 2., lights.lamp);
    for x in [48., 67.] {
        spot(x + 1., 12., 12., 8., ink(OUTLINE));
        spot(x, 13., 14., 6., ink(OUTLINE));
        spot(x + 1., 13., 12., 6., ink(HOLE));
    }
    for hole in 0..4 {
        spot(70. + hole as f32 * 2., 15., 1., 1., ink(0x8f8ba2));
    }
    for hole in 0..3 {
        spot(71. + hole as f32 * 2., 17., 1., 1., ink(0x8f8ba2));
    }
    // A controller is connected to the first one.
    spot(50., 13., 10., 6., ink(0x2a2836));
    spot(50., 13., 10., 1., ink(0x5a5668));
    spot(53., 15., 4., 19., ink(0x1a1924));
    spot(54., 15., 1., 19., ink(0x4a4658));
}

#[cfg(test)]
mod tests {
    use super::{INSERTING, Seats};
    use std::time::{Duration, Instant};

    #[test]
    fn a_cover_goes_in_when_the_game_opens_and_comes_out_when_it_closes() {
        let (seats, start) = (Seats::default(), Instant::now());
        let after = |part: f32| start + INSERTING.mul_f32(part);
        assert_eq!(seats.at("a", false, false, start), None);
        assert_eq!(seats.at("a", true, false, start), Some(0.));
        assert_eq!(seats.at("a", true, false, after(2.)), Some(1.));
        assert_eq!(seats.at("a", false, false, after(3.)), Some(1.));
        let half = seats.at("a", false, false, after(3.5)).unwrap();
        assert!((half - 0.5).abs() < 0.01);
        // Opened again on the way out, it goes back from there.
        let back = seats.at("a", true, false, after(3.5)).unwrap();
        assert!((back - 0.5).abs() < 0.01);
        assert_eq!(seats.at("a", true, false, after(5.)), Some(1.));
        seats.at("a", false, false, after(6.));
        assert_eq!(seats.at("a", false, false, after(7.1)), None);
    }

    #[test]
    fn without_motion_it_is_already_there() {
        let (seats, now) = (Seats::default(), Instant::now());
        assert_eq!(seats.at("a", true, true, now), Some(1.));
        assert_eq!(seats.at("a", false, true, now + Duration::from_millis(1)), None);
    }
}
