//! What is drawn behind the words of a banner: a console with the cartridge of the banner in it,
//! and the television that shows what is in the cartridge.
use super::{BANNERS, HEIGHT, RADIUS, television};
use crate::{
    screens::library::console::{Lights, POINTS, SLOT, paint_console},
    widgets::{
        brand, icons,
        retro_art::{
            Pen, STRIPES,
            cartridge::{self, Plastic},
            ink, part, scatter,
        },
    },
};
use gpui::{prelude::*, *};
use std::{f32::consts::TAU, time::Duration};

/// How long a cartridge takes to give its place to another.
pub(super) const CHANGE: Duration = Duration::from_millis(550);
/// When, in this time, the new one is stopped by the console.
const KNOCK: f32 = 0.7;
/// What moves is drawn again after this, like in an old game.
const STEP: f64 = 1. / 12.;
/// Where the slot is, in points from the foot. The feet of the console are not seen.
const TABLE: f32 = 25.;
/// From this width on, the controls have a place of their own beside the console.
const WIDE: f32 = 760.;
const CONTROLS: f32 = 232.;

pub(super) struct Look {
    pub plastic: Plastic,
    /// The back, from the top to the foot.
    pub back: [u32; 2],
    /// Of the button.
    key: u32,
    /// What floats in the back.
    pub thing: &'static [&'static str],
}

pub(super) const LOOKS: [Look; BANNERS.len()] = [
    Look {
        plastic: Plastic { body: 0x5865f2, light: 0x9aa3ff, shade: 0x3b45b8 },
        back: [0x0a0d2b, 0x2b3182],
        key: 0x4b57d8,
        thing: &[
            ".#######.",
            "#########",
            "#########",
            "##o#o#o##",
            "#########",
            ".#######.",
            "..##.....",
            "..#......",
        ],
    },
    Look {
        plastic: Plastic { body: 0x1fa876, light: 0x6fe0b6, shade: 0x137252 },
        back: [0x04120f, 0x0d4a3a],
        key: 0x137252,
        thing: &[
            "##.....##",
            "#.......#",
            "#.##.#..#",
            "#.#.#.#.#",
            "#.#.#.#.#",
            "#.......#",
            "##.....##",
        ],
    },
    Look {
        plastic: Plastic { body: 0xe2504f, light: 0xff9a8c, shade: 0xa32f3a },
        back: [0x1b0a1c, 0x6a2338],
        key: 0xb23440,
        thing: &[".##.##.", "#++####", "#+#####", "#######", ".#####.", "..###..", "...#..."],
    },
    Look {
        plastic: Plastic { body: 0xe3a93a, light: 0xffe08a, shade: 0xa06f1e },
        back: [0x130a28, 0x4a2677],
        key: 0x7443b8,
        thing: &["#...#...#", "##.###.##", "#########", "#+#######", "#o##o##o#", "#########"],
    },
];

pub(super) fn key(banner: usize) -> Hsla {
    ink(LOOKS[banner].key)
}

#[derive(Clone, Copy)]
pub(super) struct Scene {
    width: f32,
    /// The side of a point.
    side: f32,
    /// Where the console begins.
    left: f32,
    /// The seconds, in whole steps. `None` without motion.
    clock: Option<f64>,
}

impl Scene {
    pub fn new(width: f32, clock: Option<f64>) -> Self {
        let wide = width >= WIDE;
        let side = if wide { 2.6 } else { 2.2 };
        let console = POINTS.width * side;
        let left = if wide {
            (width * 0.62).min(width - CONTROLS - console)
        } else {
            (width * 0.64).max(width - console - 12.)
        };
        let clock = clock.map(|clock| (clock / STEP).floor() * STEP);
        Self { width, side, left, clock }
    }

    /// The room that the words have.
    pub fn words(&self) -> f32 {
        self.left - 6.
    }

    fn slot(&self) -> f32 {
        HEIGHT - TABLE * self.side
    }

