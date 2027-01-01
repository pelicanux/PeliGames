//! The pelican that flies, in points.
use super::stage::{Pen, ink};

/// The room it takes with the wings open.
pub const SIZE: (usize, usize) = (50, 40);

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
fn color(at: Spot, up: f32) -> Option<u32> {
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

pub fn paint(pen: &mut Pen, up: f32) {
    let point = |x: i32, y: i32| color((x as f32 + 0.5, y as f32 + 0.5), up);
    let seen = |x: i32, y: i32| {
        let near = || {
            [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| point(x + a, y + b).is_some())
        };
        point(x, y).or_else(|| near().then_some(0x1a2148))
    };
    for y in 0..SIZE.1 as i32 {
        // The points of a color that are side by side are painted at once.
        let (mut from, mut last) = (0, None);
        for x in 0..=SIZE.0 as i32 {
            let now = if x < SIZE.0 as i32 { seen(x, y) } else { None };
            if now == last {
                continue;
            }
            if let Some(color) = last {
                pen.spot(from as f32, y as f32, (x - from) as f32, 1., ink(color));
            }
            (from, last) = (x, now);
        }
    }
}
