//! Sizes of the full-screen mode, drawn for 1280×800 and enlarged for bigger screens.
use gpui::{Pixels, Size, px};

/// Space around the content.
pub(super) const MARGIN: f32 = 40.;
pub(super) const HEADER: f32 = 76.;
pub(super) const HINTS: f32 = 42.;
pub(super) const TITLE: f32 = 28.;
pub(super) const SECTION: f32 = 20.;
pub(super) const BODY: f32 = 17.;
pub(super) const CAPTION: f32 = 16.;
/// No text of this mode is smaller.
pub(super) const SMALL: f32 = 14.;
/// Smallest height of something that can be chosen.
pub(super) const CONTROL: f32 = 56.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Metrics {
    pub width: f32,
    pub height: f32,
    /// The scale of this mode. The one in the settings belongs to the window.
    pub scale: f32,
}

impl Metrics {
    pub fn new(screen: Size<Pixels>) -> Self {
        let (width, height) = (f32::from(screen.width), f32::from(screen.height));
        Self {
            width,
            height,
            scale: (width / 1280.).min(height / 800.).max(0.8),
        }
    }

    /// Of the bar over a screen of the window and of the top of the details: they grow with the
    /// screen, but leave the room to the page.
    pub fn visit_scale(&self) -> f32 {
        self.scale.min(1.5)
    }

    pub fn of(&self, base: f32) -> f32 {
        base * self.scale
    }

    pub fn px(&self, base: f32) -> Pixels {
        px(self.of(base))
    }

    /// Height between the header and the hints.
    pub fn body_height(&self) -> f32 {
        (self.height - self.of(HEADER + HINTS)).max(1.)
    }

    pub fn content_width(&self) -> f32 {
        (self.width - 2. * self.of(MARGIN)).max(1.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn the_scale_follows_the_tightest_side_and_has_a_floor() {
        for (width, height, scale) in [
            (1280., 800., 1.),
            (1920., 1080., 1.35),
            (3840., 2160., 2.7),
            (3440., 1440., 1.8),
            (960., 640., 0.8),
        ] {
            let metrics = Metrics::new(size(px(width), px(height)));
            assert!((metrics.scale - scale).abs() < 0.001, "{width}x{height}: {metrics:?}");
        }
    }
}
