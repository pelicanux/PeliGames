//! Easing curves and positions shared by the native animations.
use gpui::{Pixels, px};

/// The CSS `cubic-bezier(x1, y1, x2, y2)` timing function.
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    if t <= 0. {
        return 0.;
    }
    if t >= 1. {
        return 1.;
    }
    let sample = |a: f32, b: f32, u: f32| {
        let inv = 1. - u;
        3. * inv * inv * u * a + 3. * inv * u * u * b + u * u * u
    };
    let (mut low, mut high) = (0_f32, 1_f32);
    for _ in 0..12 {
        let middle = 0.5 * (low + high);
        if sample(x1, x2, middle) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    sample(y1, y2, 0.5 * (low + high))
}

/// The nearest position made of whole device pixels, where images are sharp and the only kind
/// layout can give.
pub fn whole_pixel(value: Pixels, scale_factor: f32) -> Pixels {
    px((f32::from(value) * scale_factor).round() / scale_factor)
}
