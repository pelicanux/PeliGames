//! The trophies, drawn point by point: something on a pedestal with a plate, higher and richer
//! the rarer it is.
use super::drawings::rows;
use gpui::{prelude::*, *};
use peligames_desktop::achievements::{Achievement, Drawing, Rarity};

/// Points of the widest and of the highest trophy.
pub(super) const WIDTH: usize = 26;
pub(super) const HEIGHT: usize = 32 + 7;

/// The outline, the shadow, the body, the light and the shine.
type Metal = [u32; 5];

const BRONZE: Metal = [0x3a1a10, 0x8a4526, 0xc4733c, 0xeda866, 0xffe0b0];
const SILVER: Metal = [0x20283a, 0x5f6f8c, 0x9fb0c9, 0xd6e2f0, 0xffffff];
const GOLD: Metal = [0x4a2a08, 0xb0700f, 0xf0b52a, 0xffdf6a, 0xfff8c8];
const PELICAN: Metal = [0x0c1c5a, 0x1c62d8, 0x2fa6f5, 0x7fe0ff, 0xf2ffff];
/// The outline, the front and the light of the pedestal.
const WOOD: [u32; 3] = [0x1a0f1e, 0x4a2636, 0x74404a];
/// Of a trophy that was not won yet, over a dark and over a light room.
const MISSING: [(Metal, [u32; 3]); 2] = [
    ([0x0c0f18, 0x1d2333, 0x2a3145, 0x363f58, 0x424c68], [0x0d0f17, 0x1a1f2d, 0x262d40]),
    ([0xa9b1c4, 0xc2c8d8, 0xd0d5e2, 0xe0e4ee, 0xeceff6], [0xb1b8ca, 0xd3d8e4, 0xe3e7f0]),
];

fn metal(rarity: Rarity) -> Metal {
    match rarity {
        Rarity::Common => BRONZE,
        Rarity::Rare => SILVER,
        Rarity::Epic => GOLD,
        Rarity::Legendary => PELICAN,
    }
}

/// The color of what is said about a rarity.
pub(super) fn ink(rarity: Rarity, light: bool) -> Rgba {
    let [_, shadow, body, bright, _] = metal(rarity);
    match (light, rarity) {
        (true, _) => rgb(shadow),
        (false, Rarity::Legendary) => rgb(body),
        (false, _) => rgb(bright),
    }
}

/// The light that a trophy throws around it.
pub(super) fn glow(rarity: Rarity) -> Hsla {
    rgb(metal(rarity)[2]).into()
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    Won,
    Missing { light: bool },
}

struct Points(Vec<Option<u32>>);

impl Points {
    fn new() -> Self {
        Self(vec![None; WIDTH * HEIGHT])
    }

    fn fill(&mut self, x: usize, y: usize, width: usize, height: usize, color: u32) {
        for row in y..y + height {
            self.0[row * WIDTH + x..][..width].fill(Some(color));
        }
    }

    fn drawing(&mut self, drawing: Drawing, corner: (usize, usize), metal: Metal) {
        let rows = rows(drawing);
        let on = |x: i32, y: i32| {
            (0..14).contains(&x)
                && (0..14).contains(&y)
                && rows[y as usize].as_bytes()[x as usize] == b'#'
        };
        let [outline, shadow, body, bright, shine] = metal;
        for y in -1..15 {
            for x in -1..15 {
                let color = if !on(x, y) {
                    let around = [(1, 0), (-1, 0), (0, 1), (0, -1)];
                    if !around.iter().any(|(i, j)| on(x + i, y + j)) {
                        continue;
                    }
                    outline
                } else if !on(x, y - 1) || !on(x - 1, y) {
                    if matches!(x + y, 9 | 10) { shine } else { bright }
                } else if !on(x, y + 1) || !on(x + 1, y) {
                    shadow
                } else if matches!(x + y, 9 | 10) {
                    shine
                } else {
                    body
                };
                let (x, y) = (corner.0 as i32 + 1 + x, corner.1 as i32 + 1 + y);
                self.0[y as usize * WIDTH + x as usize] = Some(color);
            }
        }
    }
}

