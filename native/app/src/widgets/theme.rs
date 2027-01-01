//! GPUI-wide palette derived from the same appearance and accent settings as ThemeProvider.
use super::accent_tones::AccentTones;
use gpui::*;
use peligames_desktop::{
    color::Hsv,
    interface::{Accent, Appearance, InterfaceTheme, Preferences, Scenery, readable_rgb},
};
#[derive(Clone, Copy)]
pub struct Palette {
    pub theme: InterfaceTheme,
    pub accent: u32,
    pub text_scale: f32,
    pub panel_blur: f32,
    /// For the panels of the pages. Only a picture behind them needs it, as it has a cost.
    pub page_blur: f32,
    pub backdrop_blur: f32,
    pub performance: bool,
    pub brand_hue: i32,
    pub text: u32,
    pub muted: u32,
    pub surface: u32,
    pub border: u32,
    pub background: u32,
    pub card: Rgba,
    pub card2: Rgba,
    pub line: Rgba,
    pub overlay: Rgba,
    /// Covers the animated background of an exclusive theme.
    pub veil: Option<Rgba>,
    pub tones: AccentTones,
    /// Color of the text cursor, when it is not the color of the text.
    pub caret: Option<Rgba>,
    pub light: bool,
    pub opaque: bool,
}
#[derive(Clone, Copy)]
pub struct Theme(pub Palette);
impl Global for Theme {}
impl Palette {
    pub fn from_preferences(p: &Preferences, led: Option<[u8; 3]>) -> Self {
        let appearance = p.theme.own_appearance().unwrap_or(p.appearance);
        let light = appearance == Appearance::Light;
        let mut accent = match p.theme {
            InterfaceTheme::Hackerman => 0x269b54,
            InterfaceTheme::NeonWave => Accent::Violet.color(),
            InterfaceTheme::PixelValley => 0xf0b04a,
            InterfaceTheme::Cartridge => 0xff7a4d,
            // Darker below, as in every light theme.
            InterfaceTheme::SixteenBits => 0x7f67d9,
            InterfaceTheme::Standard => p.accent.color(),
        };
        if light {
            accent = channels(accent, |v| (v as f32 * 0.72).round() as u8);
        }
        let led = led.filter(|_| p.openrgb.enabled && !p.theme.has_fixed_colors());
        // A color of the person is followed in the same way as the one of the lights.
        let own = p.own_color().filter(|_| p.theme == InterfaceTheme::Standard);
        let led = led.or(own.map(|color| {
            let [_, r, g, b] = color.to_be_bytes();
            [r, g, b]
        }));
        if let Some(led) = led {
            accent = readable_rgb(led, appearance);
        }
        let mut brand_hue = match p.theme {
            InterfaceTheme::Hackerman => 120.,
            InterfaceTheme::NeonWave => 275.,
            InterfaceTheme::PixelValley => 35.,
            InterfaceTheme::Cartridge => 15.,
            InterfaceTheme::SixteenBits => 252.,
            _ => match p.accent {
                Accent::Red => 0.,
                Accent::Orange => 35.,
                Accent::Yellow => 65.,
                Accent::Green => 120.,
                Accent::Blue => 210.,
                Accent::Indigo => 240.,
                Accent::Violet => 275.,
            },
        };
        if let Some([r, g, b]) = led {
            let color = Hsv::of(u32::from_be_bytes([0, r, g, b]));
            brand_hue = if color.saturation == 0. { 275. } else { color.hue };
        }
        let opaque = p.windows == 100;
        let (text, muted, surface, border, background, card, card2, line, overlay) = match p.theme {
            InterfaceTheme::Hackerman => {
                let c_base = 0x08160e;
                let c_text = 0xc2ddc9;
                (
                    c_text,
                    0x89aa93,
                    0x08140d,
                    0x487453,
                    0x020905,
                    if opaque { rgb(c_base) } else { rgba(0x08160ec7) },
                    if opaque {
                        rgb(mix_rgb(c_base, c_text, 0.08))
                    } else {
                        rgba(0x0e2418db)
                    },
                    rgba(0x4874534d),
                    if opaque { rgb(0x050c08) } else { rgba(0x04100ae0) },
                )
            }
            InterfaceTheme::NeonWave => {
                let c_base = 0x14152f;
                let c_text = 0xf3dbff;
                (
                    c_text,
                    0xaaa9c5,
                    0x110f24,
                    0x6c4b9e,
                    0x080918,
                    if opaque { rgb(c_base) } else { rgba(0x14152fc0) },
                    if opaque {
                        rgb(mix_rgb(c_base, c_text, 0.08))
                    } else {
                        rgba(0x201a42d6)
                    },
                    rgba(0xbc7ef34d),
                    if opaque { rgb(0x0c0c1d) } else { rgba(0x0c0c1de0) },
                )
            }
            InterfaceTheme::PixelValley => {
                let c_base = 0x3a2618;
                let c_text = 0xfff1d6;
                (
                    c_text,
                    0xf0d9b4,
                    0x352216,
                    0x8a5a33,
                    0x1d130c,
                    if opaque { rgb(c_base) } else { rgba(0x3a2618e0) },
                    if opaque {
                        rgb(mix_rgb(c_base, c_text, 0.08))
                    } else {
                        rgba(0x4b3120ec)
                    },
                    rgba(0xc79a5c66),
                    if opaque { rgb(0x2a1a10) } else { rgba(0x2a1a10e6) },
                )
            }
            InterfaceTheme::Cartridge => {
                let c_base = 0x2b2835;
                let c_text = 0xfff3dc;
                (
                    c_text,
                    0xc3bccf,
                    0x25222e,
                    0x5c586c,
                    0x17151e,
                    if opaque { rgb(c_base) } else { rgba(0x2b2835e0) },
                    if opaque {
                        rgb(mix_rgb(c_base, c_text, 0.08))
                    } else {
                        rgba(0x3a3647ec)
                    },
                    rgba(0x8f8ba255),
                    if opaque { rgb(0x1f1c27) } else { rgba(0x1f1c27e6) },
                )
            }
            InterfaceTheme::SixteenBits => {
                let c_base = 0xdedbe7;
                let c_text = 0x242036;
                (
                    c_text,
                    0x4f4a63,
                    0xe3e1ea,
                    0xa6a2b8,
                    0xc9c6d4,
                    if opaque { rgb(c_base) } else { rgba(0xe6e4eed0) },
                    if opaque {
                        rgb(mix_rgb(c_base, c_text, 0.08))
                    } else {
                        rgba(0xefedf4e6)
                    },
                    rgba(0x6d698266),
                    if opaque { rgb(0xd8d5e2) } else { rgba(0xd8d5e2e6) },
                )
            }
            InterfaceTheme::Standard => (
                if light { 0x141724 } else { 0xf2f3f8 },
                if light { 0x5d6378 } else { 0x9aa1b8 },
                if light { 0xfafbff } else { 0x181b26 },
                if light { 0xdcdde3 } else { 0x2b3040 },
                if light { 0xf4f5f9 } else { 0x101119 },
                if opaque {
                    rgb(if light { 0xf2f3f8 } else { 0x1b1c25 })
                } else {
                    rgba(if light { 0xffffffb8 } else { 0xffffff0b })
                },
                if opaque {
                    let base = if light { 0xf2f3f8 } else { 0x1b1c25 };
                    let text = if light { 0x141724 } else { 0xf2f3f8 };
                    rgb(mix_rgb(base, text, 0.08))
                } else {
                    rgba(if light { 0xfffffff2 } else { 0xffffff14 })
                },
                rgba(if light { 0x1418281a } else { 0xffffff14 }),
                if opaque {
                    rgb(if light { 0xfafbff } else { 0x141520 })
                } else {
                    rgba(if light { 0xfafaffd6 } else { 0x141520c7 })
                },
            ),
        };
        let colors = Self {
            theme: p.theme,
            accent,
            text_scale: 1.,
            performance: false,
            panel_blur: 8. * p.windows as f32 / 50.,
            page_blur: match (p.theme, p.background.kind) {
                (InterfaceTheme::Standard, Scenery::Picture) if !opaque => {
                    20. * p.windows as f32 / 50.
                }
                _ => 0.,
            },
            backdrop_blur: 4. * p.backdrop as f32 / 50.,
            // Same base blue (210deg) as accentTheme.ts / --brand-hue.
            brand_hue: (brand_hue - 210.).round() as i32,
            light,
            opaque,
            text,
            muted,
            surface,
            border,
            background,
            card,
            card2,
            line,
            overlay,
            veil: match p.theme {
                InterfaceTheme::Hackerman => Some(rgba(0x030c07a3)),
                InterfaceTheme::NeonWave => Some(rgba(0x08091838)),
                InterfaceTheme::PixelValley => Some(rgba(0x1a100a85)),
                InterfaceTheme::Cartridge => Some(rgba(0x17151ea6)),
                InterfaceTheme::SixteenBits => Some(rgba(0xd3d0de8c)),
                InterfaceTheme::Standard => None,
            },
            tones: AccentTones::new(p.theme, p.accent, accent, appearance, led),
            caret: (p.theme == InterfaceTheme::Hackerman).then(|| rgb(0x77bd8d)),
        };
        if p.theme == InterfaceTheme::Standard && p.background.kind == Scenery::Color {
            return colors.over(p.background_color(appearance));
        }
        colors
    }

