//! The television of the banners, and the small game that each cartridge shows in it.
use super::scene::{LOOKS, thing};
use crate::widgets::retro_art::{Pen, STRIPES, ink, scatter};
use gpui::*;
use std::f32::consts::TAU;

/// The drawing, in points, with its antenna.
pub(super) const SIZE: (f32, f32) = (56., 43.);
/// The moment that is shown without motion.
pub(super) const STILL: f64 = 3.6;
/// The glass, from the left and the top, and its size.
const GLASS: (f32, f32) = (4., 10.);
const SCREEN: (f32, f32) = (38., 26.);

const OUTLINE: u32 = 0x070b18;
const SHADE: u32 = 0x101a34;
const FACE: u32 = 0x24345e;
const EDGE: u32 = 0x4a6ab0;

/// `clock` is in seconds. Until `on` is 1 there is only noise.
pub(super) fn paint(pen: &mut Pen, banner: usize, clock: f32, on: f32) {
    let (width, height) = SIZE;
    for step in 0..6 {
        let step = step as f32;
        pen.spot(width / 2. - 2. - step * 1.5, 6. - step, 2., 1., ink(EDGE));
        pen.spot(width / 2. + step * 1.5, 6. - step, 2., 1., ink(EDGE));
    }
    for (x, y, w, h, color) in [
        (6., height - 3., 6., 3., OUTLINE),
        (width - 12., height - 3., 6., 3., OUTLINE),
        (1., 7., width - 2., height - 9., OUTLINE),
        (0., 8., width, height - 11., OUTLINE),
        (1., 8., width - 2., height - 11., FACE),
        (2., 8., width - 4., 1., EDGE),
        (1., height - 4., width - 2., 1., SHADE),
        (GLASS.0 - 1., GLASS.1 - 1., SCREEN.0 + 2., SCREEN.1 + 2., OUTLINE),
        // The channel, the volume and where the sound comes from.
        (46., 11., 6., 6., OUTLINE),
        (47., 12., 4., 4., EDGE),
        (48., 12., 1., 2., OUTLINE),
        (46., 19., 6., 6., OUTLINE),
        (47., 20., 4., 4., EDGE),
        (49., 22., 2., 1., OUTLINE),
        (46., 28., 6., 1., SHADE),
        (46., 30., 6., 1., SHADE),
        (46., 32., 6., 1., SHADE),
        (46., 34., 6., 1., SHADE),
    ] {
        pen.spot(x, y, w, h, ink(color));
    }
    let origin = pen.origin + point(pen.side * GLASS.0, pen.side * GLASS.1);
    let pen = &mut Pen { origin, side: pen.side, window: &mut *pen.window };
    pen.spot(0., 0., SCREEN.0, SCREEN.1, ink(LOOKS[banner].back[0]));
    if on < 1. {
        noise(pen, on);
    } else {
        [party, rain, hearts, treasure][banner](pen, clock);
    }
    for row in 0..SCREEN.1 as usize / 2 {
        pen.spot(0., row as f32 * 2. + 1., SCREEN.0, 1., black().opacity(0.14));
    }
    for (x, y) in
        [(0., 0.), (SCREEN.0 - 1., 0.), (0., SCREEN.1 - 1.), (SCREEN.0 - 1., SCREEN.1 - 1.)]
    {
        pen.spot(x, y, 1., 1., ink(OUTLINE));
    }
    pen.spot(2., 1., 7., 1., white().opacity(0.25));
    pen.spot(1., 2., 1., 4., white().opacity(0.25));
}

fn noise(pen: &mut Pen, on: f32) {
    let moment = (on * 9.) as usize;
    for row in 0..SCREEN.1 as usize / 2 {
        for column in 0..SCREEN.0 as usize / 2 {
            let light = ((row * 97 + column * 31 + moment * 57) as f32 * 12.9898).sin().abs();
            if light > 0.45 {
                let (x, y) = (column as f32 * 2., row as f32 * 2.);
                pen.spot(x, y, 2., 2., white().opacity(light * 0.7));
            }
        }
    }
}

/// People talk, and somebody is always writing.
fn party(pen: &mut Pen, clock: f32) {
    const EVERY: f32 = 1.1;
    /// The width and the color of who says it.
    const SAID: [(f32, u32); 5] =
        [(17., 0x9aa3ff), (12., 0x5affb0), (20., 0xffd24a), (14., 0xff8fa8), (10., 0x7fd4ff)];
    let count = (clock / EVERY).floor();
    let moved = ((clock / EVERY - count) * 6.).min(1.);
    for back in 0..4 {
        let line = count as usize + 5 - back;
        let (wide, color) = SAID[line % SAID.len()];
        let y = 18. - (back as f32 - 1. + moved) * 7.;
        // The next one is below, with three points that blink.
        let writing = back == 0;
        let y = if writing { 19. } else { y.round() };
        if y < 0. {
            continue;
        }
        let other = line % 2 == 1;
        let x = if other { SCREEN.0 - 2. } else { 2. };
        let from = |near: f32, wide: f32| if other { x - near - wide } else { x + near };
        let light = if writing { 0.5 } else { 1. };
        pen.spot(from(0., 4.), y, 4., 5., ink(color).opacity(light));
        pen.spot(from(1., 2.), y + 1., 2., 1., ink(0x10142e));
        if writing {
            for dot in 0..3 {
                let lit = (clock * 6.) as usize % 3 == dot;
                let light = if lit { 1. } else { 0.35 };
                let x = from(6. + dot as f32 * 3., 2.);
                pen.spot(x, y + 2., 2., 2., white().opacity(light));
            }
        } else {
            pen.spot(from(5., wide), y, wide, 5., ink(0x3b45b8));
            pen.spot(from(7., wide - 4.), y + 1., wide - 4., 1., white().opacity(0.85));
            pen.spot(from(7., wide * 0.5), y + 3., wide * 0.5, 1., white().opacity(0.5));
        }
    }
}

