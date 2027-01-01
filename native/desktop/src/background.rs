//! Standard workspace background from modern.css, composed in CSS paint order.
#[derive(Clone, Copy)]
pub enum Appearance {
    Dark,
    Light,
}
/// Normalized coordinates preserve the CSS ellipse percentages at any aspect ratio.
pub fn sample(
    x: f32,
    y: f32,
    base: [u8; 3],
    accent: [u8; 3],
    appearance: Appearance,
) -> [u8; 4] {
    let (left_alpha, right_alpha) = match appearance {
        Appearance::Dark => (0.18, 0.065),
        Appearance::Light => (0.12, 0.045),
    };
    let left = ((x / 0.70).powi(2) + (y / 0.65).powi(2)).sqrt();
    let right = (((x - 1.) / 0.55).powi(2) + (y / 0.55).powi(2)).sqrt();
    let a_right = right_alpha * (1. - right / 0.70).clamp(0., 1.);
    let a_left = left_alpha * (1. - left / 0.65).clamp(0., 1.);
    let mut out = [0, 0, 0, 255];
    for i in 0..3 {
        let below = base[i] as f32 * (1. - a_right) + accent[i] as f32 * a_right;
        out[i] = (below * (1. - a_left) + accent[i] as f32 * a_left).round() as u8;
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    const DARK: [u8; 3] = [16, 17, 25];
    const LIGHT: [u8; 3] = [244, 245, 249];
    #[test]
    fn original_corner_strengths_and_solid_base_are_preserved() {
        let accent = [249, 115, 22];
        assert_eq!(sample(0., 0., DARK, accent, Appearance::Dark), [58, 35, 24, 255]);
        assert_eq!(sample(1., 0., DARK, accent, Appearance::Dark), [31, 23, 25, 255]);
        assert_eq!(sample(0.5, 1., DARK, accent, Appearance::Dark), [16, 17, 25, 255]);
        assert_eq!(
            sample(0.5, 1., LIGHT, accent, Appearance::Light),
            [244, 245, 249, 255]
        );
    }
    #[test]
    fn gradient_cutoffs_are_relative_to_the_ellipse_not_window_pixels() {
        let accent = [249, 115, 22];
        assert_eq!(
            sample(0., 0.65 * 0.65, DARK, accent, Appearance::Dark),
            [16, 17, 25, 255]
        );
        assert_eq!(
            sample(1., 0.55 * 0.70, DARK, accent, Appearance::Dark),
            [16, 17, 25, 255]
        );
    }
}
