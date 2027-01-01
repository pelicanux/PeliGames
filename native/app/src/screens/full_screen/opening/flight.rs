//! A pelican crosses the night over the sea and becomes the logo.
use super::stage::{Stage, arrive, ink, part, pop, scatter};
use crate::screens::library::console::Pen;
use gpui::{prelude::*, *};
use std::f32::consts::{PI, TAU};

/// The side of a point of the pelican and of the sky.
const POINT: f32 = 6.;
/// The drawing of the pelican, in points, and its beats of the wings in a second.
const PELICAN: (usize, usize) = (50, 40);
const BEATS: f32 = 2.4;
const STARS: usize = 110;
const SPARKS: usize = 28;

pub fn draw(stage: Stage) -> Vec<AnyElement> {
    let side = stage.of(POINT);
    let sky = stage.paint(side / 2., move |pen, stage| paint_sky(pen, stage));
    let flown = part(stage.time, 0., stage.moment);
    let leaves = stage.after(-0.12, 0.1);
    let bird = (leaves < 1.).then(|| {
        let (width, height) = (PELICAN.0 as f32 * side, PELICAN.1 as f32 * side);
        let middle = (
            -width * 0.6 + (stage.width / 2. + width * 0.6) * flown,
            stage.height * (0.62 - 0.2 * (flown * PI / 2.).sin()),
        );
        div().absolute().inset_0().opacity(1. - leaves).child(stage.paint(
            side,
            move |pen, stage| {
                pen.origin += point(px(middle.0 - width / 2.), px(middle.1 - height / 2.));
                // Drawn a few times in a second, like in a game.
                let beat = (stage.time * 16.).floor() / 16. * BEATS * TAU;
                paint_pelican(pen, beat.sin());
            },
        ))
    });
    let burst = stage.after(-0.05, 0.75);
    let sparks = (burst > 0. && burst < 1.).then(|| {
        stage.paint(side, move |pen, stage| {
            let middle = (stage.width / 2. / side, stage.height * 0.42 / side);
            for spark in 0..SPARKS {
                let way = spark as f32 / SPARKS as f32 * TAU + scatter(spark, 0.37);
                let reach = arrive(burst) * (18. + 26. * scatter(spark, 0.618));
                let color = ink([0xffe9a8, 0xffffff, 0x7fc4ff][spark % 3]);
                let (x, y) = (middle.0 + way.cos() * reach, middle.1 + way.sin() * reach);
                pen.spot(x.floor(), y.floor(), 1., 1., color.opacity(1. - burst));
            }
        })
    });
    let comes = stage.after(0., 0.45);
    let brand = stage.brand(0.45, (comes * 3.).min(1.), 0.4 + 0.6 * pop(comes));
    [Some(sky), bird.map(IntoElement::into_any_element), sparks]
        .into_iter()
        .flatten()
        .chain([brand.into_any_element()])
        .collect()
}

fn paint_sky(pen: &mut Pen, stage: &Stage) {
    let side = f32::from(pen.side);
    let whole = Bounds::new(pen.origin, size(px(stage.width), px(stage.height)));
    let (high, low) = (ink(0x080d26), ink(0x2a3f7c));
    pen.window.paint_quad(fill(
        whole,
        linear_gradient(180., linear_color_stop(high, 0.), linear_color_stop(low, 0.85)),
    ));
    let (width, height) = (stage.width / side, stage.height / side);
    let sea = (height * 0.8).floor();
    for star in 0..STARS {
        let (x, y) = (scatter(star, 0.618) * width, scatter(star, 0.414) * sea * 0.95);
        let shine = 0.5 + 0.5 * (stage.time * (2. + 3. * scatter(star, 0.27)) + star as f32).sin();
        let size = if star % 9 == 0 { 2. } else { 1. };
        pen.spot(x.floor(), y.floor(), size, size, white().opacity(0.2 + 0.6 * shine));
    }
    // The moon, and its light over the sea.
    let (moon, radius) = (((width * 0.78).floor(), (height * 0.24).floor()), 15i32);
    for row in -radius..=radius {
        let half = ((radius * radius - row * row) as f32).sqrt().floor();
        let shade = if row > radius / 2 { 0xe9dcb0 } else { 0xfff6d2 };
        pen.spot(moon.0 - half, moon.1 + row as f32, half * 2. + 1., 1., ink(shade));
    }
    for (x, y, size) in [(-6., -4., 5.), (4., 3., 4.), (-2., 7., 3.)] {
        pen.spot(moon.0 + x, moon.1 + y, size, size - 1., ink(0xe3d3a0));
    }
    pen.spot(0., sea, width + 1., height - sea + 1., ink(0x0d1a45));
    for row in 0..(height - sea) as usize {
        let wide = 10. + row as f32 * 1.1;
        let moved = (stage.time * 3. + row as f32 * 1.3).sin() * 4.;
        if row % 3 == 0 {
            let y = sea + row as f32;
            pen.spot((moon.0 - wide / 2. + moved).floor(), y, wide, 1., ink(0xffe9a8).opacity(0.5));
        }
        if row % 4 == 1 {
            for wave in 0..14 {
                let x = scatter(wave * 31 + row, 0.618) * width + moved;
                pen.spot(x.floor(), sea + row as f32, 9., 1., ink(0x4a68b8).opacity(0.35));
            }
        }
    }
}

