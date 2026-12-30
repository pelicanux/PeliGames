//! Tones derived from the accent; same rules as accentTheme.ts, openrgbColor.ts and HACKERMAN_ACCENT.
use super::theme::mix_rgb;
use peligames_desktop::interface::{Accent, Appearance, InterfaceTheme, display_rgb, luminance};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccentTones {
    /// Notes and highlighted text over dark surfaces.
    pub soft: u32,
    /// Filled controls.
    pub button: u32,
    /// Text and icons over the accent.
    pub foreground: u32,
}

impl AccentTones {
    /// `accent` is the color in use, already adjusted for the synced lights and the appearance.
    pub fn new(
        theme: InterfaceTheme,
        choice: Accent,
        accent: u32,
        appearance: Appearance,
        led: Option<[u8; 3]>,
    ) -> Self {
        if theme == InterfaceTheme::Hackerman {
            return Self {
                soft: 0x8fc69e,
                button: 0x188445,
                foreground: 0xd8f4dd,
            };
        }
        if theme == InterfaceTheme::PixelValley {
            return Self { soft: 0xffdb94, button: 0xe39a35, foreground: 0x2b1a10 };
        }
        if theme == InterfaceTheme::SixteenBits {
            return Self { soft: 0x4a3a86, button: 0x5b4a9c, foreground: 0xffffff };
        }
        if theme == InterfaceTheme::Cartridge {
            return Self { soft: 0xffb08a, button: 0xf2703f, foreground: 0x24100a };
        }
        let light = appearance == Appearance::Light;
        if let Some(led) = led {
            let button = display_rgb(led);
            return Self {
                soft: mix_rgb(accent, if light { 0 } else { 0xffffff }, 0.25),
                button: u32::from_be_bytes([0, button[0], button[1], button[2]]),
                // The better WCAG contrast between white and black.
                foreground: if 1.05 / (luminance(button) + 0.05) > (luminance(button) + 0.05) / 0.05 {
                    0xffffff
                } else {
                    0x000000
                },
            };
        }
        let choice = if theme == InterfaceTheme::NeonWave {
            Accent::Violet
        } else {
            choice
        };
        let dark_text = matches!(
            choice,
            Accent::Orange | Accent::Yellow | Accent::Green | Accent::Blue
        );
        Self {
            soft: if light {
                mix_rgb(choice.color(), 0, 0.4)
            } else {
                mix_rgb(choice.color(), 0xffffff, 0.42)
            },
            button: if dark_text {
                choice.color()
            } else {
                mix_rgb(choice.color(), 0, 0.1)
            },
            foreground: if dark_text { 0x101522 } else { 0xffffff },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tones(theme: InterfaceTheme, choice: Accent, light: bool, led: Option<[u8; 3]>) -> AccentTones {
        let appearance = if light { Appearance::Light } else { Appearance::Dark };
        AccentTones::new(theme, choice, choice.color(), appearance, led)
    }

    #[core::prelude::v1::test]
    fn hackerman_ignores_the_chosen_accent_and_the_lights() {
        let fixed = tones(InterfaceTheme::Hackerman, Accent::Red, false, Some([255, 0, 0]));
        assert_eq!((fixed.soft, fixed.button, fixed.foreground), (0x8fc69e, 0x188445, 0xd8f4dd));
    }

    #[core::prelude::v1::test]
    fn standard_and_neon_wave_follow_the_original_rules() {
        let blue = tones(InterfaceTheme::Standard, Accent::Blue, false, None);
        assert_eq!((blue.soft, blue.button, blue.foreground), (0x78c5ff, 0x169bff, 0x101522));
        let violet = tones(InterfaceTheme::NeonWave, Accent::Blue, false, None);
        assert_eq!((violet.soft, violet.button, violet.foreground), (0xcd9cfa, 0x974dde, 0xffffff));
        let light = tones(InterfaceTheme::Standard, Accent::Blue, true, None);
        assert_eq!(light.soft, 0x0d5d99);
    }

    #[core::prelude::v1::test]
    fn synced_lights_choose_a_readable_foreground() {
        let yellow = tones(InterfaceTheme::Standard, Accent::Blue, false, Some([255, 255, 0]));
        assert_eq!(yellow.foreground, 0x000000);
        let navy = tones(InterfaceTheme::Standard, Accent::Blue, false, Some([0, 0, 200]));
        assert_eq!(navy.foreground, 0xffffff);
    }
}
