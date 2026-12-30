//! The back of the Cartridge theme: five bands of the colors of the old consoles, that bend over a
//! dark plastic with the ridges where a cartridge is held. A light runs along each band.
use crate::paint::{self, Color, mix};
use std::ops::Range;

pub const FRAME: std::time::Duration = std::time::Duration::from_millis(100);
/// The colors of the bands, from the top.
pub const COLORS: [u32; 5] = [0xe2504f, 0xf2902c, 0xf6c84a, 0x2cb8a0, 0x3f7fe0];

const PLASTIC: [Color; 2] = [[44., 41., 54.], [23., 21., 30.]];
// The sizes are in hundredths of the height.
const BAND: f32 = 5.;
const GAP: f32 = 0.9;
const LEFT_TOP: f32 = 70.;
const RIGHT_TOP: f32 = 16.;
/// How long each bend is.
const BEND: f32 = 16.;
const LIGHT: f32 = 9.;

/// How far from its middle a light is still seen.
const REACH: f32 = LIGHT * 2.7;

/// A pixel of a band.
struct Lit {
    at: usize,
    /// How far it is along the band.
    along: f32,
    cover: f32,
    color: Color,
}

pub struct RetroStripes {
    size: (u32, u32),
    pixels: Vec<u8>,
    /// The pixels of each band, by how far they are along it.
    lit: [Vec<Lit>; COLORS.len()],
    /// The ones that the light of each band is over.
    under: [Range<usize>; COLORS.len()],
    seconds: f32,
}

/// The larger of the two, going from one to the other within `bend`.
fn smooth_max(a: f32, b: f32, bend: f32) -> f32 {
    let near = (bend - (a - b).abs()).max(0.) / bend;
    a.max(b) + near * near * near * bend / 6.
}

/// The dark plastic, with the ridges at the end of the top.
fn plastic(x: f32, y: f32, width: f32, height: f32) -> Color {
    let unit = height / 100.;
    let ridge = match (y / unit).rem_euclid(5.) {
        light if light < 0.5 => 14.,
        shade if shade < 1.2 => -9.,
        _ => 0.,
    };
    let inside = ((x - width) / unit + 26.).clamp(0., 1.) * (62. - y / unit).clamp(0., 1.);
    mix(PLASTIC[0], PLASTIC[1], y / height).map(|value| value + ridge * inside)
}

impl RetroStripes {
    /// Image size for a window.
    pub fn size_for(width: f32, height: f32) -> (u32, u32) {
        paint::size_for(width, height)
    }

    /// `width` and `height` come from `size_for`.
    pub fn new(width: u32, height: u32) -> Self {
        let mut stripes = Self {
            size: (width, height),
            pixels: Vec::with_capacity(width as usize * height as usize * 4),
            lit: Default::default(),
            under: Default::default(),
            seconds: 0.,
        };
        let (wide, high) = (width as f32, height as f32);
        for index in 0..width as usize * height as usize {
            let x = (index % width as usize) as f32 + 0.5;
            let y = (index / width as usize) as f32 + 0.5;
            let color = stripes.paint(index, x, y, wide, high);
            stripes.pixels.extend(paint::pixel(color));
        }
        for band in &mut stripes.lit {
            band.sort_unstable_by(|a, b| a.along.total_cmp(&b.along));
        }
        stripes.step(0.);
        stripes
    }

