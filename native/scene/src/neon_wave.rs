//! Moving lights of the Neon Wave theme, drawn on the CPU into one small image.
//! Formulas from `NeonWaveBackground.tsx`; audio capture and pace belong to the caller.

pub const FRAME: std::time::Duration = std::time::Duration::from_nanos(1_000_000_000 / 30);
const MAX_WIDTH: u32 = 480;
const MAX_HEIGHT: u32 = 360;
const BASE: [f32; 3] = [8., 9., 24.];
const COLORS: [[f32; 3]; 6] = [
    [169., 60., 247.],
    [244., 61., 150.],
    [30., 185., 211.],
    [106., 79., 243.],
    [225., 91., 48.],
    [59., 117., 219.],
];
/// Steps of the radial gradient, indexed by the squared distance to the center.
const STEPS: usize = 1024;

/// How the lights react to the user's settings and to the current sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Input {
    /// 0 to 1.
    pub intensity: f32,
    /// 0 to 1; how much of the sound reaches the lights.
    pub reaction: f32,
    /// Bass, mid and treble levels, 0 to 1.
    pub levels: [f32; 3],
    /// Color of the user's lights, when they are synced.
    pub tint: Option<[u8; 3]>,
}

pub struct NeonWave {
    width: u32,
    height: u32,
    clock: f32,
    bands: [f32; 3],
    pixels: Vec<u8>,
    canvas: Vec<[f32; 3]>,
}

#[derive(Clone, Copy, Debug)]
struct Blob {
    center: [f32; 2],
    radius: f32,
    rotation: f32,
    squash: f32,
    alpha: f32,
}

impl NeonWave {
    pub fn size_for(window_width: f32, window_height: f32) -> (u32, u32) {
        let width = (window_width.max(1.) as u32).clamp(1, MAX_WIDTH);
        let height = (width as f32 * window_height.max(1.) / window_width.max(1.)).round();
        (width, (height as u32).clamp(1, MAX_HEIGHT))
    }

