//! What moves around the picture of a member.
use super::*;

/// A point around the picture.
struct At {
    /// How far from the center. The edge of the picture is at 1.
    far: f32,
    around: f32,
    /// From 0 at the bottom to 1 at the top.
    up: f32,
    /// The width of one point.
    fine: f32,
}

impl At {
    /// How much of a ring of `width` is here.
    fn ring(&self, radius: f32, width: f32) -> f32 {
        let (edge, half) = ((self.far - radius).abs(), width / 2.);
        step(half + self.fine, half - self.fine, edge)
    }

    /// Light that ends softly before the end of the image.
    fn glow(&self, radius: f32, reach: f32) -> f32 {
        (-(self.far - radius).abs() / reach).exp() * step(FRAME_REACH, FRAME_REACH - 0.15, self.far)
    }

    /// 0 over the picture and 1 out of it.
    fn outside(&self) -> f32 {
        step(1. - 1.5 * self.fine, 1. + 0.5 * self.fine, self.far)
    }
}

pub(super) fn draw(motion: Motion, canvas: &mut Canvas, seconds: f64) {
    let unit = canvas.width as f32 / (2. * FRAME_REACH);
    let paint: fn(At, f64) -> (Color, f32) = match motion {
        Motion::Orbit => orbit,
        Motion::BlackHole => black_hole,
        Motion::Psychedelic => psychedelic,
        Motion::Aura => aura,
    };
    canvas.fill(|x, y| {
        let (x, y) = (x / unit - FRAME_REACH, y / unit - FRAME_REACH);
        let far = x.hypot(y);
        if !(0.9..FRAME_REACH).contains(&far) {
            return ([0.; 3], 0.);
        }
        let up = 0.5 - 0.5 * y / far;
        paint(At { far, around: y.atan2(x), up, fine: 1. / unit }, seconds)
    });
    let place = |around: f32, far: f32| {
        [around.cos(), around.sin()].map(|side| (FRAME_REACH + side * far) * unit)
    };
    match motion {
        Motion::Orbit => {
            let planets = [(0., 0.2, 0x9fe8ff, 0x1c4fc0), (0.45, 0.12, 0xffd9a0, 0xb0502a)];
            for (ahead, radius, light, dark) in planets {
                let [x, y] = place(angle(seconds, ORBIT) + ahead * TAU, ORBIT_RADIUS);
                canvas.ball(x, y, radius * unit, color(light), color(dark));
            }
        }
        Motion::Aura => {
            // Sparks that go up beside the picture.
            for index in 0..9 {
                let past = (turn(seconds, 1.4 + scattered(index, 0.37) as f64)
                    + scattered(index, 0.618))
                .fract();
                let side = if index % 2 == 0 { 1. } else { -1. };
                let x = side * (1.08 + 0.3 * scattered(index, 0.27));
                let [x, y] = [x, 0.95 - 1.9 * past].map(|at| (FRAME_REACH + at) * unit);
                let radius = (0.05 * unit).max(0.7);
                canvas.spark(x, y, radius, color(0xfff3a8), (past * TAU / 2.).sin());
            }
        }
        _ => {}
    }
}

const ORBIT: f64 = 5.;
const ORBIT_RADIUS: f32 = 1.12;

fn orbit(at: At, seconds: f64) -> (Color, f32) {
    let trail = (at.around / TAU - turn(seconds, ORBIT) + 2.).fract();
    let tint = mix(color(0x26357e), color(0x8fe6ff), trail.powi(3));
    (tint, at.ring(ORBIT_RADIUS, 0.12).max(0.45 * at.glow(ORBIT_RADIUS, 0.11) * at.outside()))
}

fn black_hole(at: At, seconds: f64) -> (Color, f32) {
    let swirl = 0.5 + 0.5 * (at.around * 4. + at.far * 15. - angle(seconds, 1.8)).sin();
    let band = (-((at.far - 1.14) / 0.14).powi(2)).exp() * at.outside();
    let hot = mix(color(0x7a1a4a), color(0xffd27a), swirl.powf(1.4));
    let rim = at.ring(1.03, 0.05);
    (mix(hot, color(0xffe6b0), rim), band.max(rim))
}

fn psychedelic(at: At, seconds: f64) -> (Color, f32) {
    let pace = angle(seconds, 3.);
    let edge = 1.17
        + 0.06 * (at.around * 8. - pace * 2.).sin()
        + 0.03 * (at.around * 5. + pace * 3.).sin();
    let off = (at.far - edge).abs();
    let hue = (at.around / TAU * 2. + 2. + turn(seconds, 1.5) + off * 1.3).fract();
    let line = step(0.1 + at.fine, 0.1 - at.fine, off);
    // Dark up to the picture, for nothing to be seen between them.
    let solid = step(edge + 0.15 + at.fine, edge + 0.15 - at.fine, at.far) * at.outside();
    (mix(color(0x1a0838), vivid(hue), line), solid.max(line * at.outside()))
}

fn aura(at: At, seconds: f64) -> (Color, f32) {
    let flames: f32 = [(7., 1.6), (11., 1.1), (17., 0.8)]
        .iter()
        .map(|(count, period)| {
            (at.around * count + at.far * 8. - angle(seconds, *period)).sin() / count
        })
        .sum();
    let reach = 1.12 + 0.12 * at.up + flames * 0.32 * (0.5 + at.up);
    let fire = step(reach + 0.17, reach - 0.02, at.far);
    let core = step(reach + 0.02, reach - 0.06, at.far);
    let rim = at.ring(1.03, 0.05);
    let tint = mix(mix(color(0xff8a14), color(0xfff0a0), core), [1.; 3], rim);
    (tint, (fire * 0.9 * at.outside()).max(rim))
}
