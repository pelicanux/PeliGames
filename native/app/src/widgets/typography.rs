//! Body and code faces matching the original CSS root (`Inter`, fallback `Noto Sans` / `Noto Sans Mono`).
//! Keep the brand's Jersey 10 and explicitly monospaced editors independent.
use super::theme::{Palette, Theme};
use gpui::{
    App, Font, FontWeight, LineFragment, Pixels, SharedString, TypefaceOverride, div, font,
    prelude::*, px,
};
use peligames_desktop::interface::InterfaceTheme;

pub const BODY: &str = "Inter Web";
pub const CODE: &str = "Noto Sans Mono";
/// The brand, all text of the Hackerman and Pixel Valley themes and the titles of Cartridge and 16 Bits.
pub const RETRO: &str = "Jersey 10";
/// The titles of the Neon Wave theme.
pub const WAVE: &str = "Oxanium";

/// Changes the lettering of the whole application to that of the active theme.
pub fn follow(colors: &Palette, cx: &mut App) {
    let same = cx.try_global::<Theme>().is_some_and(|Theme(current)| {
        current.theme == colors.theme && current.text_scale == colors.text_scale
    });
    if same {
        return;
    }
    let scale = colors.text_scale.max(0.1);
    let rule = match colors.theme {
        InterfaceTheme::Standard => None,
        InterfaceTheme::Hackerman | InterfaceTheme::PixelValley => Some(TypefaceOverride::new(move |requested, size| {
            retro(requested, f32::from(size) / scale)
                .map(|(font, size)| (font, px(size * scale)))
        })),
        InterfaceTheme::NeonWave => Some(TypefaceOverride::new(move |requested, size| {
            wave(requested, f32::from(size) / scale).map(|font| (font, size))
        })),
        InterfaceTheme::Cartridge | InterfaceTheme::SixteenBits => Some(TypefaceOverride::new(move |requested, size| {
            label(requested, f32::from(size) / scale).map(|font| (font, size * LABEL))
        })),
    };
    cx.text_system().set_typeface_override(rule);
    cx.refresh_windows();
}

/// Everything in Jersey 10, without bold, except text that asks for it with its own size.
/// The sizes in hackerman.css go by HTML tag; here the size and the weight tell secondary text
/// (`small`, `span`), headings and everything else apart.
fn retro(requested: &Font, size: f32) -> Option<(Font, f32)> {
    if requested.family == RETRO {
        return None;
    }
    let size = if size <= 12. {
        18.
    } else if heading(requested, size) {
        size.max(22.)
    } else {
        size.max(20.)
    };
    Some((font(RETRO), size))
}

/// Oxanium for the headings, as neonWave.css does for `h1` to `h3`. Other elements ask for it
/// with `display`.
fn wave(requested: &Font, size: f32) -> Option<Font> {
    (requested.family == BODY && heading(requested, size)).then(|| Font {
        family: WAVE.into(),
        ..requested.clone()
    })
}

/// The letters of Jersey 10 are smaller than the ones of the same size in the body face.
const LABEL: f32 = 1.25;

/// Jersey 10 for the headings, as on the label of a cartridge. The rest stays easy to read.
fn label(requested: &Font, size: f32) -> Option<Font> {
    (requested.family == BODY && heading(requested, size)).then(|| font(RETRO))
}

fn heading(font: &Font, size: f32) -> bool {
    size >= 15. && font.weight >= FontWeight::SEMIBOLD
}

/// The face of titles, navigation and library controls: Oxanium in Neon Wave.
pub fn display(cx: &App) -> &'static str {
    if super::palette(cx).theme == InterfaceTheme::NeonWave {
        WAVE
    } else {
        BODY
    }
}

/// `text` in at most `lines` lines of `width`, the last one with an ellipsis when it does not fit.
/// The clamp of GPUI does not count the room that wrapping leaves at the end of the lines, and cuts
/// the last one in the middle of a letter.
pub fn clamp(
    text: &str,
    lines: usize,
    width: Pixels,
    size: Pixels,
    weight: FontWeight,
    cx: &App,
) -> Vec<SharedString> {
    let mut wrapper = cx.text_system().line_wrapper(Font { weight, ..font(BODY) }, size);
    let breaks: Vec<_> = wrapper
        .wrap_line(&[LineFragment::text(text)], width)
        .take(lines.saturating_sub(1))
        .map(|boundary| boundary.ix)
        .collect();
    let mut start = 0;
    let mut clamped: Vec<SharedString> = Vec::new();
    for end in breaks {
        clamped.push(text[start..end].trim().to_owned().into());
        start = end;
    }
    let last = text[start..].trim().to_owned().into();
    clamped.push(wrapper.truncate_line(last, width, "…", &mut Vec::new()));
    clamped
}

/// `letter-spacing`, which GPUI text does not have: one element per character.
pub fn spaced(text: &str, spacing: f32) -> impl IntoElement + use<> {
    let letters: Vec<_> = characters(text)
        .map(|character| div().mr(px(spacing)).child(character))
        .collect();
    div().flex().children(letters)
}

/// The characters of `text`, each for an element of its own. A lone space would have no width.
pub fn characters(text: &str) -> impl Iterator<Item = SharedString> {
    text.chars()
        .map(|character| if character == ' ' { '\u{a0}' } else { character })
        .map(|character| character.to_string().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn retro_text_uses_the_original_sizes_and_no_bold() {
        let size = |weight, size| {
            let requested = Font { weight, ..font(BODY) };
            let (face, size) = retro(&requested, size).unwrap();
            assert_eq!(face, font(RETRO));
            size
        };
        assert_eq!(size(FontWeight::NORMAL, 11.), 18.);
        assert_eq!(size(FontWeight::BOLD, 12.), 18.);
        assert_eq!(size(FontWeight::SEMIBOLD, 13.), 20.);
        assert_eq!(size(FontWeight::NORMAL, 15.), 20.);
        assert_eq!(size(FontWeight::SEMIBOLD, 15.), 22.);
        assert_eq!(size(FontWeight::BOLD, 28.), 28.);
        assert!(retro(&font(RETRO), 30.).is_none(), "the brand keeps its size");
    }

    #[core::prelude::v1::test]
    fn cartridge_changes_only_the_headings() {
        assert_eq!(label(&font(BODY).bold(), 18.), Some(font(RETRO)));
        assert_eq!(label(&font(BODY), 18.), None);
        assert_eq!(label(&font(BODY).bold(), 13.), None);
    }

    #[core::prelude::v1::test]
    fn neon_wave_changes_only_the_headings() {
        assert_eq!(wave(&font(BODY).bold(), 18.).unwrap().family, WAVE);
        assert!(wave(&font(BODY), 18.).is_none());
        assert!(wave(&font(BODY).bold(), 13.).is_none());
        assert!(wave(&font(RETRO).bold(), 30.).is_none());
    }
}
