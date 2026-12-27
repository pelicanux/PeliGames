//! The pictures of the tour. GPUI neither rotates images nor masks them with a gradient, so each
//! picture is composed once per size in the background, with its frame, shadow and fading.
use super::{Slide, Tour};
use crate::widgets::artwork;
use gpui::*;
use image::{RgbaImage, imageops};
use std::{collections::BTreeMap, sync::Arc};

/// `.welcome-screens`: its padding around the screenshots.
const SIDE: f32 = 16.;
const TOP: f32 = 28.;
const STACK_TOP: f32 = 128.;
const BOTTOM: f32 = 40.;
const RADIUS: f32 = 14.;
/// Every screenshot is 16:9.
const RATIO: f32 = 9. / 16.;

#[derive(Clone, Copy, PartialEq)]
struct Shape {
    /// Of the column, in logical pixels.
    width: f32,
    scale: f32,
    line: Rgba,
}

#[derive(Default)]
struct Picture {
    shape: Option<Shape>,
    image: Option<Arc<RenderImage>>,
}

#[derive(Default)]
pub(super) struct Gallery {
    pictures: BTreeMap<Slide, Picture>,
    /// No longer shown; the window still holds their textures.
    retired: Vec<Arc<RenderImage>>,
}

impl Gallery {
    pub(super) fn clear(&mut self) {
        let pictures = std::mem::take(&mut self.pictures);
        self.retired
            .extend(pictures.into_values().filter_map(|picture| picture.image));
    }

    pub(super) fn take_retired(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.retired)
    }
}

pub(super) fn height(slide: Slide, width: f32) -> f32 {
    let front = front_width(slide, width) * RATIO;
    front + BOTTOM + if stacked(slide) { STACK_TOP } else { TOP }
}

fn stacked(slide: Slide) -> bool {
    slide.screens().len() > 1
}

fn front_width(slide: Slide, width: f32) -> f32 {
    let inner = width - SIDE * 2.;
    if stacked(slide) { inner * 0.94 } else { inner }
}

