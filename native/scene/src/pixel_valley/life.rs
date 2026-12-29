//! What moves: clouds, birds, smoke, chickens and the lights of the night.
use super::{
    Canvas, chance,
    land::Land,
    light::{Light, mix},
    sprites::{CHICKEN, CHICKEN_PECKING},
};

const CLOUDS: i32 = 6;
const FIREFLIES: i32 = 26;
const BUTTERFLIES: i32 = 6;
const CHICKENS: i32 = 3;
/// Seconds from one flock of birds, or one falling star, to the next.
const VISIT: f32 = 47.;

pub fn sky(canvas: &mut Canvas, light: &Light, seconds: f32) {
    for cloud in 0..CLOUDS {
        draw_cloud(canvas, light, cloud, seconds);
    }
    let visit = (seconds / VISIT) as i32;
    let since = seconds % VISIT;
    if light.night > 0.6 {
        falling_star(canvas, visit, since - 9.);
    } else {
        birds(canvas, light, visit, since - 6.);
    }
}

pub fn ground(canvas: &mut Canvas, land: &Land, light: &Light, seconds: f32) {
    smoke(canvas, land, light, seconds);
    for chicken in 0..CHICKENS {
        draw_chicken(canvas, land, light, chicken, seconds);
    }
    if light.night > 0.4 {
        fireflies(canvas, land, light, seconds);
    } else {
        butterflies(canvas, land, seconds);
    }
}

fn draw_cloud(canvas: &mut Canvas, light: &Light, cloud: i32, seconds: f32) {
    let of = |salt| chance(cloud, 0, salt);
    let width = 26 + (of(61) * 26.) as i32;
    let way = canvas.columns as f32 + width as f32 * 2.;
    let start = (cloud as f32 + of(62) * 0.7) / CLOUDS as f32 * way;
    let left = ((start + seconds * (0.5 + of(63))) % way) as i32 - width;
    let base = (canvas.rows as f32 * (0.08 + of(64) * 0.3)) as i32;
    let (bright, dim) = (light.over(0xffffff), light.over(0xcfdcec));
    for x in 0..width {
        let middle = (x as f32 / width as f32 * std::f32::consts::PI).sin();
        // Steps of a few cells give the round lumps of a drawn cloud.
        let lump = chance(x / 5, cloud, 65) * 4.;
        let height = (middle * 7. + lump * middle) as i32;
        for y in 0..height {
            canvas.blend(left + x, base - y, if y < 2 { dim } else { bright }, 0.86);
        }
    }
}

fn birds(canvas: &mut Canvas, light: &Light, visit: i32, since: f32) {
    let left = (since * 14.) as i32 - 20;
    if since < 0. || left > canvas.columns as i32 + 20 {
        return;
    }
    let height = (canvas.rows as f32 * (0.14 + chance(visit, 0, 66) * 0.2)) as i32;
    for (bird, (dx, dy)) in [(0, 0), (-6, 3), (-6, -4), (-12, 6), (-13, -7)].into_iter().enumerate()
    {
        let up = ((since * 5.) as usize + bird) % 2 == 0;
        let (x, y, ink) = (left + dx, height + dy, light.over(0x33405e));
        let wing = if up { -1 } else { 1 };
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (-2, wing), (2, wing)] {
            canvas.set(x + dx, y + dy, ink);
        }
    }
}

fn falling_star(canvas: &mut Canvas, visit: i32, since: f32) {
    if !(0. ..1.2).contains(&since) {
        return;
    }
    let x = (canvas.columns as f32 * (0.2 + chance(visit, 0, 67) * 0.4)) as i32;
    let head = (since * 60.) as i32;
    for tail in 0..14.min(head) {
        let glow = 1. - tail as f32 / 14.;
        canvas.blend(x + head - tail, 8 + (head - tail) / 2, 0xfffbe0, glow);
    }
}

fn smoke(canvas: &mut Canvas, land: &Land, light: &Light, seconds: f32) {
    const PUFFS: i32 = 6;
    let (x, y) = land.chimney;
    for puff in 0..PUFFS {
        let age = (seconds * 0.22 + puff as f32 / PUFFS as f32).fract();
        let size = 1 + (age * 3.) as i32;
        let drift = (age * 11. + (age * 9.).sin() * 1.5) as i32;
        for dy in -size..=size {
            for dx in -size..=size {
                if dx * dx + dy * dy <= size * size {
                    let place = (x + drift + dx, y - 2 - (age * 24.) as i32 + dy);
                    canvas.blend(place.0, place.1, light.over(0xf2ede4), 0.5 * (1. - age));
                }
            }
        }
    }
}

/// They walk to a place, peck there and come back. At night they sleep in the house.
fn draw_chicken(canvas: &mut Canvas, land: &Land, light: &Light, chicken: i32, seconds: f32) {
    if light.night > 0.6 {
        return;
    }
    let of = |salt| chance(chicken, 0, salt);
    let home = canvas.columns as f32 * (0.64 + of(68) * 0.24);
    let time = (seconds + of(69) * 40.) / (16. + of(70) * 8.);
    let (walk, back) = (time.fract() * 2. % 1., time.fract() >= 0.5);
    let gone = ((walk - 0.3) / 0.7).clamp(0., 1.);
    let place = if back { 1. - gone } else { gone };
    let x = (home + place * 34.) as i32;
    let pecking = walk < 0.3 && (seconds * 2.5) as i32 % 2 == 0;
    let sprite = if pecking { &CHICKEN_PECKING } else { &CHICKEN };
    let hop = i32::from(walk >= 0.3 && (seconds * 6.) as i32 % 2 == 0);
    let floor = land.soil - 1 - chicken * 3 - hop;
    for (dx, dy, _, color) in sprite.cells() {
        let dx = if back { sprite.width() - 1 - dx } else { dx };
        canvas.set(x + dx, floor - sprite.height() + dy, light.over(color));
    }
}

/// A place that wanders around its own home over the meadow.
fn wander(canvas: &Canvas, land: &Land, index: i32, salt: u32, seconds: f32) -> (i32, i32) {
    let of = |part| chance(index, part, salt);
    let turn = |part: i32| (seconds * (0.25 + of(part) * 0.4) + of(part + 1) * 40.).sin();
    let x = of(0) * canvas.columns as f32 + turn(1) * 12.;
    let y = land.soil as f32 - 3. - of(3) * canvas.rows as f32 * 0.24 + turn(4) * 5.;
    (x as i32, y as i32)
}

fn fireflies(canvas: &mut Canvas, land: &Land, light: &Light, seconds: f32) {
    for index in 0..FIREFLIES {
        let (x, y) = wander(canvas, land, index, 71, seconds);
        let glow = (seconds * (1. + chance(index, 9, 71)) + index as f32).sin();
        let glow = glow.max(0.) * light.night;
        canvas.blend(x, y, 0xf6ff9a, glow);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            canvas.blend(x + dx, y + dy, 0xd9f25e, glow * 0.35);
        }
    }
}

fn butterflies(canvas: &mut Canvas, land: &Land, seconds: f32) {
    for index in 0..BUTTERFLIES {
        let (x, y) = wander(canvas, land, index, 72, seconds * 1.6);
        let color = [0xffd45e, 0xff9ec4, 0xa9d4ff][index as usize % 3];
        let open = ((seconds * 7.) as i32 + index) % 2 == 0;
        canvas.set(x, y, mix(color, 0x000000, 0.5));
        for side in if open { &[-1, 1][..] } else { &[1][..] } {
            canvas.set(x + side, y, color);
            canvas.set(x + side, y - 1, color);
        }
    }
}
