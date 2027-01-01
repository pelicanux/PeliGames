//! Brand artwork rasterized at the window's device scale.
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

/// The drawings of the brand.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Artwork {
    /// The play with the pelican, alone.
    Play,
    /// In white, with the pelican cut out: for what is too small for colors.
    Solid,
    /// It over the stripes, in a circle.
    RoundBlue,
    RoundLight,
}

impl Artwork {
    fn svg(self) -> &'static [u8] {
        match self {
            Self::Play => include_bytes!("../../assets/shell/peligames.svg"),
            Self::Solid => include_bytes!("../../assets/shell/peligames-solid.svg"),
            Self::RoundBlue => include_bytes!("../../assets/shell/peligames-round-blue.svg"),
            Self::RoundLight => include_bytes!("../../assets/shell/peligames-round-light.svg"),
        }
    }
}

thread_local! {
    static CACHE: RefCell<BTreeMap<(Artwork, u32, i32, u32, u32), Arc<RenderImage>>> = RefCell::new(BTreeMap::new());
}

pub fn logo(logical_size: f32) -> Img {
    display_logo(Artwork::Play, logical_size, 4, None)
}

/// The same in `points` by `points` squares, as in a screen of few dots.
pub fn pixel_logo(logical_size: f32, points: u32) -> Img {
    display_logo(Artwork::Play, logical_size, 4, Some(points))
}

/// The one in a circle, which keeps its colors in every theme.
pub(crate) fn round_logo(light: bool, logical_size: f32) -> Img {
    let artwork = if light { Artwork::RoundLight } else { Artwork::RoundBlue };
    display_logo(artwork, logical_size, 6, None)
}

pub fn solid_logo(logical_size: f32) -> Img {
    display_logo(Artwork::Solid, logical_size, 4, None)
}

fn display_logo(
    artwork: Artwork,
    logical_size: f32,
    supersampling: u32,
    points: Option<u32>,
) -> Img {
    img(move |window: &mut Window, cx: &mut App| {
        let physical = (logical_size * window.scale_factor()).ceil().max(1.) as u32;
        let hue = match artwork {
            Artwork::Play => crate::widgets::palette(cx).brand_hue,
            _ => 0,
        };
        let key = (artwork, physical, hue, supersampling, points.unwrap_or(0));
        Some(CACHE.with(|cache| {
            if let Some(image) = cache.borrow().get(&key) {
                return Ok(image.clone());
            }
            let image = rasterize(cx, artwork, physical, hue, supersampling, points)?;
            let mut cache = cache.borrow_mut();
            // Keep a few sizes and monitor scales without evicting the active frame's logos.
            if cache.len() >= 16 {
                cache.clear();
            }
            cache.insert(key, image.clone());
            Ok(image)
        }))
    })
    .size(px(logical_size))
    .flex_shrink_0()
    .object_fit(ObjectFit::Contain)
}

fn rasterize(
    cx: &App,
    artwork: Artwork,
    physical: u32,
    hue: i32,
    supersampling: u32,
    points: Option<u32>,
) -> Result<Arc<RenderImage>, ImageCacheError> {
    let drawn = points.unwrap_or(physical).clamp(1, physical);
    // Prefilter the SVG before displaying it at the window's device resolution.
    let edge = DevicePixels((drawn * supersampling) as i32);
    let pixmap = cx
        .svg_renderer()
        .render_pixmap(artwork.svg(), SvgSize::Size(size(edge, edge)))?;
    let pixels = image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.take())
        .ok_or_else(|| {
            ImageCacheError::from(anyhow::anyhow!("Invalid titlebar logo dimensions"))
        })?;
    let mut pixels = image::imageops::resize(
        &pixels,
        drawn,
        drawn,
        image::imageops::FilterType::Lanczos3,
    );
    // Filtering stays premultiplied to avoid dark fringes; GPUI RenderImage
    // expects straight BGRA, matching its own SVG image loader.
    for pixel in pixels.chunks_exact_mut(4) {
        if pixel[3] > 0 {
            let alpha = pixel[3] as f32 / 255.;
            for channel in &mut pixel[..3] {
                *channel = (*channel as f32 / alpha).min(255.).round() as u8;
            }
        }
    }
    if hue != 0 {
        pixels = image::imageops::huerotate(&pixels, hue);
    }
    if drawn < physical {
        let side = drawn * (physical / drawn).max(1);
        pixels = image::imageops::resize(&pixels, side, side, image::imageops::FilterType::Nearest);
    }
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(smallvec::smallvec![
        image::Frame::new(pixels)
    ])))
}
