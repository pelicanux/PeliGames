//! The moving image behind each exclusive theme, computed away from the interface thread.
use gpui::*;
use peligames_desktop::interface::InterfaceTheme;
use peligames_scene::{
    digital_rain::{self, DigitalRain, Glyph},
    game_pad::{self, GamePad},
    neon_wave::{self, NeonWave},
    pixel_valley::{self, PixelValley},
    retro_stripes::{self, RetroStripes},
};
use std::{sync::Arc, time::Duration};

pub(super) enum Animation {
    Rain(DigitalRain),
    Wave(NeonWave),
    Valley(PixelValley),
    Stripes(RetroStripes),
    Pad(GamePad),
}

/// Everything one frame depends on besides the previous one.
pub(super) struct Frame {
    pub theme: InterfaceTheme,
    pub viewport: (f32, f32),
    pub elapsed: Duration,
    /// Reduced motion: only the first image is drawn.
    pub still: bool,
    pub wave: neon_wave::Input,
    pub glyphs: Arc<[Glyph]>,
    /// Local time, from 0 to 24.
    pub hour: f32,
}

impl Frame {
    /// Draws over the previous image, or starts again when it does not fit.
    pub fn draw(&self, previous: Option<Animation>) -> Option<Animation> {
        let (width, height) = image_size(self.theme, self.viewport)?;
        match self.theme {
            InterfaceTheme::Standard => None,
            InterfaceTheme::Hackerman => Some(Animation::Rain(match previous {
                Some(Animation::Rain(mut rain)) if rain.size() == (width, height) => {
                    if !self.still {
                        rain.step();
                    }
                    rain
                }
                _ => DigitalRain::new(width, height, self.glyphs.to_vec(), seed()),
            })),
            InterfaceTheme::NeonWave => {
                let mut wave = match previous {
                    Some(Animation::Wave(wave)) if wave.size() == (width, height) => wave,
                    Some(Animation::Wave(wave)) => wave.resized(width, height),
                    _ => NeonWave::new(width, height),
                };
                if self.still {
                    wave.silence();
                    wave.step(0., self.wave);
                } else {
                    wave.step(self.elapsed.as_secs_f32(), self.wave);
                }
                Some(Animation::Wave(wave))
            }
            InterfaceTheme::PixelValley => Some(Animation::Valley(match previous {
                Some(Animation::Valley(mut valley)) if valley.size() == (width, height) => {
                    if !self.still {
                        valley.step(self.elapsed.as_secs_f32().min(1.), self.hour);
                    }
                    valley
                }
                _ => PixelValley::new(width, height, self.hour),
            })),
            InterfaceTheme::Cartridge => Some(Animation::Stripes(match previous {
                Some(Animation::Stripes(mut stripes)) if stripes.size() == (width, height) => {
                    if !self.still {
                        stripes.step(self.elapsed.as_secs_f32().min(1.));
                    }
                    stripes
                }
                _ => RetroStripes::new(width, height),
            })),
            InterfaceTheme::SixteenBits => Some(Animation::Pad(match previous {
                Some(Animation::Pad(mut pad)) if pad.size() == (width, height) => {
                    if !self.still {
                        pad.step(self.elapsed.as_secs_f32().min(1.));
                    }
                    pad
                }
                _ => GamePad::new(width, height),
            })),
        }
    }
}

impl Animation {
    pub fn size(&self) -> (u32, u32) {
        match self {
            Self::Rain(rain) => rain.size(),
            Self::Wave(wave) => wave.size(),
            Self::Valley(valley) => valley.size(),
            Self::Stripes(stripes) => stripes.size(),
            Self::Pad(pad) => pad.size(),
        }
    }

    /// Whether the last frame is another image than the one before it.
    pub fn changed(&self) -> bool {
        match self {
            Self::Pad(pad) => pad.changed(),
            _ => true,
        }
    }

    pub fn pixels(&self) -> &[u8] {
        match self {
            Self::Rain(rain) => rain.pixels(),
            Self::Wave(wave) => wave.pixels(),
            Self::Valley(valley) => valley.pixels(),
            Self::Stripes(stripes) => stripes.pixels(),
            Self::Pad(pad) => pad.pixels(),
        }
    }
}

