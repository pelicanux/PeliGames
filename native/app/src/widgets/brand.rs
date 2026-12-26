//! Brand artwork rasterized at the window's device scale.
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

const ARTWORK: &[u8] = include_bytes!("../../assets/shell/peligames.svg");

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tint {
    Hue(i32),
    Monochrome,
}

thread_local! {
    static CACHE: RefCell<BTreeMap<(u32, Tint, u32), Arc<RenderImage>>> = RefCell::new(BTreeMap::new());
}

pub fn logo(logical_size: f32) -> Img {
    display_logo(logical_size, false, 4)
}

pub(crate) fn dock_logo(logical_size: f32) -> Img {
    display_logo(logical_size, false, 6)
}

pub fn monochrome_logo(logical_size: f32) -> Img {
    display_logo(logical_size, true, 4)
}

fn display_logo(logical_size: f32, monochrome: bool, supersampling: u32) -> Img {
    img(move |window: &mut Window, cx: &mut App| {
        let physical = (logical_size * window.scale_factor()).ceil().max(1.) as u32;
        let tint = if monochrome {
            Tint::Monochrome
        } else {
            Tint::Hue(crate::widgets::palette(cx).brand_hue)
        };
        let key = (physical, tint, supersampling);
        Some(CACHE.with(|cache| {
            if let Some(image) = cache.borrow().get(&key) {
                return Ok(image.clone());
            }
            let image = rasterize(cx, physical, tint, supersampling)?;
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
    physical: u32,
    tint: Tint,
    supersampling: u32,
) -> Result<Arc<RenderImage>, ImageCacheError> {
    // Prefilter the SVG before displaying it at the window's device resolution.
    let edge = DevicePixels((physical * supersampling) as i32);
    let pixmap = cx
        .svg_renderer()
        .render_pixmap(ARTWORK, SvgSize::Size(size(edge, edge)))?;
    let pixels = image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.take())
        .ok_or_else(|| {
            ImageCacheError::from(anyhow::anyhow!("Invalid titlebar logo dimensions"))
        })?;
    let mut pixels = image::imageops::resize(
        &pixels,
        physical,
        physical,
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
    if let Tint::Hue(hue) = tint
        && hue != 0
    {
        pixels = image::imageops::huerotate(&pixels, hue);
    }
    for pixel in pixels.chunks_exact_mut(4) {
        if tint == Tint::Monochrome {
            let gray = (0.2126 * f32::from(pixel[0])
                + 0.7152 * f32::from(pixel[1])
                + 0.0722 * f32::from(pixel[2]))
            .round() as u8;
            pixel[..3].fill(gray);
        }
        pixel.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new(smallvec::smallvec![
        image::Frame::new(pixels)
    ])))
}
