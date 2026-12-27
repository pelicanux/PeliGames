//! Facet texture of the main actions (`button-facets.svg`), darker and clearer at the center.
use gpui::{prelude::*, *};
use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

const ARTWORK: &[u8] = include_bytes!("../../../../public/images/button-facets.svg");
/// Size of the repeated tile, in logical pixels.
const TILE: (u32, u32) = (192, 96);
const OPACITY: f32 = 0.35;

/// Shade over the button color at its center and at its corners.
#[derive(Clone, Copy)]
pub struct Shade {
    pub center: f32,
    pub edge: f32,
}

type Key = (u32, u32, u32, u32);

thread_local! {
    static CACHE: RefCell<BTreeMap<Key, Arc<RenderImage>>> = RefCell::new(BTreeMap::new());
}

/// Fills a positioned button behind its content.
pub fn layer(radius: Pixels, shade: Shade) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            if let Some(image) = texture(bounds.size, window.scale_factor(), shade, cx) {
                let _ = window.paint_image(bounds, Corners::all(radius), image, 0, false);
            }
        },
    )
    .absolute()
    .inset_0()
}

fn texture(size: Size<Pixels>, scale: f32, shade: Shade, cx: &App) -> Option<Arc<RenderImage>> {
    let physical = |length: Pixels| (f32::from(length) * scale).round().max(1.) as u32;
    let key = (
        physical(size.width),
        physical(size.height),
        (scale * 1000.) as u32,
        (shade.center * 1000.) as u32,
    );
    if let Some(image) = CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return Some(image);
    }
    let tile_size = gpui::size(
        DevicePixels((TILE.0 as f32 * scale).round() as i32),
        DevicePixels((TILE.1 as f32 * scale).round() as i32),
    );
    let pixmap = cx
        .svg_renderer()
        .render_pixmap(ARTWORK, SvgSize::Size(tile_size))
        .ok()?;
    let tile = image::RgbaImage::from_raw(pixmap.width(), pixmap.height(), pixmap.take())?;
    let pixels = compose(&tile, key.0, key.1, shade);
    let image = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        pixels
    )]));
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        // Buttons keep their size, so only resizing the window reaches this limit.
        if cache.len() >= 16 {
            cache.clear();
        }
        cache.insert(key, image.clone());
    });
    Some(image)
}

/// `tile` is premultiplied; the result is straight BGRA, as GPUI expects.
fn compose(tile: &image::RgbaImage, width: u32, height: u32, shade: Shade) -> image::RgbaImage {
    image::RgbaImage::from_fn(width, height, |x, y| {
        // An ellipse at the center that reaches the corners, as in CSS.
        let across = (x as f32 + 0.5) / width as f32 * 2. - 1.;
        let down = (y as f32 + 0.5) / height as f32 * 2. - 1.;
        let distance = ((across * across + down * down) / 2.).sqrt().min(1.);
        let dark = shade.center + (shade.edge - shade.center) * distance;
        let mask = ((distance - 0.15) / 0.7).clamp(0., 1.) * OPACITY;
        let facet = tile.get_pixel(x % tile.width(), y % tile.height()).0;
        let facet_alpha = f32::from(facet[3]) / 255. * mask;
        let alpha = facet_alpha + dark * (1. - facet_alpha);
        let channel = |value: u8| {
            if alpha <= 0. {
                0
            } else {
                (f32::from(value) * mask / alpha).min(255.).round() as u8
            }
        };
        image::Rgba([
            channel(facet[2]),
            channel(facet[1]),
            channel(facet[0]),
            (alpha * 255.).round() as u8,
        ])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn the_center_only_has_the_shade_and_the_corners_show_the_facets() {
        let tile = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
        let shade = Shade {
            center: 0.25,
            edge: 0.08,
        };
        let pixels = compose(&tile, 101, 41, shade);
        let center = pixels.get_pixel(50, 20).0;
        assert_eq!(center[..3], [0, 0, 0]);
        assert!((60..=64).contains(&center[3]));
        let corner = pixels.get_pixel(0, 0).0;
        assert!(corner[0] > 200 && corner[3] > center[3]);
    }
}