    pub fn new(width: u32, height: u32) -> Self {
        let count = width as usize * height as usize;
        Self {
            width,
            height,
            clock: 0.,
            bands: [0.; 3],
            pixels: vec![255; count * 4],
            canvas: vec![BASE; count],
        }
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Opaque pixels in BGRA.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// Keeps the movement where it was when the window changes size.
    pub fn resized(&self, width: u32, height: u32) -> Self {
        Self {
            clock: self.clock,
            bands: self.bands,
            ..Self::new(width, height)
        }
    }

    /// Forgets the last sound, so the still image does not freeze in the middle of a beat.
    pub fn silence(&mut self) {
        self.bands = [0.; 3];
    }

    pub fn step(&mut self, elapsed: f32, input: Input) {
        let elapsed = elapsed.clamp(0., 0.1);
        self.clock += elapsed;
        for (band, level) in self.bands.iter_mut().zip(input.levels) {
            let level = level * input.reaction;
            let speed = if level > *band { 24. } else { 7. };
            *band += (level - *band) * (1. - (-elapsed * speed).exp());
        }
        self.draw(input.intensity, input.tint);
    }

    fn blob(&self, index: usize, intensity: f32) -> Blob {
        let (w, h) = (self.width as f32, self.height as f32);
        let phase = index as f32 * 1.67;
        let t = self.clock * (0.105 + index as f32 * 0.009);
        let (pulse, beat) = (self.bands[index % 3], self.bands[0]);
        Blob {
            center: [
                w * (0.5
                    + (t + phase).sin() * 0.4
                    + (t * 0.7 + phase).sin() * 0.1
                    + phase.sin() * pulse * 0.045),
                h * (0.5 + (t * 0.83 + phase).cos() * 0.32 + phase.cos() * pulse * 0.045),
            ],
            radius: w.max(h)
                * (0.29 + (t * 0.6 + phase).sin() * 0.04 + pulse * 0.24 + beat * 0.055),
            rotation: (t * 0.4 + phase).sin(),
            squash: 0.75 + (t + phase).sin() * 0.15,
            alpha: (intensity * (0.28 + pulse * 0.95 + beat * 0.18)).min(0.95),
        }
    }

    fn draw(&mut self, intensity: f32, tint: Option<[u8; 3]>) {
        self.canvas.fill(BASE);
        for (index, base) in COLORS.into_iter().enumerate() {
            let blob = self.blob(index, intensity);
            self.screen(blob, tinted(base, index, tint));
        }
        for (pixel, color) in self.pixels.chunks_exact_mut(4).zip(&self.canvas) {
            pixel[0] = (color[2] + 0.5) as u8;
            pixel[1] = (color[1] + 0.5) as u8;
            pixel[2] = (color[0] + 0.5) as u8;
        }
    }

    /// Adds a soft ellipse with the `screen` blend mode.
    fn screen(&mut self, blob: Blob, color: [f32; 3]) {
        let gradient: Vec<[f32; 3]> = (0..=STEPS)
            .map(|step| {
                let distance = (step as f32 / STEPS as f32).sqrt();
                let alpha = gradient_alpha(distance) * blob.alpha;
                // `screen` over an opaque pixel: d + a * s * (1 - d).
                color.map(|channel| channel * alpha / 255.)
            })
            .collect();
        let (sin, cos) = blob.rotation.sin_cos();
        // Half height and half width of the rotated ellipse.
        let reach_x = blob.radius * (cos * cos + (blob.squash * sin).powi(2)).sqrt();
        let reach_y = blob.radius * (sin * sin + (blob.squash * cos).powi(2)).sqrt();
        let range = |center: f32, reach: f32, size: u32| {
            let start = (center - reach).floor().clamp(0., size as f32) as usize;
            let end = (center + reach).ceil().clamp(0., size as f32) as usize;
            start..end
        };
        let columns = range(blob.center[0], reach_x, self.width);
        let scale = STEPS as f32 / (blob.radius * blob.radius);
        for y in range(blob.center[1], reach_y, self.height) {
            let dy = y as f32 + 0.5 - blob.center[1];
            let row = y * self.width as usize;
            let pixels = &mut self.canvas[row + columns.start..row + columns.end];
            for (x, pixel) in columns.clone().zip(pixels) {
                let dx = x as f32 + 0.5 - blob.center[0];
                let along = dx * cos + dy * sin;
                let across = (dy * cos - dx * sin) / blob.squash;
                let distance = (along * along + across * across) * scale;
                if distance >= STEPS as f32 {
                    continue;
                }
                let light = gradient[distance as usize];
                for (value, light) in pixel.iter_mut().zip(light) {
                    *value += light * (255. - *value);
                }
            }
        }
    }
}

/// Color stops of the original gradient: full at the center, 70% at 0.38, nothing at the edge.
fn gradient_alpha(distance: f32) -> f32 {
    if distance < 0.38 {
        1. - 0.3 * distance / 0.38
    } else {
        0.7 * (1. - (distance - 0.38) / 0.62).max(0.)
    }
}

/// The user's lights replace most of each color, and less of it in every other light.
fn tinted(base: [f32; 3], index: usize, tint: Option<[u8; 3]>) -> [f32; 3] {
    let Some(tint) = tint else {
        return base;
    };
    let share = if index % 2 == 0 { 0.9 } else { 0.72 };
    std::array::from_fn(|channel| {
        (tint[channel] as f32 * share + base[channel] * (1. - share)).round()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Input = Input {
        intensity: 0.55,
        reaction: 0.4,
        levels: [0.; 3],
        tint: None,
    };

    fn brightness(wave: &NeonWave) -> u64 {
        let pixels = wave.pixels().chunks_exact(4);
        pixels.map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum()
    }

    #[test]
    fn image_follows_the_window_up_to_the_original_limits() {
        assert_eq!(NeonWave::size_for(1200., 820.), (480, 328));
        assert_eq!(NeonWave::size_for(1000., 2000.), (480, 360));
        assert_eq!(NeonWave::size_for(300., 200.), (300, 200));
    }

    #[test]
    fn gradient_keeps_the_original_stops() {
        assert_eq!(gradient_alpha(0.), 1.);
        assert!((gradient_alpha(0.38) - 0.7).abs() < 1e-6);
        assert!(gradient_alpha(1.).abs() < 1e-6);
    }

    #[test]
    fn lights_move_by_themselves_and_stay_opaque() {
        let mut wave = NeonWave::new(240, 164);
        wave.step(0., QUIET);
        let first = wave.pixels().to_vec();
        for _ in 0..30 {
            wave.step(0.1, QUIET);
        }
        assert_ne!(first, wave.pixels());
        assert!(wave.pixels().chunks_exact(4).all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn sound_brightens_the_lights_only_as_much_as_requested() {
        let play = |reaction| {
            let mut wave = NeonWave::new(240, 164);
            for _ in 0..20 {
                wave.step(1. / 30., Input { reaction, levels: [1.; 3], ..QUIET });
            }
            brightness(&wave)
        };
        assert!(play(1.) > play(0.4));
        assert!(play(0.4) > play(0.));
        let mut quiet = NeonWave::new(240, 164);
        for _ in 0..20 {
            quiet.step(1. / 30., QUIET);
        }
        assert_eq!(play(0.), brightness(&quiet));
    }

    #[test]
    fn intensity_and_synced_lights_change_the_colors() {
        let draw = |input| {
            let mut wave = NeonWave::new(240, 164);
            wave.step(0., input);
            wave.pixels().to_vec()
        };
        let channel = |pixels: &[u8], index: usize| -> u64 {
            pixels.chunks_exact(4).map(|p| p[index] as u64).sum()
        };
        let sum = |pixels: &[u8]| (0..3).map(|index| channel(pixels, index)).sum::<u64>();
        let normal = draw(QUIET);
        assert!(sum(&draw(Input { intensity: 1., ..QUIET })) > sum(&normal));
        let green = draw(Input { tint: Some([0, 255, 0]), ..QUIET });
        assert!(channel(&green, 1) > channel(&green, 0));
        assert!(channel(&green, 1) > channel(&green, 2));
    }

    #[test]
    fn silence_removes_the_last_beat() {
        let loud = Input { reaction: 1., levels: [1.; 3], ..QUIET };
        let mut wave = NeonWave::new(120, 82);
        for _ in 0..10 {
            wave.step(1. / 30., loud);
        }
        assert!(wave.bands[0] > 0.5);
        wave.silence();
        wave.step(0., QUIET);
        assert_eq!(wave.bands, [0.; 3]);
    }

    /// Reports the cost of a frame; run with `--ignored --nocapture`.
    #[test]
    #[ignore = "measurement"]
    fn measure_step() {
        let mut wave = NeonWave::new(480, 328);
        let start = std::time::Instant::now();
        for _ in 0..200 {
            wave.step(1. / 30., Input { levels: [1.; 3], reaction: 1., ..QUIET });
        }
        println!("neon wave frame: {:?}", start.elapsed() / 200);
    }
}
