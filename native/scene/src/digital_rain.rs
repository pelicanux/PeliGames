//! Digital rain of the Hackerman theme, drawn on the CPU into one small image.
//! Values from `InterfaceThemeEffects.tsx`; the caller provides the glyphs and the pace.

pub const GLYPHS: &str = "012345789アカサタナハマヤラワ<>/:{}";
pub const GLYPH_SIZE: f32 = 14.;
pub const TICK: std::time::Duration = std::time::Duration::from_millis(100);
const MAX_WIDTH: u32 = 960;
const COLUMN: u32 = 18;
const WARM_UP: usize = 24;
const FALL: f32 = 0.45;
/// Colors in BGR, the order of the image.
const BASE: [u8; 3] = [5, 9, 2];
const BRIGHT: [u8; 3] = [0x91, 0xbd, 0x83];
const GREEN: [u8; 3] = [0x43, 0x7a, 0x23];
const FADE: f32 = 0.12;

/// Coverage of one glyph; the offset goes from the pen position on the baseline to its top left.
#[derive(Clone, Debug, Default)]
pub struct Glyph {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub coverage: Vec<u8>,
}

pub struct DigitalRain {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
    drops: Vec<f32>,
    glyphs: Vec<Glyph>,
    fade: [[u8; 256]; 3],
    random: Random,
}

impl DigitalRain {
    /// Image size for a window: at most 960 pixels wide, with the proportions of the window.
    pub fn size_for(window_width: f32, window_height: f32) -> (u32, u32) {
        let width = (window_width.max(1.) as u32).clamp(1, MAX_WIDTH);
        let height = (width as f32 * window_height.max(1.) / window_width.max(1.)).round();
        (width, (height as u32).max(1))
    }

    pub fn new(width: u32, height: u32, glyphs: Vec<Glyph>, seed: u64) -> Self {
        let mut random = Random::new(seed);
        let drops = (0..width.div_ceil(COLUMN))
            .map(|_| random.next() * height as f32 / COLUMN as f32)
            .collect();
        let mut pixels = vec![255; width as usize * height as usize * 4];
        for pixel in pixels.chunks_exact_mut(4) {
            pixel[..3].copy_from_slice(&BASE);
        }
        let fade = BASE.map(|base| {
            std::array::from_fn(|value| {
                (value as f32 + (base as f32 - value as f32) * FADE).round() as u8
            })
        });
        let mut rain = Self {
            width,
            height,
            pixels,
            drops,
            glyphs,
            fade,
            random,
        };
        for _ in 0..WARM_UP {
            rain.step();
        }
        rain
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Opaque pixels in BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn step(&mut self) {
        for pixel in self.pixels.chunks_exact_mut(4) {
            for (value, fade) in pixel.iter_mut().zip(&self.fade) {
                *value = fade[*value as usize];
            }
        }
        for column in 0..self.drops.len() {
            let drop = self.drops[column];
            let glyph = (self.random.next() * self.glyphs.len() as f32) as usize;
            let color = if column % 7 == 0 { BRIGHT } else { GREEN };
            let baseline = drop * COLUMN as f32;
            self.draw(glyph, column as i32 * COLUMN as i32, baseline, color);
            self.drops[column] = if baseline > self.height as f32 && self.random.next() > 0.975 {
                -self.random.next() * 20.
            } else {
                drop + FALL
            };
        }
    }

    fn draw(&mut self, glyph: usize, x: i32, baseline: f32, color: [u8; 3]) {
        let Some(glyph) = self.glyphs.get(glyph) else {
            return;
        };
        if glyph.width == 0 {
            return;
        }
        let (left, top) = (x + glyph.left, baseline.round() as i32 + glyph.top);
        for (row, coverage) in glyph.coverage.chunks_exact(glyph.width as usize).enumerate() {
            let y = top + row as i32;
            if y < 0 || y >= self.height as i32 {
                continue;
            }
            for (offset, &coverage) in coverage.iter().enumerate() {
                let x = left + offset as i32;
                if coverage == 0 || x < 0 || x >= self.width as i32 {
                    continue;
                }
                let start = (y as usize * self.width as usize + x as usize) * 4;
                for (value, target) in self.pixels[start..start + 3].iter_mut().zip(color) {
                    let mixed = *value as u32 * (255 - coverage as u32)
                        + target as u32 * coverage as u32;
                    *value = ((mixed + 127) / 255) as u8;
                }
            }
        }
    }
}

/// xorshift64*: enough for a visual effect, without a dependency.
struct Random(u64);
impl Random {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    /// A value in `[0, 1)`.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glyphs() -> Vec<Glyph> {
        vec![Glyph {
            left: 1,
            top: -8,
            width: 6,
            coverage: vec![255; 48],
        }]
    }

    fn total(rain: &DigitalRain) -> u64 {
        rain.pixels().iter().map(|&value| value as u64).sum()
    }

    #[test]
    fn image_follows_the_window_up_to_the_original_limit() {
        assert_eq!(DigitalRain::size_for(1200., 820.), (960, 656));
        assert_eq!(DigitalRain::size_for(800., 600.), (800, 600));
        assert_eq!(DigitalRain::size_for(0., 0.), (1, 1));
    }

    #[test]
    fn rain_starts_populated_moves_and_stays_opaque() {
        let mut rain = DigitalRain::new(360, 240, glyphs(), 7);
        assert_eq!(rain.drops.len(), 20);
        let first = rain.pixels().to_vec();
        let bright = |pixels: &[u8]| pixels.chunks_exact(4).filter(|p| p[1] > 60).count();
        assert!(bright(&first) > 0, "the warm-up must leave visible glyphs");
        rain.step();
        assert_ne!(first, rain.pixels());
        assert!(rain.pixels().chunks_exact(4).all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn one_column_in_seven_is_bright() {
        let mut rain = DigitalRain::new(18 * 8, 200, glyphs(), 3);
        rain.pixels.fill(0);
        rain.drops.fill(5.);
        rain.step();
        let pixel = |column: usize| {
            let start = ((90 - 4) * rain.width as usize + column * 18 + 3) * 4;
            [rain.pixels[start + 2], rain.pixels[start + 1], rain.pixels[start]]
        };
        assert_eq!(pixel(0), [0x83, 0xbd, 0x91]);
        assert_eq!(pixel(1), [0x23, 0x7a, 0x43]);
        assert_eq!(pixel(7), [0x83, 0xbd, 0x91]);
    }

    #[test]
    fn trails_fade_towards_the_background() {
        let mut rain = DigitalRain::new(180, 120, Vec::new(), 1);
        rain.pixels.fill(255);
        let before = total(&rain);
        for _ in 0..60 {
            rain.step();
        }
        assert!(total(&rain) < before / 2);
    }

    #[test]
    fn drops_return_to_the_top_after_leaving_the_image() {
        let mut rain = DigitalRain::new(180, 60, glyphs(), 11);
        for _ in 0..4000 {
            rain.step();
            assert!(rain.drops.iter().all(|drop| *drop < 400.));
        }
    }

    /// Reports the cost of a step; run with `--ignored --nocapture`.
    #[test]
    #[ignore = "measurement"]
    fn measure_step() {
        let mut rain = DigitalRain::new(960, 656, glyphs(), 5);
        let start = std::time::Instant::now();
        for _ in 0..200 {
            rain.step();
        }
        println!("digital rain step: {:?}", start.elapsed() / 200);
    }
}
