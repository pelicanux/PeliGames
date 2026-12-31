//! The moving frames and backdrops of the members, drawn on the CPU into small images.
//! The pace, and who sees them, belong to the caller.
mod backdrops;
mod frames;

use std::f32::consts::TAU;

/// How far a frame goes from the center of the picture, where the edge of the picture is at 1.
pub const FRAME_REACH: f32 = 1.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Motion {
    Orbit,
    BlackHole,
    Psychedelic,
    Aura,
}

impl Motion {
    pub const ALL: [Self; 4] = [Self::Orbit, Self::BlackHole, Self::Psychedelic, Self::Aura];
}

/// A frame of `side` points at `seconds`, in BGRA. It is clear where the picture is.
pub fn frame(motion: Motion, side: u32, seconds: f64) -> Vec<u8> {
    let mut canvas = Canvas::new(side, side);
    frames::draw(motion, &mut canvas, seconds);
    canvas.pixels()
}

/// A backdrop at `seconds`, in BGRA, with its subject at `focus` from the left, in points.
pub fn backdrop(motion: Motion, size: (u32, u32), focus: f32, seconds: f64) -> Vec<u8> {
    let mut canvas = Canvas::new(size.0, size.1);
    backdrops::draw(motion, &mut canvas, focus, seconds);
    canvas.pixels()
}

type Color = [f32; 3];

fn color(code: u32) -> Color {
    [code >> 16, code >> 8, code].map(|part| (part & 255) as f32 / 255.)
}

fn mix(from: Color, to: Color, part: f32) -> Color {
    std::array::from_fn(|at| from[at] + (to[at] - from[at]) * part)
}

fn add(under: Color, light: Color, strength: f32) -> Color {
    std::array::from_fn(|at| under[at] + light[at] * strength)
}

/// From 0 to 1 while `at` goes from `from` to `to`.
fn step(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0., 1.);
    part * part * (3. - 2. * part)
}

/// Where something that repeats every `period` seconds is, from 0 to 1.
fn turn(seconds: f64, period: f64) -> f32 {
    (seconds / period).fract() as f32
}

/// The same as [`turn`], as an angle.
fn angle(seconds: f64, period: f64) -> f32 {
    turn(seconds, period) * TAU
}

/// The pure color at `hue`, from 0 to 1, with some white in it.
fn vivid(hue: f32) -> Color {
    [0., 2. / 3., 1. / 3.].map(|start: f32| {
        let part = ((hue + start).fract() * 6. - 3.).abs() - 1.;
        0.26 + 0.74 * part.clamp(0., 1.)
    })
}

/// A number from 0 to 1 that is always the same for each `index`.
fn scattered(index: usize, step: f32) -> f32 {
    (index as f32 * step + 0.13).fract()
}