impl Tour {
    /// Asks for the picture in the size it is shown; `None` until it is ready.
    pub(super) fn picture(
        &mut self,
        slide: Slide,
        width: f32,
        line: Rgba,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let shape = Shape {
            width,
            scale: window.scale_factor(),
            line,
        };
        let picture = self.art.pictures.entry(slide).or_default();
        if picture.shape != Some(shape) {
            picture.shape = Some(shape);
            cx.spawn(async move |this, cx| {
                let composed = cx
                    .background_executor()
                    .spawn(async move { compose(slide, shape) })
                    .await;
                let _ = this.update(cx, |tour, cx| {
                    let current = tour
                        .art
                        .pictures
                        .get_mut(&slide)
                        .filter(|picture| picture.shape == Some(shape));
                    if let Some(picture) = current {
                        let previous = std::mem::replace(&mut picture.image, composed);
                        tour.art.retired.extend(previous);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        picture.image.clone()
    }
}

/// One screenshot in the picture, in physical pixels.
struct Screen {
    image: RgbaImage,
    left: f32,
    top: f32,
    degrees: f32,
    opacity: f32,
}

fn compose(slide: Slide, shape: Shape) -> Option<Arc<RenderImage>> {
    let Shape { width, scale, line } = shape;
    let shown = front_width(slide, width);
    let places: &[(f32, f32, f32, f32)] = if stacked(slide) {
        let inner = width - SIDE * 2.;
        &[
            (SIDE, 32., -5., 0.65),
            (width * 0.03 + 12., 80., -2., 0.9),
            (SIDE + inner * 0.06, STACK_TOP, 1., 1.),
        ]
    } else {
        &[(SIDE, TOP, 0., 1.)]
    };
    let mut canvas = Canvas::new(width * scale, height(slide, width) * scale);
    for (name, &(left, top, degrees, opacity)) in slide.screens().iter().zip(places) {
        let source = image::load_from_memory(artwork::bytes(name)?).ok()?;
        let size = |value: f32| (value * scale).round().max(1.) as u32;
        canvas.draw(
            &Screen {
                image: imageops::resize(
                    &source.into_rgba8(),
                    size(shown),
                    size(shown * RATIO),
                    imageops::FilterType::CatmullRom,
                ),
                left: left * scale,
                top: top * scale,
                degrees,
                opacity,
            },
            line,
            scale,
        );
    }
    Some(canvas.finish())
}

/// Premultiplied RGBA from 0 to 1.
struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(width: f32, height: f32) -> Self {
        let (width, height) = (width.round() as usize, height.round() as usize);
        Self {
            width,
            height,
            pixels: vec![[0.; 4]; width * height],
        }
    }

    /// `box-shadow: 0 16px 32px #0004`, the screenshot and its 1px border, turned around the
    /// middle of the screenshot.
    fn draw(&mut self, screen: &Screen, line: Rgba, scale: f32) {
        let (wide, tall) = (screen.image.width() as f32, screen.image.height() as f32);
        let middle = (screen.left + wide / 2., screen.top + tall / 2.);
        let (sin, cos) = screen.degrees.to_radians().sin_cos();
        let radius = RADIUS * scale;
        // Distance to the edge of the rounded rectangle, negative inside it.
        let edge = |x: f32, y: f32| {
            let (dx, dy) = (x.abs() - wide / 2. + radius, y.abs() - tall / 2. + radius);
            dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius
        };
        for y in 0..self.height {
            for x in 0..self.width {
                let (dx, dy) = (x as f32 + 0.5 - middle.0, y as f32 + 0.5 - middle.1);
                let (u, v) = (dx * cos + dy * sin, dy * cos - dx * sin);
                let shade = (0.5 - edge(u, v - 16. * scale) / (32. * scale)).clamp(0., 1.);
                let distance = edge(u, v);
                let cover = (0.5 - distance).clamp(0., 1.) * screen.opacity;
                let shadow = shade * shade * (3. - 2. * shade) * 0.267 * screen.opacity;
                let pixel = &mut self.pixels[y * self.width + x];
                over(pixel, [0., 0., 0.], shadow * (1. - cover));
                if cover > 0. {
                    let mut color = sample(&screen.image, u + wide / 2., v + tall / 2.);
                    if distance > -scale {
                        for (channel, line_channel) in color.iter_mut().zip([line.r, line.g, line.b]) {
                            *channel += (line_channel - *channel) * line.a;
                        }
                    }
                    over(pixel, color, cover);
                }
            }
        }
    }

    fn finish(self) -> Arc<RenderImage> {
        let mut image = RgbaImage::new(self.width as u32, self.height as u32);
        for (index, (target, pixel)) in image.pixels_mut().zip(self.pixels).enumerate() {
            let y = (index / self.width) as f32 / self.height as f32;
            // GPUI expects straight BGRA.
            let channel = |value: f32| (value / pixel[3].max(1e-6) * 255.).round() as u8;
            target.0 = [
                channel(pixel[2]),
                channel(pixel[1]),
                channel(pixel[0]),
                (pixel[3] * visible(y) * 255.).round() as u8,
            ];
        }
        Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(image)]))
    }
}

/// How much of the picture remains at a height from 0 to 1: the mask, which ends at the bottom,
/// and the surface color laid over it.
fn visible(y: f32) -> f32 {
    let mask = ((1. - y) / 0.3).min(1.);
    let surface = if y < 0.85 {
        ((y - 0.65) / 0.2).max(0.) * 0.35
    } else {
        0.35 + (y - 0.85) / 0.15 * 0.65
    };
    mask * (1. - surface)
}

fn over(pixel: &mut [f32; 4], color: [f32; 3], alpha: f32) {
    for (channel, color) in pixel.iter_mut().zip(color) {
        *channel = color * alpha + *channel * (1. - alpha);
    }
    pixel[3] = alpha + pixel[3] * (1. - alpha);
}

fn sample(image: &RgbaImage, x: f32, y: f32) -> [f32; 3] {
    let limit = |value: f32, size: u32| (value - 0.5).clamp(0., size as f32 - 1.);
    imageops::interpolate_bilinear(
        image,
        limit(x, image.width()),
        limit(y, image.height()),
    )
    .map_or([0.; 3], |color| {
        std::array::from_fn(|channel| f32::from(color.0[channel]) / 255.)
    })
}

#[cfg(test)]
mod tests {
    use super::{Canvas, Screen, Slide, visible};
    use crate::widgets::artwork;
    use gpui::{DevicePixels, rgba};
    use image::RgbaImage;

    #[test]
    fn a_screenshot_keeps_its_place_rounds_its_corners_and_fades_at_the_bottom() {
        let mut canvas = Canvas::new(232., 200.);
        let screen = Screen {
            image: RgbaImage::from_pixel(200, 112, image::Rgba([255, 0, 0, 255])),
            left: 16.,
            top: 28.,
            degrees: 0.,
            opacity: 1.,
        };
        canvas.draw(&screen, rgba(0xffffff00), 1.);
        let at = |canvas: &Canvas, x: usize, y: usize| canvas.pixels[y * canvas.width + x];
        assert_eq!(at(&canvas, 116, 84), [1., 0., 0., 1.]);
        assert!(at(&canvas, 16, 28)[0] < 0.01, "the corner is rounded");
        assert!(at(&canvas, 116, 150)[3] > 0.05, "the shadow falls below");
        let picture = canvas.finish();
        assert_eq!(picture.size(0).width, DevicePixels(232));
        let bytes = picture.as_bytes(0).unwrap();
        assert_eq!(bytes[(84 * 232 + 116) * 4..][..4], [0, 0, 255, 255]);
        assert_eq!(visible(0.5), 1.);
        assert!(visible(0.8) < 0.6 && visible(1.) == 0.);
    }

    #[test]
    fn every_picture_of_the_tour_is_embedded_as_16_by_9() {
        for name in Slide::list(true).iter().flat_map(|slide| slide.screens()) {
            let bytes = artwork::bytes(name).unwrap_or_else(|| panic!("{name}"));
            let image = image::load_from_memory(bytes).unwrap();
            assert_eq!((image.width(), image.height()), (1280, 720), "{name}");
        }
    }
}
