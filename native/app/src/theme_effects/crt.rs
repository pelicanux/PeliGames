//! Retro screen above the Hackerman interface; values from `.hackerman-crt` in hackerman.css.
use crate::widgets::palette;
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;
use std::sync::Arc;

const NOISE: &[u8] = include_bytes!("../../../../public/textures/matrix-crt-noise.svg");
const NOISE_SIDE: f32 = 180.;
const NOISE_OPACITY: f32 = 0.035;
const LINE_PERIOD: f32 = 4.;
const LINE: u32 = 0x0000000b;
const VIGNETTE_SIDE: u32 = 256;
const VIGNETTE_START: f32 = 0.65;
const VIGNETTE_OPACITY: f32 = 0.24;

/// The layers of one window. Empty while another theme is active.
#[derive(Default)]
pub struct Screen {
    active: bool,
    vignette: Option<Arc<RenderImage>>,
    /// The tile and the window scale it was drawn for.
    noise: Option<(Arc<RenderImage>, f32)>,
}

impl Screen {
    /// Follows the active theme and the scale of the window. Call it before `layer`.
    pub fn prepare(&mut self, window: &mut Window, cx: &App) {
        let active = palette(cx).theme == InterfaceTheme::Hackerman;
        self.active = active;
        let scale = window.scale_factor();
        if !active || self.noise.as_ref().is_some_and(|(_, drawn)| *drawn != scale) {
            let noise = self.noise.take().map(|(image, _)| image);
            for image in noise.into_iter().chain(self.vignette.take()) {
                let _ = window.drop_image(image);
            }
        }
        if !active {
            return;
        }
        if self.vignette.is_none() {
            self.vignette = Some(vignette());
        }
        if self.noise.is_none() {
            self.noise = noise(scale, cx).map(|image| (image, scale));
        }
    }

    /// Goes above the whole interface and takes no pointer events.
    pub fn layer(&self, scanlines: bool) -> Option<impl IntoElement + use<>> {
        if !self.active {
            return None;
        }
        let vignette = self.vignette.clone();
        let noise = self.noise.as_ref().map(|(image, _)| image.clone());
        let layer = |paint: Box<dyn FnOnce(Bounds<Pixels>, &mut Window)>| {
            div().absolute().inset_0().child(
                canvas(|_, _, _| {}, |bounds, _, window, _| paint(bounds, window)).size_full(),
            )
        };
        Some(
            div()
                .debug_selector(|| "hackerman-crt".into())
                .absolute()
                .inset_0()
                .children(vignette.map(|vignette| {
                    layer(Box::new(move |bounds, window| {
                        let _ = window.paint_image(bounds, Corners::default(), vignette, 0, false);
                    }))
                }))
                .when(scanlines, |screen| {
                    screen.child(
                        layer(Box::new(paint_lines))
                            .debug_selector(|| "hackerman-scanlines".into()),
                    )
                })
                .children(noise.map(|noise| {
                    layer(Box::new(move |bounds, window| paint_tiles(bounds, &noise, window)))
                        .opacity(NOISE_OPACITY)
                })),
        )
    }
}

/// One dark line at the end of every period, on whole device pixels so all lines look the same.
fn line_positions(height: f32, scale: f32) -> (f32, impl Iterator<Item = f32>) {
    let period = (LINE_PERIOD * scale).round().max(2.);
    let thickness = scale.round().max(1.);
    let count = (height * scale / period).ceil() as usize;
    let positions = (0..count).map(move |line| ((line + 1) as f32 * period - thickness) / scale);
    (thickness / scale, positions)
}

fn paint_lines(bounds: Bounds<Pixels>, window: &mut Window) {
    let (thickness, positions) = line_positions(f32::from(bounds.size.height), window.scale_factor());
    for y in positions {
        let line = Bounds::new(
            bounds.origin + point(px(0.), px(y)),
            size(bounds.size.width, px(thickness)),
        );
        window.paint_quad(fill(line, rgba(LINE)));
    }
}

fn paint_tiles(bounds: Bounds<Pixels>, tile: &Arc<RenderImage>, window: &mut Window) {
    let columns = (f32::from(bounds.size.width) / NOISE_SIDE).ceil() as usize;
    let rows = (f32::from(bounds.size.height) / NOISE_SIDE).ceil() as usize;
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for row in 0..rows {
            for column in 0..columns {
                let origin = point(px(column as f32 * NOISE_SIDE), px(row as f32 * NOISE_SIDE));
                let tile_bounds =
                    Bounds::new(bounds.origin + origin, size(px(NOISE_SIDE), px(NOISE_SIDE)));
                let _ = window.paint_image(tile_bounds, Corners::default(), tile.clone(), 0, false);
            }
        }
    });
}

/// `radial-gradient(ellipse at center, transparent 65%, rgba(0,0,0,.24) 100%)`; the ellipse of the
/// original reaches the corners of the window.
fn vignette_alpha(u: f32, v: f32) -> f32 {
    let distance = ((u - 0.5).powi(2) + (v - 0.5).powi(2)).sqrt() / 0.5_f32.sqrt();
    ((distance - VIGNETTE_START) / (1. - VIGNETTE_START)).clamp(0., 1.) * VIGNETTE_OPACITY
}

fn vignette() -> Arc<RenderImage> {
    let step = 1. / VIGNETTE_SIDE as f32;
    let image = image::RgbaImage::from_fn(VIGNETTE_SIDE, VIGNETTE_SIDE, |x, y| {
        let alpha = vignette_alpha((x as f32 + 0.5) * step, (y as f32 + 0.5) * step);
        image::Rgba([0, 0, 0, (alpha * 255.).round() as u8])
    });
    Arc::new(RenderImage::new([image::Frame::new(image)]))
}

fn noise(scale: f32, cx: &App) -> Option<Arc<RenderImage>> {
    let side = (NOISE_SIDE * scale).round().max(1.) as i32;
    let tile = cx
        .svg_renderer()
        .render_pixmap(NOISE, SvgSize::Size(size(side.into(), side.into())))
        .inspect_err(|error| eprintln!("Hackerman screen texture: {error}"))
        .ok()?;
    let (width, height) = (tile.width(), tile.height());
    let mut pixels = tile.take();
    // Premultiplied RGBA to the straight BGRA of the images.
    for pixel in pixels.chunks_exact_mut(4) {
        let alpha = pixel[3] as u32;
        if alpha > 0 {
            for channel in &mut pixel[..3] {
                *channel = (*channel as u32 * 255 / alpha).min(255) as u8;
            }
        }
        pixel.swap(0, 2);
    }
    let image = image::RgbaImage::from_raw(width, height, pixels)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(image)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn vignette_only_darkens_towards_the_corners() {
        assert_eq!(vignette_alpha(0.5, 0.5), 0.);
        assert_eq!(vignette_alpha(0.95, 0.5), 0.);
        assert!((vignette_alpha(0., 0.) - VIGNETTE_OPACITY).abs() < 1e-6);
        assert!(vignette_alpha(0.05, 0.05) < VIGNETTE_OPACITY);
    }

    #[core::prelude::v1::test]
    fn lines_repeat_on_whole_device_pixels() {
        let (thickness, lines) = line_positions(12., 1.);
        assert_eq!((thickness, lines.collect::<Vec<_>>()), (1., vec![3., 7., 11.]));
        let (thickness, lines) = line_positions(8., 1.25);
        let device: Vec<f32> = lines.map(|y| y * 1.25).collect();
        assert_eq!((thickness * 1.25, device), (1., vec![4., 9.]));
    }
}