fn trophy(drawing: Drawing, rarity: Rarity, look: Look) -> Points {
    let (metal, wood) = match look {
        Look::Won => (metal(rarity), WOOD),
        Look::Missing { light } => MISSING[usize::from(light)],
    };
    let extra = [0, 2, 4, 7][rarity as usize];
    let [outline, shadow, body, bright, _] = metal;
    let [edge, front, top] = wood;
    let mut points = Points::new();
    // All of them stand on the same floor.
    let y = HEIGHT - 32 - extra;
    points.fill(10, y + 16, 6, 4, outline);
    points.fill(11, y + 16, 4, 4, body);
    points.fill(11, y + 16, 1, 4, bright);
    points.fill(8, y + 19, 10, 3, outline);
    points.fill(9, y + 20, 8, 1, bright);
    points.fill(4, y + 22, 18, 9 + extra, edge);
    points.fill(5, y + 23, 16, 7 + extra, front);
    points.fill(5, y + 23, 16, 1, top);
    points.fill(8, y + 25, 10, 3, shadow);
    points.fill(8, y + 25, 10, 1, bright);
    if rarity >= Rarity::Epic {
        points.fill(5, y + 31, 16, 1, body);
    }
    if rarity == Rarity::Legendary {
        points.fill(5, y + 34, 16, 1, bright);
        points.fill(7, y + 24, 1, 10, body);
        points.fill(18, y + 24, 1, 10, body);
    }
    points.fill(3, HEIGHT - 2, 20, 2, edge);
    points.fill(4, HEIGHT - 2, 18, 1, top);
    points.drawing(drawing, (5, y + 1), metal);
    points
}

fn paint(points: &Points, origin: Point<Pixels>, side: Pixels, window: &mut Window) {
    // Points on the pixels of the screen leave no line between them.
    let scale = window.scale_factor();
    let snap = |value: Pixels| px((f32::from(value) * scale).round() / scale);
    for (y, row) in points.0.chunks(WIDTH).enumerate() {
        let (top, bottom) =
            (snap(origin.y + side * y as f32), snap(origin.y + side * (y + 1) as f32));
        let mut x = 0;
        while x < WIDTH {
            let length = row[x..].iter().take_while(|point| **point == row[x]).count();
            if let Some(color) = row[x] {
                let (left, right) =
                    (snap(origin.x + side * x as f32), snap(origin.x + side * (x + length) as f32));
                let place = Bounds::from_corners(point(left, top), point(right, bottom));
                window.paint_quad(fill(place, rgb(color)));
            }
            x += length;
        }
    }
}

/// The trophy of `achievement`, in points of `side`.
pub(super) fn picture(achievement: &Achievement, look: Look, side: f32) -> impl IntoElement {
    let (drawing, rarity) = (achievement.drawing, achievement.rarity);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if window.content_mask().bounds.intersects(&bounds) {
                paint(&trophy(drawing, rarity, look), bounds.origin, px(side), window);
            }
        },
    )
    .w(px(side * WIDTH as f32))
    .h(px(side * HEIGHT as f32))
    .flex_shrink_0()
}

/// Four points around a center: a star far away.
pub(super) fn sparkle(center: Point<Pixels>, side: Pixels, color: Hsla, window: &mut Window) {
    for (width, height) in [(side * 5., side), (side, side * 5.)] {
        let corner = center - point(width / 2., height / 2.);
        window.paint_quad(fill(Bounds::new(corner, size(width, height)), color));
    }
}

#[cfg(test)]
mod tests {
    use super::{HEIGHT, Look, Points, WIDTH, trophy};
    use peligames_desktop::achievements::{ALL, Drawing, Rarity};

    #[test]
    fn each_trophy_stands_on_the_floor_and_the_rarer_are_higher() {
        let top = |points: &Points| points.0.iter().position(Option::is_some).unwrap() / WIDTH;
        for one in ALL {
            let points = trophy(one.drawing, one.rarity, Look::Won);
            assert!(points.0[(HEIGHT - 1) * WIDTH..].iter().any(Option::is_some));
        }
        let tops = Rarity::ALL.map(|rarity| top(&trophy(Drawing::Star, rarity, Look::Won)));
        assert!(tops.is_sorted_by(|low, high| low > high), "{tops:?}");
    }
}