    /// The color of a pixel without the lights, which is kept when it is of a band.
    fn paint(&mut self, at: usize, x: f32, y: f32, width: f32, height: f32) -> Color {
        let unit = height / 100.;
        let slope = (y - LEFT_TOP * unit + x - width * 0.3) / 2_f32.sqrt();
        let bend = BEND * unit;
        // How far it is under the top of the first band.
        let down = smooth_max(y - LEFT_TOP * unit, slope, bend);
        let down = -smooth_max(-down, RIGHT_TOP * unit - y, bend);
        let (band, gap) = (BAND * unit, GAP * unit);
        let half = (band * 5. + gap * 4.) / 2.;
        let shadow = 1. - ((down - half - 1.2 * unit).abs() / (half + 2.5 * unit)).min(1.);
        let below = plastic(x, y, width, height).map(|v| v * (1. - 0.45 * (shadow * 4.).min(1.)));
        for (index, color) in COLORS.into_iter().enumerate() {
            let inside = down - index as f32 * (band + gap);
            let cover = (inside + 0.5).clamp(0., 1.) * (band - inside + 0.5).clamp(0., 1.);
            if cover > 0. {
                let color = paint::color(color).map(|value| value * (1.06 - 0.2 * inside / band));
                let along = (x - 0.5 * y) / unit;
                let color = mix(below, color, cover);
                self.lit[index].push(Lit { at, along, cover, color });
                return color;
            }
        }
        below
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Opaque pixels in BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn step(&mut self, elapsed: f32) {
        self.seconds += elapsed;
        let length = self.size.0 as f32 / self.size.1 as f32 * 100. + 160.;
        for (index, band) in self.lit.iter().enumerate() {
            let place = index as f32;
            let light = (self.seconds * (9. + place * 1.3) + place * 37.).rem_euclid(length) - 80.;
            let first = band.partition_point(|lit| lit.along < light - REACH);
            let last = band.partition_point(|lit| lit.along <= light + REACH);
            let before = std::mem::replace(&mut self.under[index], first..last);
            // Where it was goes back to the color of the band.
            for lit in &band[before] {
                let pixel = paint::pixel(lit.color);
                self.pixels[lit.at * 4..lit.at * 4 + 4].copy_from_slice(&pixel);
            }
            for lit in &band[first..last] {
                let far = (lit.along - light) / LIGHT;
                let light = 0.5 * (-far * far).exp() * lit.cover;
                let pixel = paint::pixel(mix(lit.color, [255.; 3], light));
                self.pixels[lit.at * 4..lit.at * 4 + 4].copy_from_slice(&pixel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_image_fits_any_window_and_has_a_limit() {
        assert_eq!(RetroStripes::size_for(1200., 900.), (800, 600));
        assert_eq!(RetroStripes::size_for(3840., 2160.), (1440, 810));
        for (width, height) in [(0., 0.), (1., 900.), (900., 1.), (40., 30.)] {
            let (width, height) = RetroStripes::size_for(width, height);
            let mut stripes = RetroStripes::new(width, height);
            stripes.step(0.5);
            assert_eq!(stripes.size(), (width, height));
            assert_eq!(stripes.pixels().len(), width as usize * height as usize * 4);
        }
    }

    #[test]
    fn every_band_is_seen_in_its_order() {
        let stripes = RetroStripes::new(300, 200);
        let mut bands = vec![];
        for (band, lit) in stripes.lit.iter().enumerate() {
            bands.extend(lit.iter().filter(|lit| lit.at % 300 == 5).map(|lit| (lit.at, band)));
        }
        bands.sort_unstable();
        let mut bands: Vec<_> = bands.into_iter().map(|(_, band)| band).collect();
        bands.dedup();
        assert_eq!(bands, [0, 1, 2, 3, 4]);
    }

    #[test]
    fn the_lights_move_only_as_time_goes_by() {
        let mut stripes = RetroStripes::new(300, 200);
        let before = stripes.pixels.clone();
        stripes.step(0.);
        assert_eq!(stripes.pixels, before);
        stripes.step(1.);
        assert_ne!(stripes.pixels, before);
    }

    #[test]
    fn a_light_leaves_nothing_where_it_was() {
        let mut stripes = RetroStripes::new(300, 200);
        for _ in 0..90 {
            stripes.step(0.7);
        }
        let mut again = RetroStripes::new(300, 200);
        again.step(stripes.seconds);
        assert_eq!(stripes.pixels, again.pixels);
    }
}
