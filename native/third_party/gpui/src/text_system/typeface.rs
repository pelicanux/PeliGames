use super::{Font, WindowTextSystem};
use crate::{Bounds, DevicePixels, Pixels, Point, RenderGlyphParams, TextRun};
use anyhow::Result;
use std::sync::Arc;

type Rule = dyn Fn(&Font, Pixels) -> Option<(Font, Pixels)> + Send + Sync;

/// Changes the font and the size of text all over the application, whatever each element asks for.
#[derive(Clone)]
pub struct TypefaceOverride(Arc<Rule>);

impl TypefaceOverride {
    /// `rule` receives the requested font and size, and returns `None` to keep them.
    pub fn new(rule: impl Fn(&Font, Pixels) -> Option<(Font, Pixels)> + Send + Sync + 'static) -> Self {
        Self(Arc::new(rule))
    }

    pub(super) fn apply(&self, font: &Font, size: Pixels) -> (Font, Pixels) {
        (self.0)(font, size).unwrap_or_else(|| (font.clone(), size))
    }

    /// The runs with their new fonts. A line has a single size: the largest one they ask for.
    pub(super) fn apply_to_line(&self, runs: &[TextRun], size: Pixels) -> (Vec<TextRun>, Pixels) {
        let mut largest = None::<Pixels>;
        let runs = runs
            .iter()
            .map(|run| {
                let (font, size) = self.apply(&run.font, size);
                if run.len > 0 {
                    largest = Some(largest.map_or(size, |largest| largest.max(size)));
                }
                TextRun {
                    font,
                    ..run.clone()
                }
            })
            .collect();
        (runs, largest.unwrap_or(size))
    }
}

/// The coverage of a rasterized glyph, one byte per pixel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GlyphMask {
    /// The offset from the pen position, on the baseline, to the top left pixel.
    pub origin: Point<i32>,
    /// The width and height in pixels.
    pub size: crate::Size<u32>,
    /// `width * height` bytes, 255 where the glyph is opaque.
    pub coverage: Vec<u8>,
}

impl WindowTextSystem {
    /// Rasterizes a single character without painting it, for effects that compose their own
    /// images. Font fallback applies. Returns `None` for glyphs without a coverage mask.
    pub fn glyph_mask(&self, character: char, font: Font, size: Pixels) -> Result<Option<GlyphMask>> {
        let text = character.to_string();
        let run = TextRun {
            len: text.len(),
            font,
            color: crate::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = self.layout_line(&text, size, &[run], None);
        let Some((font_id, glyph)) = line
            .runs
            .iter()
            .find_map(|run| run.glyphs.first().map(|glyph| (run.font_id, glyph)))
        else {
            return Ok(None);
        };
        if glyph.is_emoji {
            return Ok(None);
        }
        let params = RenderGlyphParams {
            font_id,
            glyph_id: glyph.id,
            font_size: line.font_size,
            subpixel_variant: Point::default(),
            scale_factor: 1.,
            is_emoji: false,
        };
        let bounds: Bounds<DevicePixels> = self.raster_bounds(&params)?;
        if bounds.is_empty() {
            return Ok(None);
        }
        let (size, coverage) = self.rasterize_glyph(&params)?;
        let size = size.map(|side| side.0.max(0) as u32);
        if coverage.len() < size.width as usize * size.height as usize {
            return Ok(None);
        }
        Ok(Some(GlyphMask {
            origin: bounds.origin.map(|offset| offset.0),
            size,
            coverage,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FontWeight, font, px};

    fn retro() -> TypefaceOverride {
        TypefaceOverride::new(|requested, size| {
            (requested.family != "Retro").then(|| {
                let bold = requested.weight == FontWeight::BOLD;
                (font("Retro"), if bold { size * 2. } else { size + px(4.) })
            })
        })
    }

    fn run(font: Font, len: usize) -> TextRun {
        TextRun {
            len,
            font,
            color: crate::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        }
    }

    #[test]
    fn fonts_the_rule_ignores_are_kept() {
        assert_eq!(retro().apply(&font("Body"), px(10.)), (font("Retro"), px(14.)));
        let brand = font("Retro").bold();
        assert_eq!(retro().apply(&brand, px(30.)), (brand, px(30.)));
    }

    #[test]
    fn a_line_uses_the_largest_size_of_its_runs() {
        let runs = [run(font("Body"), 2), run(font("Body").bold(), 3)];
        let (changed, size) = retro().apply_to_line(&runs, px(10.));
        assert_eq!(size, px(20.));
        assert!(changed.iter().all(|run| run.font == font("Retro")));
        let runs = [run(font("Body"), 2), run(font("Body").bold(), 0)];
        assert_eq!(retro().apply_to_line(&runs, px(10.)).1, px(14.));
        assert_eq!(retro().apply_to_line(&[], px(10.)).1, px(10.));
    }
}
