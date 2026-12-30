//! The back of the 16 Bits theme: the face of an old game pad in light gray plastic. From time to
//! time its buttons go down by themselves, in an order that who played back then knows.
use crate::paint::{self, Color, color, mix};

pub const FRAME: std::time::Duration = std::time::Duration::from_millis(80);

// The sizes are in hundredths of the height, from the middle of the window.
/// How much the pad is turned, as a sine and a cosine.
const TURN: (f32, f32) = (0.191, 0.982);
const BASE: f32 = 31.;
const ARM: (f32, f32) = (25., 8.6);
const BUTTON: f32 = 9.5;
/// Where each button is around the middle of its base, and its color.
const BUTTONS: [(f32, f32, u32); 4] =
    [(0., -17., 0xa99be0), (-17., 0., 0xa99be0), (0., 17., 0x5b4a9c), (17., 0., 0x5b4a9c)];

const UP: u8 = 0;
const DOWN: u8 = 1;
const LEFT: u8 = 2;
const RIGHT: u8 = 3;
/// The first of `BUTTONS`.
const FIRST: u8 = 4;
const ORDER: [u8; 10] = [UP, UP, DOWN, DOWN, LEFT, RIGHT, LEFT, RIGHT, FIRST + 2, FIRST + 3];
/// Seconds from one button to the next, and how long each stays down.
const BEAT: f32 = 0.56;
const HELD: f32 = 0.34;
/// Seconds that everything is still before the order.
const REST: f32 = 9.;

/// A pixel of what goes down.
struct Moving {
    at: usize,
    part: u8,
    up: Color,
    down: Color,
}

pub struct GamePad {
    size: (u32, u32),
    pixels: Vec<u8>,
    moving: Vec<Moving>,
    seconds: f32,
    changed: bool,
}

/// Distance to a box with round corners, which is negative inside it.
fn rounded(x: f32, y: f32, width: f32, height: f32, corner: f32) -> f32 {
    let (x, y) = (x.abs() - width + corner, y.abs() - height + corner);
    x.max(0.).hypot(y.max(0.)) + x.max(y).min(0.) - corner
}

fn cross(x: f32, y: f32) -> f32 {
    let (long, wide) = ARM;
    rounded(x, y, long, wide, 2.2).min(rounded(x, y, wide, long, 2.2))
}

/// The color of a place while it is drawn over.
struct Ink {
    color: Color,
    /// Pixels in a hundredth of the height.
    unit: f32,
}

impl Ink {
    /// Covers what is inside `distance`.
    fn put(&mut self, distance: f32, color: Color) {
        self.color = mix(self.color, color, (0.5 - distance * self.unit).clamp(0., 1.));
    }

    /// A shadow that ends `width` away.
    fn shade(&mut self, distance: f32, width: f32) {
        let near = (1. - distance.max(0.) / width).max(0.);
        self.color = mix(self.color, color(0x4a4662), near * near * 0.52);
    }

    fn base(&mut self, distance: f32) {
        self.put(distance - 1., color(0xf0eef6));
        self.put(distance, color(0xbfbbcd));
    }
}

/// How far the part is down, from 0 to 1.
fn pressed(part: u8, seconds: f32) -> f32 {
    let length = REST + BEAT * ORDER.len() as f32;
    let since = seconds.rem_euclid(length) - REST;
    if since < 0. {
        return 0.;
    }
    let turn = (since / BEAT) as usize;
    let inside = since - turn as f32 * BEAT;
    f32::from(ORDER.get(turn) == Some(&part) && inside < HELD)
}

