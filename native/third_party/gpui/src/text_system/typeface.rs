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

impl GlyphMask {
    /// One mask with all the others in their places.
    fn joined(masks: &[Self]) -> Option<Self> {
        let left = masks.iter().map(|mask| mask.origin.x).min()?;
        let top = masks.iter().map(|mask| mask.origin.y).min()?;
        let right = masks.iter().map(|mask| mask.origin.x + mask.size.width as i32).max()?;
        let bottom = masks.iter().map(|mask| mask.origin.y + mask.size.height as i32).max()?;
        let (width, height) = ((right - left) as usize, (bottom - top) as usize);
        let mut coverage = vec![0u8; width * height];
        for mask in masks.iter().filter(|mask| mask.size.width > 0) {
            let (x, y) = ((mask.origin.x - left) as usize, (mask.origin.y - top) as usize);
            let rows = mask.coverage.chunks_exact(mask.size.width as usize);
            for (row, source) in rows.take(mask.size.height as usize).enumerate() {
                let start = (y + row) * width + x;
                for (target, value) in coverage[start..].iter_mut().zip(source) {
                    *target = (*target).max(*value);
                }
            }
        }
        Some(Self {
            origin: Point { x: left, y: top },
            size: crate::Size { width: width as u32, height: height as u32 },
            coverage,
        })
    }
}

/// A line of text that was rasterized.
#[derive(Clone, Debug, PartialEq)]
pub struct LineMask {
    /// In device pixels, from the beginning of the line on the baseline.
    pub mask: GlyphMask,
    /// How far the line goes above the baseline.
    pub ascent: Pixels,
    /// How far the line goes below the baseline.
    pub descent: Pixels,
}

impl WindowTextSystem {
    /// Rasterizes a line without painting it, `scale` times as large as its layout. Returns
    /// `None` for a line without letters or with a glyph that has colors of its own.
    pub fn line_mask(&self, text: &str, font: Font, size: Pixels, scale: f32) -> Result<Option<LineMask>> {
        let run = TextRun {
            len: text.len(),
            font,
            color: crate::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = self.layout_line(text, size, &[run], None);
        let mut masks = Vec::new();
        for run in &line.runs {
            for glyph in &run.glyphs {
                if glyph.is_emoji {
                    return Ok(None);
                }
                let params = RenderGlyphParams {
                    font_id: run.font_id,
                    glyph_id: glyph.id,
                    font_size: line.font_size,
                    subpixel_variant: Point::default(),
                    scale_factor: scale,
                    is_emoji: false,
                };
                let pen = glyph.position.map(|offset| (f32::from(offset) * scale).round() as i32);
                if let Some(mut mask) = self.rasterized(&params)? {
                    mask.origin = mask.origin + pen;
                    masks.push(mask);
                }
            }
        }
        Ok(GlyphMask::joined(&masks).map(|mask| LineMask {
            mask,
            ascent: line.ascent,
            descent: line.descent,
        }))
    }

    fn rasterized(&self, params: &RenderGlyphParams) -> Result<Option<GlyphMask>> {
        let bounds: Bounds<DevicePixels> = self.raster_bounds(params)?;
        if bounds.is_empty() {
            return Ok(None);
        }
        let (size, coverage) = self.rasterize_glyph(params)?;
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
        self.rasterized(&params)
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
    fn masks_are_joined_in_their_places() {
        let mask = |x, y, value| GlyphMask {
            origin: Point { x, y },
            size: crate::Size { width: 1, height: 1 },
            coverage: vec![value],
        };
        let joined = GlyphMask::joined(&[mask(3, -2, 10), mask(5, -1, 20)]).unwrap();
        assert_eq!(joined.origin, Point { x: 3, y: -2 });
        assert_eq!(joined.size, crate::Size { width: 3, height: 2 });
        assert_eq!(joined.coverage, [10, 0, 0, 0, 0, 20]);
        assert_eq!(GlyphMask::joined(&[]), None);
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
