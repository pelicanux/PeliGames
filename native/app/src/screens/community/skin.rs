//! How the community looks: its own green terminal, or the theme of the launcher.
//!
//! The screens keep naming the colors of the terminal; `ink` gives the one to draw with.
use super::crt;
use crate::{
    state::Shell,
    widgets::{
        theme::{Palette, mix_rgb, palette},
        typography,
    },
};
use gpui::{App, Context, Hsla, Rgba, hsla, rgb, rgba};
use std::cell::Cell;

/// The body face has wider letters than the one of the terminal.
const LETTERS: f32 = 0.9;
const RED: u32 = 0xd83c3e;

thread_local! {
    /// The theme of the launcher, when the community follows it. Set for each drawing.
    static THEME: Cell<Option<Palette>> = const { Cell::new(None) };
}

pub fn wear(follows_launcher: bool, cx: &App) {
    THEME.set(follows_launcher.then(|| palette(cx)));
}

pub fn is_terminal() -> bool {
    THEME.get().is_none()
}

/// The color to draw with in the place of one of the terminal.
pub fn ink(color: u32) -> Rgba {
    rgb(tone(color))
}

/// The same, for a color with its opacity at the end.
pub fn ink_a(color: u32) -> Rgba {
    rgba(tone(color >> 8) << 8 | color & 0xff)
}

pub fn tone(color: u32) -> u32 {
    THEME.get().map_or(color, |theme| translate(color, &theme))
}

pub fn lettering() -> &'static str {
    if is_terminal() { crt::CRT_FONT } else { typography::BODY }
}

pub fn code_lettering() -> &'static str {
    if is_terminal() { crt::MONO_FONT } else { typography::BODY }
}

/// How much smaller the letters are than in the terminal.
pub fn letters() -> f32 {
    if is_terminal() { 1. } else { LETTERS }
}

