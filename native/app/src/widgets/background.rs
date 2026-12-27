//! One cached native image for the workspace background of the standard theme.
//! The exclusive themes have their own animated background, in `theme_effects`.
use gpui::*;
use std::sync::Arc;

pub fn standard(palette: super::theme::Palette) -> Arc<RenderImage> {
    let accent = palette.accent;
    const SIZE: u32 = 128;
    let rgb = [(accent >> 16) as u8, (accent >> 8) as u8, accent as u8];
    let mut pixels = image::RgbaImage::new(SIZE, SIZE);
    let inv = 1. / (SIZE - 1) as f32;
    let appearance = if palette.light {
        peligames_desktop::background::Appearance::Light
    } else {
        peligames_desktop::background::Appearance::Dark
    };
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        let u = x as f32 * inv;
        let v = y as f32 * inv;
        let [r, g, b, a] = peligames_desktop::background::sample(u, v, rgb, appearance);
        // RenderImage uses BGRA, matching the existing native image pipeline.
        *pixel = image::Rgba([b, g, r, a]);
    }
    Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        pixels
    )]))
}
pub fn layer(image: Arc<RenderImage>) -> impl IntoElement {
    rounded_layer(image, 16.)
}
pub fn rounded_layer(image: Arc<RenderImage>, radius: f32) -> impl IntoElement {
    use gpui::prelude::*;
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            if let Err(error) =
                window.paint_image(bounds, Corners::all(px(radius)), image, 0, false)
            {
                eprintln!("Workspace background: {error}");
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// ModernGameDetails ::before --modern-shade: CSS horizontal and bottom veils.
pub fn installation_shade() -> Arc<RenderImage> {
    const SIZE: u32 = 128;
    let mut pixels = image::RgbaImage::new(SIZE, SIZE);
    let inv = 1. / (SIZE - 1) as f32;
    for (x, y, pixel) in pixels.enumerate_pixels_mut() {
        let x = x as f32 * inv;
        let y = 1. - y as f32 * inv;
        let horizontal = if x < 0.42 {
            0.96 + (0.90 - 0.96) * x / 0.42
        } else if x < 0.72 {
            0.90 + (0.55 - 0.90) * (x - 0.42) / 0.30
        } else {
            0.55 + (0.66 - 0.55) * (x - 0.72) / 0.28
        };
        let vertical = if y < 0.42 {
            0.97 + (0.70 - 0.97) * y / 0.42
        } else {
            0.70 * (1. - (y - 0.42) / 0.58)
        };
        let alpha = horizontal + vertical * (1. - horizontal);
        // CSS first layer is on top: mix colors with premultiplied alpha.
        let rgb = std::array::from_fn::<_, 3, _>(|i| {
            let h = [8., 9., 15.][i];
            let v = [8., 9., 15.][i];
            ((h * horizontal + v * vertical * (1. - horizontal)) / alpha).round() as u8
        });
        *pixel = image::Rgba([rgb[2], rgb[1], rgb[0], (alpha * 255.).round() as u8]);
    }
    Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        pixels
    )]))
}
