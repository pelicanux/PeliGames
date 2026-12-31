//! The name written over the label of a generic cover. While the cover is lifted it is part of
//! the picture, so that it tilts and shines with the plastic.
use crate::{
    scene_bridge::CoverSurface,
    widgets::{palette, typography},
};
use gpui::*;
use peligames_desktop::interface::InterfaceTheme;
use peligames_scene::{CoverLabel, GenericArt, LABEL_INSET};
use std::sync::Arc;

/// The size of the letters and how far from the top of the cover they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LabelText {
    pub letters: f32,
    pub top: f32,
}

impl LabelText {
    pub(crate) fn library(scale: f32) -> Self {
        Self { letters: 13. * scale, top: 16. * scale }
    }

    pub(crate) fn details(width: f32, height: f32, scale: f32) -> Self {
        Self { letters: (width * 0.09).clamp(8., 14.) * scale, top: height * 0.07 }
    }

    /// The full-screen mode writes the name below the cover.
    pub(crate) fn of(surface: CoverSurface, width: f32, scale: f32) -> Option<Self> {
        match surface {
            CoverSurface::Library => Some(Self::library(scale)),
            CoverSurface::Details => Some(Self::details(width, width * 1.5, scale)),
            CoverSurface::FullScreen => None,
        }
    }
}

#[derive(Clone, PartialEq)]
struct Request {
    name: SharedString,
    text: LabelText,
    width: f32,
    theme: InterfaceTheme,
}

/// The last label that was drawn: the pointer asks for the same one at each movement.
#[derive(Default)]
pub(crate) struct LabelCache(Option<(Request, Option<Arc<CoverLabel>>)>);

impl LabelCache {
    /// The label for a cover of `width`, or nothing when the interface has to write the name.
    pub(crate) fn get(
        &mut self,
        name: &str,
        text: LabelText,
        width: f32,
        cx: &App,
    ) -> Option<Arc<CoverLabel>> {
        let request =
            Request { name: name.to_owned().into(), text, width, theme: palette(cx).theme };
        if let Some((_, label)) = self.0.as_ref().filter(|(last, _)| *last == request) {
            return label.clone();
        }
        let label = draw(&request, cx).map(Arc::new);
        self.0 = Some((request, label.clone()));
        label
    }
}

fn draw(request: &Request, cx: &App) -> Option<CoverLabel> {
    let Request { name, text, width, .. } = request;
    let scale = GenericArt::COVER.0 as f32 / width.max(1.);
    let size = px(text.letters);
    let font = Font { weight: FontWeight::BOLD, ..font(typography::BODY) };
    let system = WindowTextSystem::new(cx.text_system().clone());
    let room = px(width * (1. - 2. * LABEL_INSET));
    let shown =
        system.line_wrapper(font.clone(), size).truncate_line(name.clone(), room, "…", &mut vec![]);
    let line = system.line_mask(&shown, font, size, scale).ok()??;
    // The interface centers the letters in the height of their line.
    let height = TextStyle::default().line_height.to_pixels(size.into(), px(16.));
    let baseline = px(text.top) + (height - line.ascent - line.descent) / 2. + line.ascent;
    Some(CoverLabel {
        left: (width * LABEL_INSET * scale).round() as i32 + line.mask.origin.x,
        top: (f32::from(baseline) * scale).round() as i32 + line.mask.origin.y,
        width: line.mask.size.width,
        coverage: line.mask.coverage,
    })
}