    /// The same palette with every solid surface made from `background`.
    fn over(self, background: u32) -> Self {
        let raised = |part: f32| {
            if self.light {
                mix_rgb(background, 0xffffff, part * 8.)
            } else {
                mix_rgb(background, self.text, part)
            }
        };
        let solid = |part: f32, kept: Rgba| if self.opaque { rgb(raised(part)) } else { kept };
        Self {
            background,
            surface: raised(0.05),
            border: mix_rgb(background, self.text, 0.16),
            card: solid(0.06, self.card),
            card2: solid(0.12, self.card2),
            overlay: Rgba { a: self.overlay.a, ..rgb(raised(0.03)) },
            ..self
        }
    }

    /// Left-to-right gradient stops matching `App.css` `h2` over `.modern-section-title`.
    pub fn section_heading_gradient(&self) -> (u32, u32) {
        let (start, end) = match self.theme {
            InterfaceTheme::Hackerman => (0xc2ddc9, 0x61b87e),
            InterfaceTheme::NeonWave => (0xf9ddf6, 0x7fe5ed),
            InterfaceTheme::PixelValley => (0xfff1d6, 0xffd27a),
            InterfaceTheme::Cartridge => (0xfff3dc, 0xf6c84a),
            InterfaceTheme::SixteenBits => (0x2a2640, 0x5b4a9c),
            InterfaceTheme::Standard => {
                if self.light {
                    (0x1e293b, 0x3e4e63)
                } else {
                    (0xffffff, 0xaaaaaa)
                }
            }
        };
        // Matches WebKitGTK compositing `background-clip: text` over the accent `text-shadow`.
        (
            mix_rgb(start, self.accent, 0.08),
            mix_rgb(end, self.accent, 0.14),
        )
    }
}
fn channels(color: u32, f: impl Fn(u8) -> u8) -> u32 {
    let c = [(color >> 16) as u8, (color >> 8) as u8, color as u8].map(f);
    ((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32
}
/// Applies the saved appearance to every window of the application.
pub fn install(preferences: &peligames_desktop::preferences::Preferences, cx: &mut App) {
    apply(preferences, preferences.interface.theme, None, cx);
}
/// Applies `theme`, which may not be the saved one, with the color of the user's lights if synced.
pub fn apply(
    preferences: &peligames_desktop::preferences::Preferences,
    theme: InterfaceTheme,
    led: Option<[u8; 3]>,
    cx: &mut App,
) -> Palette {
    let mut effective = preferences.interface.clone();
    effective.theme = theme;
    if preferences.reduce_motion {
        effective.windows = 100;
    }
    let mut colors = Palette::from_preferences(&effective, led);
    colors.text_scale = preferences.scale;
    colors.performance = preferences.reduce_motion;
    if preferences.reduce_motion {
        colors.panel_blur = 0.;
        colors.page_blur = 0.;
    }
    super::typography::follow(&colors, cx);
    cx.set_global(Theme(colors));
    cx.set_corner_limit(super::cover_frame::CoverFrame::of(cx).map(|frame| frame.corner()));
    colors
}
pub fn palette(cx: &App) -> Palette {
    cx.try_global::<Theme>().map(|t| t.0).unwrap_or_else(|| {
        Palette::from_preferences(
            &Preferences {
                accent: Accent::Blue,
                ..Default::default()
            },
            None,
        )
    })
}

/// Linearly interpolates two `0xRRGGBB` colors by `t` in `[0.0, 1.0]`.
pub fn mix_rgb(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0., 1.);
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let x = ((a >> shift) & 255) as f32;
        let y = ((b >> shift) & 255) as f32;
        out | (((x + (y - x) * t).round() as u32) << shift)
    })
}