/// The color of a place, given from the middle of the window, and what goes down there. `half` is
/// half of the width of the window.
fn draw(x: f32, y: f32, half: f32, unit: f32) -> (Color, Option<(u8, Color)>) {
    let turned = |left: f32, top: f32| {
        let (x, y) = (x - left, y - top);
        (x * TURN.1 + y * TURN.0, y * TURN.1 - x * TURN.0)
    };
    let mut ink = Ink { color: mix(color(0xd3d0de), color(0xaeabbd), y / 100. + 0.5), unit };
    // The ridges at the corner.
    let ridge = match y.rem_euclid(4.4) {
        light if light < 0.6 => 16.,
        dark if dark < 1.4 => -16.,
        _ => 0.,
    };
    let inside = (x - half + 22.).clamp(0., 1.) * (-22. - y).clamp(0., 1.);
    ink.color = ink.color.map(|value| value + ridge * inside);
    let mut part = None;

    let (x_pad, y_pad) = turned(-half * 0.34, 14.);
    ink.base(x_pad.hypot(y_pad) - BASE);
    ink.shade(cross(x_pad - 0.8, y_pad - 2.2), 3.);
    let edge = cross(x_pad, y_pad);
    ink.put(edge, color(0x8f8ba2));
    ink.put(edge + 0.9, color(0x6d6982));
    ink.put(x_pad.hypot(y_pad) - 5.5, color(0x5c5870));
    let (arm, along, aside) = if x_pad.abs() > y_pad.abs() {
        (if x_pad < 0. { LEFT } else { RIGHT }, x_pad.abs(), y_pad.abs())
    } else {
        (if y_pad < 0. { UP } else { DOWN }, y_pad.abs(), x_pad.abs())
    };
    ink.put((aside - (21. - along) * 0.8).max(16.5 - along), color(0x8f8ba2));
    if edge < 0. && along > ARM.1 {
        part = Some((arm, mix(ink.color, color(0x3a3354), 0.45)));
    }

    let (x_base, y_base) = turned(half * 0.52, 2.);
    ink.base(x_base.hypot(y_base) - BASE);
    for (index, (left, top, tone)) in BUTTONS.into_iter().enumerate() {
        let (x, y) = (x_base - left, y_base - top);
        ink.shade((x - 0.6).hypot(y - 1.8) - BUTTON, 3.);
        let distance = x.hypot(y) - BUTTON;
        let round = color(tone).map(|value| (value * (1.12 - 0.02 * (y + BUTTON))).min(255.));
        ink.put(distance, round);
        if distance < 0. {
            let down = mix(ink.color, color(0x2a2150), 0.35);
            let light = -(((x + 3.) / 4.).powi(2) + ((y + 4.) / 2.6).powi(2));
            ink.color = mix(ink.color, [255.; 3], 0.45 * light.exp());
            part = Some((FIRST + index as u8, down));
        }
    }

    for left in [14., 27.] {
        let (x, y) = turned(left, 40.);
        let distance = rounded(x * 0.8 - y * 0.6, y * 0.8 + x * 0.6, 6., 2., 2.);
        ink.shade(distance - 0.2, 1.5);
        ink.put(distance, color(0x77738c));
    }
    (ink.color, part)
}

impl GamePad {
    /// Image size for a window.
    pub fn size_for(width: f32, height: f32) -> (u32, u32) {
        paint::size_for(width, height)
    }

    /// `width` and `height` come from `size_for`.
    pub fn new(width: u32, height: u32) -> Self {
        let columns = width as usize;
        let unit = height as f32 / 100.;
        let half = width as f32 / 2. / unit;
        let mut moving = vec![];
        let pixels = (0..columns * height as usize).flat_map(|at| {
            let x = ((at % columns) as f32 + 0.5) / unit - half;
            let y = ((at / columns) as f32 + 0.5) / unit - 50.;
            let (up, part) = draw(x, y, half, unit);
            moving.extend(part.map(|(part, down)| Moving { at, part, up, down }));
            paint::pixel(up)
        });
        let pixels = pixels.collect();
        Self { size: (width, height), pixels, moving, seconds: 0., changed: true }
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Opaque pixels in BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Whether the last step moved something.
    pub fn changed(&self) -> bool {
        self.changed
    }

    pub fn step(&mut self, elapsed: f32) {
        let parts = |seconds| -> [f32; 8] { std::array::from_fn(|i| pressed(i as u8, seconds)) };
        let before = parts(self.seconds);
        self.seconds += elapsed;
        let now = parts(self.seconds);
        self.changed = before != now;
        if !self.changed {
            return;
        }
        for place in &self.moving {
            let color = mix(place.up, place.down, now[place.part as usize]);
            self.pixels[place.at * 4..place.at * 4 + 4].copy_from_slice(&paint::pixel(color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fits_any_window() {
        for (width, height) in [(0., 0.), (1., 900.), (900., 1.), (1200., 820.)] {
            let (width, height) = GamePad::size_for(width, height);
            let pad = GamePad::new(width, height);
            assert_eq!(pad.size(), (width, height));
            assert_eq!(pad.pixels().len(), width as usize * height as usize * 4);
        }
    }

    #[test]
    fn the_buttons_go_down_in_order_and_come_back() {
        let down = |seconds| (0..8).filter(|part| pressed(*part, seconds) > 0.).collect::<Vec<_>>();
        assert!(down(REST - 0.1).is_empty());
        for (index, part) in ORDER.into_iter().enumerate() {
            let start = REST + BEAT * index as f32;
            assert_eq!(down(start + 0.1), [part]);
            assert!(down(start + BEAT - 0.1).is_empty());
        }
        let mut pad = GamePad::new(300, 200);
        let still = pad.pixels.clone();
        pad.step(REST + 0.1);
        assert_ne!(pad.pixels, still);
        assert!(pad.changed());
        pad.step(BEAT - 0.2);
        assert_eq!(pad.pixels, still);
        pad.step(0.01);
        assert!(!pad.changed());
    }
}
