//! The hours of the day: the colors of the sky and of the light over the land.
use super::{Canvas, chance};

pub struct Light {
    top: u32,
    bottom: u32,
    /// Multiplies the colors of the land.
    shade: u32,
    /// From 0 by day to 1 at night.
    pub night: f32,
}

/// Hour, top and bottom of the sky, light over the land and how much of the night there is.
const HOURS: [(f32, u32, u32, u32, f32); 9] = [
    (0., 0x0c1233, 0x2a3266, 0x5a68a8, 1.),
    (5., 0x111a42, 0x3f3f78, 0x6670ac, 1.),
    (6.5, 0x45579c, 0xf6a985, 0xdcb4b8, 0.2),
    (8.5, 0x4596d4, 0xbfe6ee, 0xffffff, 0.),
    (16., 0x4a94cf, 0xcfe6da, 0xfff8ea, 0.),
    (18., 0x5c5ba6, 0xffac66, 0xffc79a, 0.1),
    (19.3, 0x23235a, 0xa4557a, 0x9b84b4, 0.7),
    (20.5, 0x0f1639, 0x353a74, 0x606cac, 1.),
    (24., 0x0c1233, 0x2a3266, 0x5a68a8, 1.),
];
/// Order in which the cells of a 4 by 4 square change from one band of the sky to the next.
const DITHER: [[f32; 4]; 4] =
    [[0., 8., 2., 10.], [12., 4., 14., 6.], [3., 11., 1., 9.], [15., 7., 13., 5.]];
const BANDS: f32 = 14.;
/// Where the sky meets the land.
const HORIZON: f32 = 0.6;
const SUNRISE: f32 = 5.5;
const SUNSET: f32 = 19.;

pub fn mix(from: u32, to: u32, amount: f32) -> u32 {
    let amount = (amount.clamp(0., 1.) * 256.) as i32;
    [16, 8, 0].into_iter().fold(0, |color, shift| {
        let (a, b) = ((from >> shift & 255) as i32, (to >> shift & 255) as i32);
        color | (((a + ((b - a) * amount >> 8)) as u32) << shift)
    })
}

impl Light {
    pub fn at(hour: f32) -> Self {
        let hour = hour.rem_euclid(24.);
        let next = HOURS.iter().position(|(start, ..)| *start > hour).unwrap_or(HOURS.len() - 1);
        let (from, to) = (HOURS[next - 1], HOURS[next]);
        let amount = (hour - from.0) / (to.0 - from.0);
        Self {
            top: mix(from.1, to.1, amount),
            bottom: mix(from.2, to.2, amount),
            shade: mix(from.3, to.3, amount),
            night: from.4 + (to.4 - from.4) * amount,
        }
    }

    /// A color of the land in this light.
    pub fn over(&self, color: u32) -> u32 {
        [16, 8, 0].into_iter().fold(0, |lit, shift| {
            lit | (((color >> shift & 255) * (self.shade >> shift & 255) / 255) << shift)
        })
    }

    pub fn sky(&self, canvas: &mut Canvas, hour: f32, seconds: f32) {
        let horizon = canvas.rows as f32 * HORIZON;
        for y in 0..canvas.rows {
            let band = (y as f32 / horizon).min(1.) * BANDS;
            for x in 0..canvas.columns {
                let step = (band + DITHER[y % 4][x % 4] / 16.).floor() / BANDS;
                canvas.set(x as i32, y as i32, mix(self.top, self.bottom, step));
            }
        }
        self.stars(canvas, horizon, seconds);
        let hour = hour.rem_euclid(24.);
        if (SUNRISE..SUNSET).contains(&hour) {
            let progress = (hour - SUNRISE) / (SUNSET - SUNRISE);
            disc(canvas, progress, 9, [0xfff3b8, 0xffe07a, 0xffd98a]);
        } else {
            let progress = (hour - SUNSET).rem_euclid(24.) / (24. - SUNSET + SUNRISE);
            disc(canvas, progress, 7, [0xf4f1da, 0xd9d8c8, 0xaab4e0]);
        }
    }

    fn stars(&self, canvas: &mut Canvas, horizon: f32, seconds: f32) {
        if self.night < 0.3 {
            return;
        }
        for y in 0..(horizon * 0.85) as i32 {
            for x in 0..canvas.columns as i32 {
                let star = chance(x, y, 1);
                if star > 0.9965 {
                    let pace = 0.6 + chance(x, y, 2);
                    let glow = (seconds * pace + star * 9000.).sin() * 0.3 + 0.6;
                    canvas.blend(x, y, 0xfdf6d8, glow * self.night);
                }
            }
        }
    }
}

/// The sun or the moon on its way from one side to the other.
fn disc(canvas: &mut Canvas, progress: f32, radius: i32, [face, edge, halo]: [u32; 3]) {
    let height = (progress * std::f32::consts::PI).sin();
    let x = (canvas.columns as f32 * (0.08 + 0.84 * progress)) as i32;
    let y = (canvas.rows as f32 * (0.52 - 0.38 * height)) as i32;
    let far = radius * 2;
    for dy in -far..=far {
        for dx in -far..=far {
            let distance = dx * dx + dy * dy;
            if distance <= radius * radius {
                let lit = (dx + 2).pow(2) + (dy + 2).pow(2) <= (radius - 2).pow(2);
                canvas.set(x + dx, y + dy, if lit { face } else { edge });
            } else if distance <= (radius + 4).pow(2) {
                canvas.blend(x + dx, y + dy, halo, 0.28);
            } else if distance <= far * far {
                canvas.blend(x + dx, y + dy, halo, 0.12);
            }
        }
    }
}