/// Without the marks of a terminal around a text: `> name`, `# profile` and `[save]`.
pub fn words(text: String) -> String {
    if is_terminal() {
        return text;
    }
    let bare = ["> ", "# ", "// "]
        .into_iter()
        .find_map(|mark| text.strip_prefix(mark))
        .or_else(|| text.strip_prefix('[')?.strip_suffix(']'));
    let Some(bare) = bare else { return text };
    let mut letters = bare.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// The same color for the same person, dark enough over a light theme.
pub fn user_color(user_id: &str) -> Hsla {
    let hash = user_id.chars().fold(0u32, |hash, ch| hash.wrapping_mul(31).wrapping_add(ch as u32));
    let light = THEME.get().is_some_and(|theme| theme.light);
    hsla((hash % 360) as f32 / 360., 0.48, if light { 0.36 } else { 0.64 }, 1.)
}

fn translate(color: u32, theme: &Palette) -> u32 {
    match color {
        0x000000 | 0xffffff | crt::CRT_RED_LIVE | crt::CRT_RED_LEAVE => return color,
        crt::CRT_PRESENCE_IDLE | crt::CRT_PRESENCE_DND => return color,
        crt::CRT_LINK => return if theme.light { mix_rgb(theme.accent, theme.text, 0.2) } else { color },
        crt::LCD_TEXT => return theme.text,
        crt::LCD_SUBTEXT => return theme.muted,
        crt::LCD_BORDER | crt::LCD_FRAME => return theme.border,
        _ => {}
    }
    let [_, r, g, b] = color.to_be_bytes().map(f32::from);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let green = (g - r).max(0.) / 255.;
    if r >= g || color == crt::CRT_YELLOW {
        // Warnings and dangers keep their meaning.
        return if most <= 80. {
            mix_rgb(theme.surface, RED, 0.14)
        } else if theme.light {
            mix_rgb(color, if b * 1.2 < g { 0x7a5600 } else { 0x9c1622 }, 0.9)
        } else {
            color
        };
    }
    if most <= 64. {
        // What is behind: the darkest is the window, the greener the closer to the accent.
        let base = if most <= 16. {
            mix_rgb(theme.surface, theme.background, 0.7)
        } else {
            mix_rgb(theme.surface, theme.text, (most - 16.) / 510.)
        };
        return mix_rgb(base, theme.accent, (green - 0.03).max(0.) * 2.5);
    }
    if most <= 112. {
        return mix_rgb(theme.border, theme.accent, green);
    }
    if (most - least) / most >= 0.4 {
        return theme.accent;
    }
    match most as u32 {
        0..=145 => mix_rgb(theme.muted, theme.surface, 0.15),
        146..=192 => theme.muted,
        _ => theme.text,
    }
}

impl Shell {
    /// A text of the community in the lettering of its look.
    pub(super) fn matrix_text(&self, section: &str, key: &str) -> String {
        words(self.i18n.section(section, key))
    }

    pub(crate) fn follow_launcher_theme(&mut self, follows: bool, cx: &mut Context<Self>) {
        let mut next = self.preferences.clone();
        next.matrix.launcher_theme = follows;
        let _ = self.services.save_preferences(&next);
        self.preferences = next;
        wear(follows, cx);
        let size = self.preferences.scale * letters();
        let community = &self.community;
        let mut fields = vec![
            (community.chat.composer.clone(), 16.),
            (community.chat.pending_reason.clone(), 14.),
            (community.channels.create_channel_input.clone(), 15.),
        ];
        fields.extend(community.settings.settings_modal.as_ref().map(|m| (m.name_input.clone(), 15.)));
        for (field, height) in fields {
            field.update(cx, |field, cx| {
                field.compact_font_family = lettering().into();
                field.compact_font_size = height * size;
                cx.notify();
            });
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use peligames_desktop::interface::{Appearance, InterfaceTheme, Preferences};

    fn contrast(a: u32, b: u32) -> f32 {
        let light = |color: u32| {
            let [_, r, g, b] = color.to_be_bytes().map(|channel| {
                let channel = channel as f32 / 255.;
                if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[core::prelude::v1::test]
    fn the_terminal_keeps_its_colors_and_marks() {
        THEME.set(None);
        assert_eq!(tone(crt::CRT_MINT), crt::CRT_MINT);
        assert_eq!(words("[salvar]".into()), "[salvar]");
    }

    #[core::prelude::v1::test]
    fn every_theme_can_be_read() {
        let themes = [
            (InterfaceTheme::Standard, Appearance::Dark),
            (InterfaceTheme::Standard, Appearance::Light),
            (InterfaceTheme::Hackerman, Appearance::Dark),
            (InterfaceTheme::NeonWave, Appearance::Dark),
            (InterfaceTheme::PixelValley, Appearance::Dark),
            (InterfaceTheme::Cartridge, Appearance::Dark),
            (InterfaceTheme::SixteenBits, Appearance::Light),
        ];
        for (theme, appearance) in themes {
            let chosen = Preferences { theme, appearance, ..Default::default() };
            THEME.set(Some(Palette::from_preferences(&chosen, None)));
            for behind in [crt::CRT_FRAME_BG, crt::CRT_STATUS_BG, 0x060a0e, 0x0d151b, 0x14251e] {
                for (text, least) in [
                    (crt::CRT_MINT, 7.),
                    (crt::CRT_TEXT, 7.),
                    (crt::CRT_MUTED, 4.),
                    (crt::CRT_DIM, 3.),
                    (crt::CRT_DANGER_TEXT, 4.),
                    (crt::CRT_YELLOW, 3.5),
                    (crt::CRT_LINK, 3.),
                ] {
                    let reached = contrast(tone(text), tone(behind));
                    assert!(reached >= least, "{theme:?} {text:06x} over {behind:06x}: {reached}");
                }
            }
        }
        assert_eq!(words("[salvar]".into()), "Salvar");
        assert_eq!(words("> ícone".into()), "Ícone");
        assert_eq!(words("Conversa".into()), "Conversa");
        THEME.set(None);
    }
}