/// Letters fall in columns.
fn rain(pen: &mut Pen, clock: f32) {
    for column in 0..9 {
        let speed = 9. + 13. * scatter(column, 0.618);
        let long = 3 + column * 7 % 3;
        let whole = SCREEN.1 + long as f32 * 5.;
        let head = (clock * speed + scatter(column, 0.414) * whole).rem_euclid(whole);
        // In steps of a letter.
        let head = (head / 5.).floor();
        for back in 0..=long {
            let row = head - back as f32;
            if !(0. ..5.).contains(&row) {
                continue;
            }
            let letter = column * 31 + row as usize * 17 + (clock * 2.) as usize % 4;
            let color = if back == 0 { ink(0xd8ffe9) } else { ink(0x3fe09a) };
            let color = color.opacity(1. - back as f32 / (long + 1) as f32);
            let (x, y) = (2. + column as f32 * 4., 1. + row * 5.);
            for point in 0..6 {
                if scatter(letter * 7 + point, 0.618) > 0.35 {
                    let (across, down) = (point % 2, point / 2);
                    pen.spot(x + across as f32 * 1.5, y + down as f32 * 1.3, 1.5, 1.3, color);
                }
            }
        }
    }
}

/// A heart beats and fills the life of who plays.
fn hearts(pen: &mut Pen, clock: f32) {
    const LIVES: usize = 5;
    let look = &LOOKS[2];
    let beat = (clock / 0.9).fract();
    let side = if beat < 0.14 || (0.26..0.38).contains(&beat) { 2.3 } else { 2. };
    let middle = (SCREEN.0 / 2., 9.5);
    let drawn = (look.thing[0].len() as f32 * side, look.thing.len() as f32 * side);
    let origin = pen.origin
        + point(pen.side * (middle.0 - drawn.0 / 2.), pen.side * (middle.1 - drawn.1 / 2.));
    let large = &mut Pen { origin, side: pen.side * side, window: &mut *pen.window };
    thing(large, look, (0., 0.), ink(0xff5a63));
    // One more at each beat, and all of them blink in the end.
    let beats = (clock / 0.9) as usize % (LIVES + 3);
    let blink = beats > LIVES && beat > 0.5;
    for life in 0..LIVES {
        let x = 2. + life as f32 * 7.;
        let full = life < beats && !blink;
        let color = ink(0xff8f80).opacity(if full { 1. } else { 0.22 });
        pen.spot(x, 20., 2., 3., color);
        pen.spot(x + 3., 20., 2., 3., color);
        pen.spot(x + 1., 21., 3., 3., color);
        pen.spot(x + 2., 24., 1., 1., color);
    }
}

/// A crown floats over the colors, with its shine, and coins go up.
fn treasure(pen: &mut Pen, clock: f32) {
    let look = &LOOKS[3];
    for (row, color) in STRIPES.into_iter().enumerate() {
        pen.spot(0., 21. + row as f32, SCREEN.0, 1., ink(color).opacity(0.75));
    }
    for coin in 0..4 {
        let gone = (clock * 0.5 + coin as f32 * 0.27).fract();
        let x = [4., 31., 9., 27.][coin];
        let wide = 1. + 2. * ((clock * 1.3 + coin as f32 * 0.3) * TAU).cos().abs().round();
        let color = ink(0xffc93c).opacity(1. - gone);
        pen.spot(x + (3. - wide) / 2., (19. - gone * 19.).floor(), wide, 3., color);
    }
    let y = (5. + 1.4 * (clock * TAU / 2.4).sin()).round();
    let origin = pen.origin + point(pen.side * 10., pen.side * y);
    let large = &mut Pen { origin, side: pen.side * 2., window: &mut *pen.window };
    thing(large, look, (0., 0.), ink(0xffd24a));
    for (index, (x, y)) in [(8., 4.), (29., 7.), (19., 1.)].into_iter().enumerate() {
        let light = ((clock * 1.1 + index as f32 * 0.37).fract() * TAU / 2.).sin();
        pen.spot(x - 1., y, 3., 1., white().opacity(light * 0.8));
        pen.spot(x, y - 1., 1., 3., white().opacity(light));
    }
}
