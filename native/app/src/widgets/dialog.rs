//! Material and title paint from App.css + theme/glassSurfaces.css.
//! No web surface: cached BGRA material and GPUI's native text renderer.
pub(crate) mod confirm;
pub(crate) mod form;
pub(crate) mod modern;

use gpui::{prelude::*, *};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SurfaceStyle {
    Dialog,
    Settings { performance: bool },
}
type MaterialKey = (u32, u32, u32, bool, SurfaceStyle);

thread_local! {
    static MATERIAL_POOL: RefCell<Vec<(MaterialKey, Arc<RenderImage>)>> = const { RefCell::new(Vec::new()) };
}

#[derive(Clone, Default)]
pub struct Material(
    Rc<RefCell<Option<(MaterialKey, Arc<RenderImage>)>>>,
    Rc<Cell<Bounds<Pixels>>>,
);
fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0., 1.);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}
fn over(top: [f32; 4], bottom: [f32; 4]) -> [f32; 4] {
    let a = top[3] + bottom[3] * (1. - top[3]);
    if a == 0. {
        return [0.; 4];
    }
    let inv_a = 1. / a;
    let k = bottom[3] * (1. - top[3]);
    [
        (top[0] * top[3] + bottom[0] * k) * inv_a,
        (top[1] * top[3] + bottom[1] * k) * inv_a,
        (top[2] * top[3] + bottom[2] * k) * inv_a,
        a,
    ]
}
fn border_color(t: f32, accent: [f32; 3]) -> [f32; 4] {
    let stops = [
        (0., [accent[0], accent[1], accent[2], 0.72]),
        (0.23, [153., 163., 198., 0.2]),
        (0.66, [153., 163., 198., 0.18]),
        (1., [accent[0], accent[1], accent[2], 0.85]),
    ];
    for pair in stops.windows(2) {
        if t <= pair[1].0 {
            return mix(
                pair[0].1,
                pair[1].1,
                (t - pair[0].0) / (pair[1].0 - pair[0].0),
            );
        }
    }
    stops[3].1
}
fn material(w: u32, h: u32, accent: u32, light: bool, style: SurfaceStyle) -> Arc<RenderImage> {
    let key = (w, h, accent, light, style);
    if let Some(found) = MATERIAL_POOL.with(|pool| {
        pool.borrow()
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, img)| img.clone())
    }) {
        return found;
    }
    let settings = matches!(style, SurfaceStyle::Settings { .. });
    let performance = style == SurfaceStyle::Settings { performance: true };
    let radius = if settings { 18. } else { 22. };
    let (width, height) = (w as f32, h as f32);
    let half_w = width * 0.5;
    let half_h = height * 0.5;
    let inner_w = half_w - radius;
    let inner_h = half_h - radius;
    let accent = [
        ((accent >> 16) & 255) as f32,
        ((accent >> 8) & 255) as f32,
        (accent & 255) as f32,
    ];
    let (dx125, dy125) = (125_f32.to_radians().sin(), -125_f32.to_radians().cos());
    let norm125 = 1. / (width * dx125.abs() + height * dy125.abs()).max(1e-5);
    let norm125_header = 1. / (width * dx125.abs() + 68. * dy125.abs()).max(1e-5);
    let (dx130, dy130) = (130_f32.to_radians().sin(), -130_f32.to_radians().cos());
    let norm130 = 1. / (width * dx130.abs() + height * dy130.abs()).max(1e-5);
    let inv_diag_w = 1. / (width * std::f32::consts::SQRT_2).max(1e-5);
    let inv_diag_h = 1. / (height * std::f32::consts::SQRT_2).max(1e-5);
    let c_start = if settings {
        if light {
            [240., 244., 250., 0.97]
        } else {
            [12., 16., 24., 0.97]
        }
    } else if light {
        [220., 228., 238., 0.84]
    } else {
        [12., 16., 24., 0.96]
    };
    let c_end = if settings {
        if light {
            [225., 232., 243., 0.95]
        } else {
            [9., 12., 19., 0.95]
        }
    } else if light {
        [198., 211., 228., 0.78]
    } else {
        [9., 12., 19., 0.94]
    };
    let h_start = if light {
        [220., 228., 238., 0.56]
    } else {
        [12., 16., 24., 0.56]
    };
    let h_end = if light {
        [198., 211., 228., 0.46]
    } else {
        [9., 12., 19., 0.46]
    };
    let neutral = if settings && light {
        [115., 134., 159., 0.25]
    } else {
        [153., 163., 198., 0.25]
    };
    let mut image = image::RgbaImage::new(w, h);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let (qx, qy) = ((x - half_w).abs() - inner_w, (y - half_h).abs() - inner_h);
        let lin125 = 0.5 + ((x - half_w) * dx125 + (y - half_h) * dy125) * norm125;
        let mut color = mix(c_start, c_end, lin125);
        if settings {
            if performance {
                color = if light {
                    [225., 232., 243., 1.]
                } else {
                    [9., 12., 19., 1.]
                };
            } else {
                for (cx, cy, stop) in [(width, height, 0.44), (0., 0., 0.52)] {
                    let rx = (x - cx) * inv_diag_w;
                    let ry = (y - cy) * inv_diag_h;
                    let r = (rx * rx + ry * ry).sqrt();
                    if r < stop {
                        color = over(
                            [accent[0], accent[1], accent[2], 0.025 * (1. - r / stop)],
                            color,
                        );
                    }
                }
            }
        } else {
            for (cx, cy, inv_rx, inv_ry, alpha, mid) in [
                (width, height, 1. / 160., 1. / 135., 0.09, 0.02),
                (0., 0., 1. / 170., 1. / 140., 0.10, 0.025),
            ] {
                let rx = (x - cx) * inv_rx;
                let ry = (y - cy) * inv_ry;
                let r2 = rx * rx + ry * ry;
                if r2 < 0.78 * 0.78 {
                    let r = r2.sqrt();
                    let a = if r < 0.48 {
                        alpha + (mid - alpha) * (r / 0.48)
                    } else {
                        mid * (1. - (r - 0.48) / 0.30).clamp(0., 1.)
                    };
                    color = over([accent[0], accent[1], accent[2], a], color);
                }
            }
        }
        if !settings && y < 69. {
            let lin_h = 0.5 + ((x - half_w) * dx125 + (y - 34.) * dy125) * norm125_header;
            color = over(mix(h_start, h_end, lin_h), color);
        }
        if !performance && y < 2. {
            color = over([217., 225., 255., 0.04], color);
        }
        let coverage = if qx <= -1.5 && qy <= -1.5 {
            1.
        } else {
            let distance = if qx <= 0. && qy <= 0. {
                qx.max(qy) - radius
            } else {
                let mx = qx.max(0.);
                let my = qy.max(0.);
                (mx * mx + my * my).sqrt() + qx.max(qy).min(0.) - radius
            };
            let cov = (0.5 - distance).clamp(0., 1.);
            let edge = (distance + 1.5).clamp(0., 1.);
            if edge > 0. {
                let border = if performance {
                    neutral
                } else {
                    let lin130 = 0.5 + ((x - half_w) * dx130 + (y - half_h) * dy130) * norm130;
                    over(border_color(lin130, accent), neutral)
                };
                color = mix(color, border, edge);
            }
            cov
        };
        *pixel = image::Rgba([
            color[2].round() as u8,
            color[1].round() as u8,
            color[0].round() as u8,
            (color[3] * coverage * 255.).round() as u8,
        ]);
    }
    let rendered = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        image
    )]));
    MATERIAL_POOL.with(|pool| {
        let mut pool = pool.borrow_mut();
        if pool.len() < 16 {
            pool.push((key, rendered.clone()));
        }
    });
    rendered
}
impl Material {
    pub fn layer(&self, colors: super::theme::Palette) -> impl IntoElement {
        self.layer_style(colors, SurfaceStyle::Dialog)
    }
    /// Dense gear-menu material from App.css launcher-settings-menu and glassSurfaces.css.
    pub fn settings_layer(
        &self,
        colors: super::theme::Palette,
        performance: bool,
    ) -> impl IntoElement {
        self.layer_style(colors, SurfaceStyle::Settings { performance })
    }
    fn layer_style(&self, colors: super::theme::Palette, style: SurfaceStyle) -> impl IntoElement {
        let cache = self.0.clone();
        let painted_bounds = self.1.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                painted_bounds.set(bounds);
                let key = (
                    f32::from(bounds.size.width).ceil().max(1.) as u32,
                    f32::from(bounds.size.height).ceil().max(1.) as u32,
                    colors.accent,
                    colors.light,
                    style,
                );
                let mut cache = cache.borrow_mut();
                if cache.as_ref().is_none_or(|(size, _)| *size != key) {
                    *cache = Some((
                        key,
                        material(key.0, key.1, colors.accent, colors.light, style),
                    ));
                }
                let _ = window.paint_image(
                    bounds,
                    Corners::all(px(if matches!(style, SurfaceStyle::Dialog) {
                        22.
                    } else {
                        18.
                    })),
                    cache.as_ref().unwrap().1.clone(),
                    0,
                    false,
                );
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
    #[cfg(all(test, feature = "ui-tests"))]
    pub fn painted_bounds(&self) -> Bounds<Pixels> {
        self.1.get()
    }
}
/// h2 gradient text; its glow follows useSurfaceNeonLighting, with no timer.
pub fn title(text: String, scale: f32, accent: u32) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            let mut font = window.text_style().font();
            font.weight = FontWeight(650.);
            let size = px(18. * scale);
            let run = |color: Hsla, len: usize| TextRun {
                len,
                font: font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let plain = window.text_system().shape_line(
                text.clone().into(),
                size,
                &[run(rgb(0xffffff).into(), text.len())],
                None,
            );
            let runs: Vec<_> = text
                .char_indices()
                .map(|(offset, c)| {
                    let t =
                        f32::from(plain.x_for_index(offset)) / f32::from(bounds.size.width).max(1.);
                    let gray = (255. - 85. * t.clamp(0., 1.)).round() as u32;
                    run(rgb((gray << 16) | (gray << 8) | gray).into(), c.len_utf8())
                })
                .collect();
            let foreground =
                window
                    .text_system()
                    .shape_line(text.clone().into(), size, &runs, None);
            // Final .neon-lit-object replaces h2's earlier 10px accent shadow.
            let distance = (25. + f32::from(bounds.size.width) / 2.).hypot(21. + 11.7 * scale);
            let intensity = (-distance / 380.).exp();
            let mut shadows = Vec::new();
            for y in -2_i32..=2 {
                for x in -2_i32..=2 {
                    let weight = (-((x * x + y * y) as f32) / 2.).exp() / 6.17;
                    let glow = window.text_system().shape_line(
                        text.clone().into(),
                        size,
                        &[run(
                            Hsla::from(rgb(accent)).opacity(intensity * 0.20 * weight),
                            text.len(),
                        )],
                        None,
                    );
                    shadows.push((glow, point(px(x as f32 * 2.), px(y as f32 * 2.))));
                }
            }
            let _ = cx;
            (foreground, shadows)
        },
        move |bounds, (foreground, shadows), window, cx| {
            for (line, offset) in shadows {
                let _ = line.paint(bounds.origin + offset, px(23.4 * scale), window, cx);
            }
            let _ = foreground.paint(bounds.origin, px(23.4 * scale), window, cx);
        },
    )
    .w_full()
    .h(px(23.4 * scale))
}

/// Blur the screen behind the dimming layer using the launcher's backdrop setting.
pub fn backdrop_blur(cx: &App) -> Pixels {
    let palette = super::palette(cx);
    px(if palette.performance { 0. } else { palette.backdrop_blur })
}
