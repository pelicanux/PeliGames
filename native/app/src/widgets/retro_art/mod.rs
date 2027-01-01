//! What is drawn in large points, like in the old games, and how it moves.
pub mod cartridge;

use gpui::*;
/// The stripes of the cartridges.
pub use peligames_scene::retro_stripes::COLORS as STRIPES;

/// How much of the time between two moments has passed, from 0 to 1.
pub fn part(time: f32, from: f32, to: f32) -> f32 {
    ((time - from) / (to - from)).clamp(0., 1.)
}

/// Arrives slowly.
pub fn arrive(part: f32) -> f32 {
    1. - (1. - part).powi(3)
}

/// Goes a little too far and comes back.
pub fn pop(part: f32) -> f32 {
    let rest = 1. - part;
    1. + rest * rest * (1.7 - 2.7 * rest)
}

/// A place for `index` that looks like chance and is always the same.
pub fn scatter(index: usize, step: f32) -> f32 {
    (index as f32 * step + 0.21).fract()
}

pub fn ink(color: u32) -> Hsla {
    rgb(color).into()
}

/// Paints in points of the drawing, without lines between one and the other.
pub struct Pen<'a> {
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