/// Colors already multiplied by how solid they are.
struct Canvas {
    width: u32,
    height: u32,
    points: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        let (width, height) = (width.max(1), height.max(1));
        Self { width, height, points: vec![[0.; 4]; (width * height) as usize] }
    }

    /// Every point, from its center, with its color and how solid it is.
    fn fill(&mut self, draw: impl Fn(f32, f32) -> (Color, f32)) {
        for (index, point) in self.points.iter_mut().enumerate() {
            let (x, y) = (index as u32 % self.width, index as u32 / self.width);
            let ([r, g, b], solid) = draw(x as f32 + 0.5, y as f32 + 0.5);
            *point = [r * solid, g * solid, b * solid, solid];
        }
    }

    /// Fills everything with what changes little from a point to the next. `field` is only worked
    /// out once in every `apart` points, and `draw` gets what is between them.
    fn fill_smooth<const N: usize>(
        &mut self,
        apart: u32,
        field: impl Fn(f32, f32) -> [f32; N],
        draw: impl Fn([f32; N]) -> Color,
    ) {
        let columns = self.width / apart + 2;
        let rows = self.height / apart + 2;
        let known: Vec<_> = (0..columns * rows)
            .map(|at| field((at % columns * apart) as f32, (at / columns * apart) as f32))
            .collect();
        let columns = columns as usize;
        for (index, point) in self.points.iter_mut().enumerate() {
            let (x, y) = (index as u32 % self.width, index as u32 / self.width);
            let at = (y / apart) as usize * columns + (x / apart) as usize;
            let part = |side: u32| ((side % apart) as f32 + 0.5) / apart as f32;
            let (right, down) = (part(x), part(y));
            let between = std::array::from_fn(|value| {
                let line = |at: usize| {
                    known[at][value] + (known[at + 1][value] - known[at][value]) * right
                };
                let (above, below) = (line(at), line(at + columns));
                above + (below - above) * down
            });
            let [r, g, b] = draw(between);
            *point = [r, g, b, 1.];
        }
    }

    /// Draws over the points around `x` and `y`. `draw` gets how far each one is from there.
    fn stamp(&mut self, x: f32, y: f32, reach: f32, draw: impl Fn(f32, f32) -> (Color, f32)) {
        let range = |center: f32, whole: u32| {
            let from = (center - reach).floor().clamp(0., whole as f32);
            let to = (center + reach).ceil().clamp(0., whole as f32);
            from as u32..to as u32
        };
        for row in range(y, self.height) {
            for column in range(x, self.width) {
                let (color, solid) = draw(column as f32 + 0.5 - x, row as f32 + 0.5 - y);
                let solid = solid.clamp(0., 1.);
                let point = &mut self.points[(row * self.width + column) as usize];
                for (kept, new) in point.iter_mut().zip([color[0], color[1], color[2], 1.]) {
                    *kept = *kept * (1. - solid) + new * solid;
                }
            }
        }
    }

    /// A soft point of light.
    fn spark(&mut self, x: f32, y: f32, radius: f32, color: Color, strength: f32) {
        self.stamp(x, y, radius + 1., |dx, dy| {
            (color, strength * step(radius + 0.7, radius - 0.7, dx.hypot(dy)))
        });
    }

    /// A ball lit from above, on the left.
    fn ball(&mut self, x: f32, y: f32, radius: f32, light: Color, dark: Color) {
        self.stamp(x, y, radius + 1., |dx, dy| {
            let far = (dx + 0.4 * radius).hypot(dy + 0.45 * radius) / (1.55 * radius);
            let color = mix(dark, light, (1. - far).clamp(0., 1.));
            (color, step(radius + 0.5, radius - 0.5, dx.hypot(dy)))
        });
    }

    fn pixels(self) -> Vec<u8> {
        let byte = |part: f32| (part.clamp(0., 1.) * 255. + 0.5) as u8;
        self.points
            .iter()
            .flat_map(|[r, g, b, solid]| {
                let whole = solid.max(1e-4);
                [byte(b / whole), byte(g / whole), byte(r / whole), byte(*solid)]
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_move_and_leave_the_picture_and_the_corners_clear() {
        const SIDE: u32 = 60;
        for motion in Motion::ALL {
            let [now, later] = [0.3, 1.1].map(|at| frame(motion, SIDE, at));
            assert_eq!(now.len(), (SIDE * SIDE * 4) as usize);
            assert_ne!(now, later, "{motion:?}");
            let solid = |x: u32, y: u32| now[((y * SIDE + x) * 4 + 3) as usize];
            assert_eq!([solid(30, 30), solid(0, 0), solid(59, 59)], [0; 3], "{motion:?}");
            assert!(now.chunks(4).any(|point| point[3] > 200), "{motion:?}");
        }
    }

    #[test]
    fn backdrops_move_and_have_no_holes() {
        for motion in Motion::ALL {
            let [now, later] = [0.3, 1.1].map(|at| backdrop(motion, (120, 40), 90., at));
            assert_ne!(now, later, "{motion:?}");
            assert!(now.chunks(4).all(|point| point[3] == 255), "{motion:?}");
        }
    }

    #[test]
    fn the_motion_goes_on_after_days_open() {
        for motion in Motion::ALL {
            let day = 86_400. * 9.;
            assert_ne!(frame(motion, 40, day), frame(motion, 40, day + 0.2), "{motion:?}");
        }
    }
}