type Spot = (f32, f32);

fn inside(at: Spot, corners: &[Spot]) -> bool {
    let mut inside = false;
    for (index, a) in corners.iter().enumerate() {
        let b = corners[(index + 1) % corners.len()];
        if (a.1 > at.1) != (b.1 > at.1) && at.0 < (b.0 - a.0) * (at.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

fn round(at: Spot, middle: Spot, radius: Spot) -> bool {
    ((at.0 - middle.0) / radius.0).powi(2) + ((at.1 - middle.1) / radius.1).powi(2) <= 1.
}

/// The corners of a wing that is `up` by this much, from -1 to 1, with the shoulder at `root`.
fn wing(root: Spot, up: f32) -> [Spot; 5] {
    let (x, y) = root;
    let (elbow, tip) = (y - 9. * up, y - 16. * up - 1.5);
    [(x + 5., y), (x + 3., elbow), (x - 7., tip), (x - 9., elbow + 2.), (x - 7., y + 1.5)]
}

/// The color of a point of the pelican, which flies to the right.
fn pelican(at: Spot, up: f32) -> Option<u32> {
    const WHITE: u32 = 0xf6f8ff;
    const SHADE: u32 = 0xb9c6ef;
    const DARK: u32 = 0x3a4680;
    const BILL: u32 = 0xffc04d;
    const POUCH: u32 = 0xef8a2c;
    let feathers = |root: Spot, near: u32| {
        let corners = wing(root, up);
        inside(at, &corners).then(|| {
            let out = ((at.1 - root.1) / (corners[2].1 - root.1)).clamp(0., 1.);
            if out > 0.62 || at.0 < root.0 - 6. { DARK } else { near }
        })
    };
    if let Some(color) = feathers((24., 20.), WHITE) {
        return Some(color);
    }
    if round(at, (36.5, 15.5), (0.8, 0.8)) {
        return Some(0x1a2148);
    }
    if inside(at, &[(38., 14.5), (49., 18.5), (38., 18.)]) {
        return Some(BILL);
    }
    if inside(at, &[(36.5, 17.5), (49., 18.), (43., 21.5), (38.5, 22.)]) {
        return Some(POUCH);
    }
    if round(at, (35.5, 16.), (3.4, 3.2))
        || inside(at, &[(29., 19.), (33., 14.5), (37., 18.), (32., 24.)])
    {
        return Some(WHITE);
    }
    if round(at, (23., 22.5), (11.5, 4.8))
        || inside(at, &[(14., 20.), (6., 20.), (7., 24.), (15., 25.)])
    {
        return Some(if at.1 > 24. { SHADE } else { WHITE });
    }
    if inside(at, &[(13., 24.5), (8., 26.), (9., 27.5), (15., 26.5)]) {
        return Some(POUCH);
    }
    feathers((28., 19.), SHADE)
}

fn paint_pelican(pen: &mut Pen, up: f32) {
    let point = |x: i32, y: i32| pelican((x as f32 + 0.5, y as f32 + 0.5), up);
    for y in 0..PELICAN.1 as i32 {
        for x in 0..PELICAN.0 as i32 {
            let near = || {
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(a, b)| point(x + a, y + b).is_some())
            };
            let color = point(x, y).or_else(|| near().then_some(0x1a2148));
            if let Some(color) = color {
                pen.spot(x as f32, y as f32, 1., 1., ink(color));
            }
        }
    }
}