pub(super) fn image_size(theme: InterfaceTheme, (width, height): (f32, f32)) -> Option<(u32, u32)> {
    match theme {
        InterfaceTheme::Standard => None,
        InterfaceTheme::Hackerman => Some(DigitalRain::size_for(width, height)),
        InterfaceTheme::NeonWave => Some(NeonWave::size_for(width, height)),
        InterfaceTheme::PixelValley => Some(PixelValley::size_for(width, height)),
        InterfaceTheme::Cartridge => Some(RetroStripes::size_for(width, height)),
        InterfaceTheme::SixteenBits => Some(GamePad::size_for(width, height)),
    }
}

pub(super) fn interval(theme: InterfaceTheme) -> Duration {
    match theme {
        InterfaceTheme::NeonWave => neon_wave::FRAME,
        InterfaceTheme::PixelValley => pixel_valley::FRAME,
        InterfaceTheme::Cartridge => retro_stripes::FRAME,
        InterfaceTheme::SixteenBits => game_pad::FRAME,
        InterfaceTheme::Hackerman | InterfaceTheme::Standard => digital_rain::TICK,
    }
}

fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |elapsed| elapsed.as_nanos() as u64)
}

pub(super) fn rain_glyphs(window: &Window) -> Arc<[Glyph]> {
    digital_rain::GLYPHS
        .chars()
        .map(|character| {
            let mask = window.text_system().glyph_mask(
                character,
                font(crate::widgets::typography::RETRO),
                px(digital_rain::GLYPH_SIZE),
            );
            mask.ok().flatten().map_or_else(Glyph::default, |mask| Glyph {
                left: mask.origin.x,
                top: mask.origin.y,
                width: mask.size.width,
                coverage: mask.coverage,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(theme: InterfaceTheme, viewport: (f32, f32), still: bool) -> Frame {
        Frame {
            theme,
            viewport,
            still,
            elapsed: Duration::from_millis(300),
            wave: neon_wave::Input {
                intensity: 0.55,
                reaction: 0.4,
                levels: [0.; 3],
                tint: None,
            },
            glyphs: Arc::from([Glyph {
                left: 0,
                top: -8,
                width: 8,
                coverage: vec![255; 64],
            }]),
            hour: 12.,
        }
    }

    #[core::prelude::v1::test]
    fn reduced_motion_repeats_the_same_image() {
        for theme in [
            InterfaceTheme::Hackerman,
            InterfaceTheme::NeonWave,
            InterfaceTheme::PixelValley,
            InterfaceTheme::Cartridge,
        ] {
            let still = frame(theme, (300., 200.), true);
            let first = still.draw(None).unwrap();
            let pixels = first.pixels().to_vec();
            let second = still.draw(Some(first)).unwrap();
            assert_eq!(pixels, second.pixels(), "{theme:?}");
            let moving = frame(theme, (300., 200.), false).draw(Some(second)).unwrap();
            assert_ne!(pixels, moving.pixels(), "{theme:?}");
        }
    }

    #[core::prelude::v1::test]
    fn a_new_window_size_or_theme_starts_an_image_that_fits() {
        let rain = frame(InterfaceTheme::Hackerman, (300., 200.), false).draw(None);
        let resized = frame(InterfaceTheme::Hackerman, (400., 200.), false).draw(rain);
        assert_eq!(resized.as_ref().unwrap().size(), (400, 200));
        let wave = frame(InterfaceTheme::NeonWave, (400., 200.), false).draw(resized);
        assert!(matches!(wave, Some(Animation::Wave(_))));
        assert!(frame(InterfaceTheme::Standard, (400., 200.), false).draw(wave).is_none());
    }

    #[core::prelude::v1::test]
    fn the_pad_is_still_for_a_while_before_its_buttons_go_down() {
        let pad = frame(InterfaceTheme::SixteenBits, (300., 200.), false);
        let first = pad.draw(None).unwrap();
        let pixels = first.pixels().to_vec();
        let drawn = pad.draw(Some(first)).unwrap();
        assert_eq!(pixels, drawn.pixels());
        let mut before = Some(drawn);
        let moved = (0..60).any(|_| {
            before = pad.draw(before.take());
            before.as_ref().unwrap().pixels() != pixels
        });
        assert!(moved);
    }
}