    /// The banner `now`, `t` of the way after the one `before`.
    pub fn draw(self, now: usize, before: Option<usize>, t: f32) -> Div {
        let changes = before.filter(|_| t < 1.);
        let knock = if t < KNOCK { 0. } else { 1. - part(t, KNOCK, 1.) };
        // It falls faster and faster, and gives in a little.
        let falls = 1. - part(t, 0.3, KNOCK).powi(2);
        let out = part(t, 0., 0.3).powi(2);
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .rounded(px(RADIUS))
            .children(changes.map(|before| self.back(before, 1.)))
            .child(self.back(now, if changes.is_some() { part(t, 0.15, 0.6) } else { 1. }))
            .child(
                // The console hides what is in it.
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(self.slot()))
                    .overflow_hidden()
                    .children(changes.map(|before| self.cartridge(before, out, 0.)))
                    .child(self.cartridge(now, falls, knock)),
            )
            .child(self.console(now, part(t, KNOCK, 0.9)))
            .children((self.width >= WIDE).then(|| self.television(now, part(t, KNOCK, 1.))))
    }

    /// The colors, the stripes and what floats around.
    fn back(self, banner: usize, shown: f32) -> impl IntoElement {
        let look = &LOOKS[banner];
        let [high, low] = look.back.map(ink);
        let clock = self.clock;
        canvas(
            move |bounds, window, cx| {
                if clock.is_some() {
                    window.request_frame_after(Duration::from_secs_f64(STEP), bounds, cx);
                }
            },
            move |bounds, _, window, _| {
                window.paint_quad(
                    fill(
                        bounds,
                        linear_gradient(
                            180.,
                            linear_color_stop(high, 0.1),
                            linear_color_stop(low, 1.),
                        ),
                    )
                    .corner_radii(px(RADIUS)),
                );
                let side = self.side;
                let pen = &mut Pen { origin: bounds.origin, side: px(side), window };
                let (width, height) = (self.width / side, HEIGHT / side);
                for star in 0..(width / 6.) as usize {
                    let (x, y) = (scatter(star, 0.618) * width, scatter(star, 0.414) * height);
                    let shine = 0.6 + 0.4 * self.wave(2.5 + 3. * scatter(star, 0.27), star);
                    let light = (0.08 + 0.4 * scatter(star, 0.27) * (x / width)) * shine;
                    pen.spot(x.floor(), y.floor(), 1., 1., white().opacity(light));
                }
                // Around the cartridge, from its middle.
                let middle = (self.left / side + POINTS.width / 2.).floor();
                let color = ink(look.plastic.light);
                let places = [
                    (-37., 5., 0.5),
                    (-58., 15., 0.28),
                    (-38., 24., 0.3),
                    (-77., 4., 0.16),
                    (28., 4., 0.5),
                    (38., 20., 0.3),
                ];
                for (index, (x, y, light)) in places.into_iter().enumerate() {
                    let y = y + self.wave(4., index * 5).round();
                    thing(pen, look, (middle + x, y), color.opacity(light));
                }
                // The stripes leave the console for the right, and go down on its left.
                let (from, top) = ((self.left / side).floor(), (height - 19.).floor());
                for (row, color) in STRIPES.into_iter().enumerate() {
                    let (row, color) = (row as f32, ink(color).opacity(0.9));
                    let y = top + row * 2.6;
                    pen.spot(from + 4., y, width - from, 2., color);
                    // A light goes along them to the edge.
                    if let Some(clock) = self.clock {
                        let whole = width - from + 40.;
                        let gone = (clock * 45.).rem_euclid(whole as f64) as f32;
                        for (tail, light) in [(0., 0.55), (4., 0.35), (8., 0.15)] {
                            let x = from + gone - row * 3. - tail;
                            if x > from + 4. {
                                pen.spot(x.floor(), y, 4., 2., white().opacity(light));
                            }
                        }
                    }
                    let bend = 4. - row * 1.1;
                    pen.spot(from + bend, y, 4. - bend, 2., color);
                    for step in 0..=(height - y) as usize {
                        let step = step as f32;
                        pen.spot(from + bend - step - 2., y + step, 3., 1., color);
                    }
                }
            },
        )
        .absolute()
        .inset_0()
        .opacity(shown)
    }

    /// The cartridge of `banner`, `away` from its place, from 0 to 1.
    fn cartridge(self, banner: usize, away: f32, knock: f32) -> Div {
        let side = self.side;
        let (width, height) = cartridge::SIZE;
        let seated = self.slot() - (height - cartridge::INSIDE) * side;
        let top = seated + knock * side * 1.6 - away * (seated + (height + 2.) * side);
        let plastic = LOOKS[banner].plastic;
        let (id, mark, _) = BANNERS[banner];
        let picture = if id == "members" { 18. } else { 14. } * side;
        div()
            .absolute()
            .left(px(self.left + (POINTS.width - width) / 2. * side))
            .top(px(top))
            .w(px(width * side))
            .h(px(height * side))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        let pen = &mut Pen { origin: bounds.origin, side: px(side), window };
                        cartridge::paint(pen, plastic);
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .left(px(cartridge::LABEL.0 * side - picture / 2.))
                    .top(px(cartridge::LABEL.1 * side - picture / 2.))
                    .child(if id == "members" {
                        brand::logo(picture).into_any_element()
                    } else {
                        icons::icon_colored(mark, ink(plastic.light))
                            .size(px(picture))
                            .into_any_element()
                    }),
            )
    }

    fn console(self, banner: usize, on: f32) -> impl IntoElement {
        let light = ink(LOOKS[banner].plastic.light);
        let lit = move |color: Hsla| ink(0x1a2338).blend(color.opacity(on));
        let lights = Lights { line: lit(light), key: lit(light), lamp: lit(ink(0x5affb0)) };
        canvas(|_, _, _| {}, move |bounds, _, window, _| paint_console(bounds, lights, window))
            .absolute()
            .left(px(self.left))
            .top(px(self.slot() - SLOT * self.side))
            .w(px(POINTS.width * self.side))
            .h(px(POINTS.height * self.side))
    }

    /// It stands on the stripes, over the controls. `on`, from 0 to 1, is how much it found.
    fn television(self, banner: usize, on: f32) -> impl IntoElement {
        let side = self.side * 0.84;
        let (width, height) = (television::SIZE.0 * side, television::SIZE.1 * side);
        let console = self.left + POINTS.width * self.side;
        // The stripes begin 19 points over the foot.
        let top = HEIGHT - 19. * self.side - height;
        let clock = self.clock;
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let pen = &mut Pen { origin: bounds.origin, side: px(side), window };
                television::paint(pen, banner, clock.unwrap_or(television::STILL) as f32, on);
            },
        )
        .absolute()
        .left(px(console + (self.width - console - width) / 2.))
        .top(px(top))
        .w(px(width))
        .h(px(height))
    }

    /// From -1 to 1 and back in `period` seconds. Each `index` is at another moment.
    fn wave(&self, period: f32, index: usize) -> f32 {
        self.clock
            .map_or(0., |clock| ((clock / period as f64).fract() as f32 * TAU + index as f32).sin())
    }
}

pub(super) fn thing(pen: &mut Pen, look: &Look, (left, top): (f32, f32), color: Hsla) {
    for (y, row) in look.thing.iter().enumerate() {
        for (x, point) in row.bytes().enumerate() {
            let color = match point {
                b'#' => color,
                b'+' => color.blend(white().opacity(0.6)),
                b'o' => color.blend(black().opacity(0.6)),
                _ => continue,
            };
            pen.spot(left + x as f32, top + y as f32, 1., 1., color);
        }
    }
}
