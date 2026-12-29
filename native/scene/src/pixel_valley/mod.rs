//! A small valley in pixel art behind the interface: a farm over a cut of the ground. It follows
//! the hour that the caller gives, from the sunrise to a night with fireflies.
mod land;
mod life;
mod light;
mod sprites;

use land::Land;
use light::Light;

pub const FRAME: std::time::Duration = std::time::Duration::from_millis(125);
/// A cell of the drawing covers this much of the window.
const CELL: f32 = 4.;
/// Pixels of the image for each cell, so that the scaling does not blur its edges.
const DETAIL: usize = 3;
const CELLS: std::ops::RangeInclusive<u32> = 1..=480;

/// The drawing, one color in RGB for each cell.
pub(self) struct Canvas {
    pub columns: usize,
    pub rows: usize,
    cells: Vec<u32>,
}

impl Canvas {
    fn new(columns: usize, rows: usize) -> Self {
        Self { columns, rows, cells: vec![0; columns * rows] }
    }

    pub fn set(&mut self, x: i32, y: i32, color: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.columns && (y as usize) < self.rows {
            self.cells[y as usize * self.columns + x as usize] = color;
        }
    }

    pub fn blend(&mut self, x: i32, y: i32, color: u32, amount: f32) {
        if x >= 0 && y >= 0 && (x as usize) < self.columns && (y as usize) < self.rows {
            let cell = &mut self.cells[y as usize * self.columns + x as usize];
            *cell = light::mix(*cell, color, amount);
        }
    }
}

pub struct PixelValley {
    canvas: Canvas,
    land: Land,
    pixels: Vec<u8>,
    seconds: f32,
}

impl PixelValley {
    /// Image size for a window.
    pub fn size_for(width: f32, height: f32) -> (u32, u32) {
        let cells = |length: f32| (length.max(1.) / CELL).ceil() as u32;
        let columns = cells(width).clamp(*CELLS.start(), *CELLS.end());
        let rows = (columns as f32 * height.max(1.) / width.max(1.)).round() as u32;
        let rows = rows.clamp(*CELLS.start(), *CELLS.end());
        (columns * DETAIL as u32, rows * DETAIL as u32)
    }

    /// `width` and `height` come from `size_for`. `hour` goes from 0 to 24.
    pub fn new(width: u32, height: u32, hour: f32) -> Self {
        let (columns, rows) = (width as usize / DETAIL, height as usize / DETAIL);
        let mut valley = Self {
            canvas: Canvas::new(columns, rows),
            land: Land::new(columns, rows),
            pixels: vec![255; width as usize * height as usize * 4],
            seconds: 0.,
        };
        valley.step(0., hour);
        valley
    }

    pub fn size(&self) -> (u32, u32) {
        ((self.canvas.columns * DETAIL) as u32, (self.canvas.rows * DETAIL) as u32)
    }

    /// Opaque pixels in BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn step(&mut self, elapsed: f32, hour: f32) {
        self.seconds += elapsed;
        let light = Light::at(hour);
        light.sky(&mut self.canvas, hour, self.seconds);
        life::sky(&mut self.canvas, &light, self.seconds);
        self.land.draw(&mut self.canvas, &light);
        life::ground(&mut self.canvas, &self.land, &light, self.seconds);
        self.enlarge();
    }

    fn enlarge(&mut self) {
        let line = self.canvas.columns * DETAIL * 4;
        let rows = self.canvas.cells.chunks_exact(self.canvas.columns.max(1));
        for (cells, block) in rows.zip(self.pixels.chunks_exact_mut(line * DETAIL)) {
            let (first, others) = block.split_at_mut(line);
            for (cell, wide) in cells.iter().zip(first.chunks_exact_mut(DETAIL * 4)) {
                let [_, red, green, blue] = cell.to_be_bytes();
                for pixel in wide.chunks_exact_mut(4) {
                    pixel.copy_from_slice(&[blue, green, red, 255]);
                }
            }
            for other in others.chunks_exact_mut(line) {
                other.copy_from_slice(first);
            }
        }
    }
}

/// A number from 0 to 1 that is always the same for the same place.
pub(self) fn chance(x: i32, y: i32, salt: u32) -> f32 {
    let mut value = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ salt.wrapping_mul(0xc2b2_ae3d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x2c1b_3c6d);
    value ^= value >> 12;
    value = value.wrapping_mul(0x297a_2d39);
    value ^= value >> 15;
    value as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valley(hour: f32) -> PixelValley {
        let (width, height) = PixelValley::size_for(1200., 820.);
        PixelValley::new(width, height, hour)
    }

    fn brightness(valley: &PixelValley) -> u64 {
        valley.pixels.chunks_exact(4).flat_map(|pixel| &pixel[..3]).map(|value| u64::from(*value)).sum()
    }

    #[test]
    fn cells_stay_whole_and_the_image_has_a_limit() {
        assert_eq!(PixelValley::size_for(1200., 820.), (900, 615));
        assert_eq!(PixelValley::size_for(3840., 2160.), (1440, 810));
        assert_eq!(PixelValley::size_for(0., 0.), (3, 3));
        for size in [(1., 900.), (900., 1.), (40., 30.), (5000., 200.)] {
            let (width, height) = PixelValley::size_for(size.0, size.1);
            let mut valley = PixelValley::new(width, height, 21.);
            valley.step(0.1, 12.);
            assert_eq!(valley.size(), (width, height));
            assert_eq!(valley.pixels().len(), width as usize * height as usize * 4);
        }
    }

    #[test]
    fn the_night_is_darker_and_the_ends_of_the_day_meet() {
        assert!(brightness(&valley(0.)) * 2 < brightness(&valley(12.)));
        assert_eq!(valley(0.).pixels, valley(24.).pixels);
    }

    #[test]
    fn it_moves_only_as_time_goes_by() {
        let mut valley = valley(12.);
        let before = valley.pixels.clone();
        valley.step(0., 12.);
        assert_eq!(valley.pixels, before);
        valley.step(1., 12.);
        assert_ne!(valley.pixels, before);
    }
}
