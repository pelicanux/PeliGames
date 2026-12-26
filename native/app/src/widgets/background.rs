//! One cached native image for the workspace background (`Standard`, `Hackerman`, `NeonWave`).
//! No per-frame CPU rendering, capture, HTML surface or animation timer.
use gpui::*;
use peligames_desktop::interface::InterfaceTheme;
use std::sync::Arc;

fn hackerman_sample(u: f32, v: f32) -> [u8; 4] {
    // Deep matrix green base (#020905) with vertical rain bands & CRT scanline modulation.
    let col = (u * 32.0).floor() as i32;
    let seed = ((col.wrapping_mul(1664525).wrapping_add(1013904223)) as u32 >> 16) as f32 / 65535.0;
    let drop = ((v + seed * 1.7) % 1.0).max(0.0);
    let trail = (1.0 - drop).powf(4.2) * (0.28 + 0.35 * ((col % 7 == 0) as i32 as f32));
    let cell = (((u * 32.0).fract() - 0.5).abs() < 0.28 && ((v * 32.0).fract() - 0.5).abs() < 0.34)
        as i32 as f32;
    let vignette = 1.0 - (((u - 0.5).powi(2) + (v - 0.5).powi(2)) * 0.9).clamp(0.0, 0.45);
    let scan = if ((v * 128.0) as u32) % 2 == 0 { 0.94 } else { 1.0 };
    let r = ((2.0 + trail * 28.0 * cell) * vignette * scan).round() as u8;
    let g = ((10.0 + trail * 112.0 * (0.4 + 0.6 * cell)) * vignette * scan).round() as u8;
    let b = ((6.0 + trail * 54.0 * cell) * vignette * scan).round() as u8;
    [r, g, b, 255]
}

fn neon_wave_sample(u: f32, v: f32) -> [u8; 4] {
    // Matches `NeonWaveBackground.tsx` base (#080918) + synthwave radial ellipses.
    const BLOBS: [(f32, f32, f32, [f32; 3]); 4] = [
        (0.22, 0.72, 0.58, [169.0, 60.0, 247.0]),
        (0.80, 0.28, 0.56, [30.0, 185.0, 211.0]),
        (0.45, 0.38, 0.50, [244.0, 61.0, 150.0]),
        (0.68, 0.78, 0.48, [106.0, 79.0, 243.0]),
    ];
    let [mut r, mut g, mut b] = [8.0_f32, 9.0_f32, 24.0_f32];
    for (cx, cy, rad, rgb) in BLOBS {
        let d = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt() / rad;
        if d < 1.0 {
            let w = (1.0 - d).powf(2.0) * 0.46;
            r += rgb[0] * w;
            g += rgb[1] * w;
            b += rgb[2] * w;
        }
    }
    [
        r.min(255.0).round() as u8,
        g.min(255.0).round() as u8,
        b.min(255.0).round() as u8,
        255,
    ]
}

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
        let [r, g, b, a] = match palette.theme {
            InterfaceTheme::Hackerman => hackerman_sample(u, v),
            InterfaceTheme::NeonWave => neon_wave_sample(u, v),
            InterfaceTheme::Standard => {
                peligames_desktop::background::sample(u, v, rgb, appearance)
            }
        };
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