#[cfg(test)]
mod tests {
    use super::{Palette, mix_rgb};
    use peligames_desktop::interface::{Accent, Appearance, Preferences};

    fn channel(rgb: u32, shift: u32) -> u8 {
        ((rgb >> shift) & 255) as u8
    }

    #[core::prelude::v1::test]
    fn section_heading_gradient_follows_accent_and_appearance() {
        let orange = Palette::from_preferences(
            &Preferences {
                accent: Accent::Orange,
                appearance: Appearance::Dark,
                ..Default::default()
            },
            None,
        );
        let blue = Palette::from_preferences(
            &Preferences {
                accent: Accent::Blue,
                appearance: Appearance::Dark,
                ..Default::default()
            },
            None,
        );
        let (o_start, o_end) = orange.section_heading_gradient();
        let (b_start, b_end) = blue.section_heading_gradient();
        assert_ne!(o_start, b_start);
        assert_ne!(o_end, b_end);
        // Dark mode fades from bright white-tinted on the left to muted gray-tinted on the right.
        assert!(channel(o_start, 16) > channel(o_end, 16));
        assert!(channel(o_start, 16) > channel(o_start, 0));
        assert!(channel(b_start, 0) > channel(b_start, 16));

        let light_orange = Palette::from_preferences(
            &Preferences {
                accent: Accent::Orange,
                appearance: Appearance::Light,
                ..Default::default()
            },
            None,
        );
        let light_blue = Palette::from_preferences(
            &Preferences {
                accent: Accent::Blue,
                appearance: Appearance::Light,
                ..Default::default()
            },
            None,
        );
        let (lo_start, lo_end) = light_orange.section_heading_gradient();
        let (lb_start, _) = light_blue.section_heading_gradient();
        assert_ne!(lo_start, lb_start);
        assert!(channel(lo_start, 16) < channel(o_start, 16));
        assert_ne!(lo_start, lo_end);
        assert_eq!(mix_rgb(0x112233, 0x445566, -0.5), 0x112233);
        assert_eq!(mix_rgb(0x112233, 0x445566, 1.5), 0x445566);
    }
}
