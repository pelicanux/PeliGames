//! The picture of a game for what `artwork` cannot draw: as an image to paint by hand, sharp or
//! out of focus.
use super::artwork::{Source, generic_image, load_source_image};
use gpui::*;
use image::imageops::{self, FilterType};
use std::sync::Arc;

/// A blurred picture is prepared this much smaller: enlarged, it is as soft and weighs nothing.
const REDUCTION: u32 = 4;
/// How far the blur reaches, as a part of the shortest side.
const BLUR: f32 = 0.05;

#[derive(Clone)]
pub(crate) struct Picture(Option<Source>);

impl Picture {
    /// Without a `source` it is the picture of the games that have none.
    pub fn new(source: Option<&str>, width: f32, height: f32, banner: bool) -> Self {
        Self(Source::new(source, width, height, banner))
    }

    pub fn sharp(&self, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
        match &self.0 {
            Some(source) => source.load(window, cx)?.ok(),
            None => generic_image().use_render_image(window, cx),
        }
    }

    pub fn blurred(&self, window: &mut Window, cx: &mut App) -> Option<Arc<RenderImage>> {
        window.use_asset::<BlurredArtwork>(self.0.as_ref()?, cx)?
    }
}

struct BlurredArtwork;

impl Asset for BlurredArtwork {
    type Source = Source;
    type Output = Option<Arc<RenderImage>>;

    fn load(
        source: Source,
        _: &mut App,
    ) -> impl std::future::Future<Output = Self::Output> + Send + 'static {
        async move { blur(&*load_source_image(&source).ok()?) }
    }
}

fn blur(picture: &RenderImage) -> Option<Arc<RenderImage>> {
    let size = picture.size(0);
    let (width, height) = (size.width.0 as u32, size.height.0 as u32);
    let pixels = image::RgbaImage::from_raw(width, height, picture.as_bytes(0)?.to_vec())?;
    let (width, height) = ((width / REDUCTION).max(1), (height / REDUCTION).max(1));
    let small = imageops::resize(&pixels, width, height, FilterType::Triangle);
    let soft = imageops::blur(&small, (width.min(height) as f32 * BLUR).max(0.5));
    Some(Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(soft)])))
}

#[cfg(test)]
mod tests {
    use super::{RenderImage, blur};

    #[test]
    fn a_blurred_picture_is_smaller_and_loses_its_edges() {
        let half = image::RgbaImage::from_fn(80, 120, |x, _| {
            let ink = if x < 40 { 0 } else { 255 };
            image::Rgba([ink, ink, ink, 255])
        });
        let picture = RenderImage::new(smallvec::smallvec![image::Frame::new(half)]);
        let soft = blur(&picture).unwrap();
        assert_eq!((soft.size(0).width.0, soft.size(0).height.0), (20, 30));
        let row: Vec<_> = soft.as_bytes(0).unwrap()[..80].iter().step_by(4).copied().collect();
        assert!(row[0] < 20 && row[19] > 235 && row[9] > 40 && row[10] < 215, "{row:?}");
    }
}
