//! Colors by hue, as a person chooses them.
use crate::interface::Appearance;
use std::ops::RangeInclusive;

/// The hue goes from 0 to 360, and the others from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

impl Hsv {
    pub fn of(color: u32) -> Self {
        let [r, g, b] = [16, 8, 0].map(|shift| ((color >> shift) & 255) as f32 / 255.);
        let value = r.max(g).max(b);
        let range = value - r.min(g).min(b);
        let hue = if range == 0. {
            0.
        } else if value == r {
            (g - b) / range
        } else if value == g {
            (b - r) / range + 2.
        } else {
            (r - g) / range + 4.
        };
        Self {
            hue: (hue * 60.).rem_euclid(360.),
            saturation: if value == 0. { 0. } else { range / value },
            value,
        }
    }

    pub fn rgb(self) -> u32 {
        let part = |shift: f32| {
            let at = (shift + self.hue / 60.) % 6.;
            let away = at.min(4. - at).clamp(0., 1.);
            ((self.value - self.value * self.saturation * away) * 255.).round() as u32
        };
        part(5.) << 16 | part(3.) << 8 | part(1.)
    }

    /// The closest one that is inside `limits`.
    pub fn within(self, limits: &Limits) -> Self {
        Self {
            saturation: self.saturation.min(limits.saturation),
            value: self.value.clamp(*limits.value.start(), *limits.value.end()),
            ..self
        }
    }
}

/// What can be chosen for something, from no saturation.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    pub saturation: f32,
    pub value: RangeInclusive<f32>,
}

impl Limits {
    pub const ACCENT: Self = Self { saturation: 1., value: 0.3..=1. };

    /// Behind the texts of the launcher, which are light or dark.
    pub fn background(appearance: Appearance) -> Self {
        match appearance {
            Appearance::Dark => Self { saturation: 0.85, value: 0.03..=0.26 },
            Appearance::Light => Self { saturation: 0.16, value: 0.9..=1. },
        }
    }
}

/// The color that is written in `text`, as `#1f9bff` or without the sign.
pub fn parse(text: &str) -> Option<u32> {
    let code = text.trim();
    let code = code.strip_prefix('#').unwrap_or(code);
    let valid = code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_hexdigit());
    valid.then(|| u32::from_str_radix(code, 16).ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_the_same_after_being_taken_apart() {
        for color in [0, 0xffffff, 0xff0000, 0x00ff00, 0x0000ff, 0x169bff, 0xff5fa2, 0x7f8081] {
            assert_eq!(Hsv::of(color).rgb(), color, "{color:06x}");
        }
        assert_eq!(Hsv::of(0xff00ff).hue, 300.);
    }

    #[test]
    fn a_background_always_lets_the_texts_be_read() {
        let chosen = Hsv::of(0xffff00);
        let dark = chosen.within(&Limits::background(Appearance::Dark)).rgb();
        let light = chosen.within(&Limits::background(Appearance::Light)).rgb();
        assert!(Hsv::of(dark).value < 0.27 && Hsv::of(light).value > 0.89);
        assert_eq!(Hsv::of(dark).hue.round(), 60.);
    }

    #[test]
    fn only_a_whole_code_is_a_color() {
        assert_eq!(parse(" #1F9bff "), Some(0x1f9bff));
        assert_eq!(parse("1f9bff"), Some(0x1f9bff));
        for text in ["", "#1f9", "#1f9bfg", "+1f9bf", "#1f9bff0"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
