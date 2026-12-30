//! The back of the Cartridge theme: five bands of the colors of the old consoles, that bend over a
//! dark plastic with the ridges where a cartridge is held. A light runs along each band.

pub const FRAME: std::time::Duration = std::time::Duration::from_millis(100);
/// The colors of the bands, from the top.
pub const COLORS: [u32; 5] = [0xe2504f, 0xf2902c, 0xf6c84a, 0x2cb8a0, 0x3f7fe0];

/// A pixel of the image covers this much of the window.
const PIXEL: f32 = 1.5;
const LARGEST: f32 = 1440.;
const PLASTIC: [[f32; 3]; 2] = [[44., 41., 54.], [23., 21., 30.]];
// The sizes are in hundredths of the height.
const BAND: f32 = 5.;
const GAP: f32 = 0.9;
const LEFT_TOP: f32 = 70.;
const RIGHT_TOP: f32 = 16.;
/// How long each bend is.
const BEND: f32 = 16.;
const LIGHT: f32 = 9.;

/// A pixel of a band.
struct Lit {
    at: usize,
    band: usize,
    /// How far it is along the band.
    along: f32,
    cover: f32,
    color: [f32; 3],
}

pub struct RetroStripes {
    size: (u32, u32),
    pixels: Vec<u8>,
    lit: Vec<Lit>,
    seconds: f32,
}

/// The larger of the two, going from one to the other within `bend`.
fn smooth_max(a: f32, b: f32, bend: f32) -> f32 {
    let near = (bend - (a - b).abs()).max(0.) / bend;
    a.max(b) + near * near * near * bend / 6.
}

fn mix(from: [f32; 3], to: [f32; 3], amount: f32) -> [f32; 3] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * amount)
}

fn channels(color: u32) -> [f32; 3] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue].map(f32::from)
}

/// The dark plastic, with the ridges at the end of the top.
fn plastic(x: f32, y: f32, width: f32, height: f32) -> [f32; 3] {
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
        let (width, height) = (width.max(1.), height.max(1.));
        let scale = (1. / PIXEL).min(LARGEST / width.max(height));
        let side = |length: f32| (length * scale).ceil().max(1.) as u32;
        (side(width), side(height))
    }

    /// `width` and `height` come from `size_for`.
    pub fn new(width: u32, height: u32) -> Self {
        let mut stripes = Self {
            size: (width, height),
            pixels: Vec::with_capacity(width as usize * height as usize * 4),
            lit: vec![],
            seconds: 0.,
        };
        let (wide, high) = (width as f32, height as f32);
        for index in 0..width as usize * height as usize {
            let x = (index % width as usize) as f32 + 0.5;
            let y = (index / width as usize) as f32 + 0.5;
            let color = stripes.paint(index, x, y, wide, high);
            let [red, green, blue] = color.map(|value| value.clamp(0., 255.) as u8);
            stripes.pixels.extend([blue, green, red, 255]);
        }
        stripes.step(0.);
        stripes
    }

    /// The color of a pixel without the lights, which is kept when it is of a band.
    fn paint(&mut self, at: usize, x: f32, y: f32, width: f32, height: f32) -> [f32; 3] {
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
                let color = channels(color).map(|value| value * (1.06 - 0.2 * inside / band));
                let along = (x - 0.5 * y) / unit;
                let color = mix(below, color, cover);
                self.lit.push(Lit { at, band: index, along, cover, color });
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
        let lights: [f32; COLORS.len()] = std::array::from_fn(|band| {
            let band = band as f32;
            (self.seconds * (9. + band * 1.3) + band * 37.).rem_euclid(length) - 80.
        });
        for lit in &self.lit {
            let far = (lit.along - lights[lit.band]) / LIGHT;
            let light = 0.5 * (-far * far).exp() * lit.cover;
            let [red, green, blue] =
                mix(lit.color, [255.; 3], light).map(|value| value.clamp(0., 255.) as u8);
            self.pixels[lit.at * 4..lit.at * 4 + 3].copy_from_slice(&[blue, green, red]);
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
        let column = stripes.lit.iter().filter(|lit| lit.at % 300 == 5);
        let mut bands: Vec<_> = column.map(|lit| lit.band).collect();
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
}
