//! The community banner above the featured add-ons.
use super::*;
use std::time::Duration;

/// How long each banner stays.
pub(super) const ROTATION: Duration = Duration::from_secs(7);
const HEIGHT: f32 = 160.;
const RADIUS: f32 = 18.;

pub(super) const BANNERS: [(&str, &str, u32); 4] = [
    ("discord", "hub-discord", 0xaaa4ff),
    ("matrix", "matrix", 0x78dfb9),
    ("support", "hub-heart", 0xffc17a),
    ("members", "hub-bolt", 0xe2b2ff),
];
#[derive(Default)]
pub(super) struct Media {
    width: u32,
    logos: Vec<std::sync::Arc<RenderImage>>,
    images: Vec<Option<std::sync::Arc<RenderImage>>>,
    task: Option<Task<()>>,
}

impl Shell {
    fn prepare_hub_banner_media(&mut self, width: f32, cx: &mut Context<Self>) {
        let width = ((width.max(320.) / 64.).round() as u32 * 64).clamp(320, 1408);
        let media = &mut self.hub.banner_media;
        if media.width == width {
            return;
        }
        media.width = width;
        let needs_logos = media.logos.is_empty();
        media.task = Some(cx.spawn(async move |this, cx| {
            let (images, logos) = cx
                .background_executor()
                .spawn(async move {
                    let images = BANNERS
                        .iter()
                        .map(|(id, _, _)| banner_image(id, width as f32, HEIGHT))
                        .collect();
                    (images, needs_logos.then(logos))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                let media = &mut s.hub.banner_media;
                if media.width == width {
                    media.images = images;
                    if let Some(logos) = logos {
                        media.logos = logos;
                    }
                    cx.notify();
                }
            });
        }));
    }

    pub(super) fn hub_banner(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        self.prepare_hub_banner_media(width, cx);
        let index = self.hub.banner;
        let (id, mark, tint) = BANNERS[index];
        let accent = Hsla::from(rgb(tint));
        let mut copy = div()
            .relative()
            .w(relative(if width < 760. { 0.75 } else { 0.58 }))
            .px(px(if width < 760. { 16. } else { 26. }))
            .py(px(13.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(10.4))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(accent)
                    .child(icon(cx, mark).size(px(16.)).text_color(accent))
                    .child(self.ht(&format!("banner_{id}_label"))),
            )
            .child(
                div()
                    .mt(px(6.))
                    .text_size(px((width * 0.022).clamp(17., 24.)))
                    .line_height(relative(1.15))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xffffff))
                    .child(self.ht(&format!("banner_{id}_title"))),
            )
            .child(
                div()
                    .mt(px(5.))
                    .mb(px(10.))
                    .line_clamp(2)
                    .text_ellipsis()
                    .text_size(px(11.68))
                    .line_height(relative(1.5))
                    .text_color(rgb(0xd1d5e2))
                    .child(self.ht(&format!("banner_{id}_description"))),
            );
        let action = self
            .hub_control(
                "hub-banner-action".into(),
                self.ht(&format!("banner_{id}_action")),
                Action::Visit(index),
                cx,
            )
            .h(px(30.))
            .px(px(12.))
            .rounded(px(9.))
            .text_size(px(11.2))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(0xffffff))
            .border_color(accent.opacity(0.4))
            .bg(accent.opacity(0.18));
        let mut actions = div().flex().flex_wrap().gap(px(8.)).child(action);
        if index == 3 {
            actions = actions.child(
                self.hub_control(
                    "hub-banner-boost".into(),
                    self.ht("banner_members_boost"),
                    Action::Boost,
                    cx,
                )
                .h(px(30.))
                .px(px(12.))
                .rounded(px(9.))
                .text_size(px(11.2))
                .text_color(rgb(0xffffff))
                .bg(accent.opacity(0.18)),
            );
        }
        copy = copy.child(actions);
        let pages = div()
            .mr(px(2.))
            .flex()
            .gap(px(2.))
            .children((0..BANNERS.len()).map(|i| {
                self.hub_control(
                    format!("hub-banner-page-{i}"),
                    String::new(),
                    Action::Banner(i),
                    cx,
                )
                .w(px(22.))
                .h(px(16.))
                .px_0()
                .border_0()
                .bg(transparent_black())
                .child(
                    div()
                        .h(px(5.))
                        .w(px(if i == index { 16. } else { 5. }))
                        .rounded_full()
                        .bg(if i == index {
                            accent
                        } else {
                            rgba(0xffffff40).into()
                        }),
                )
            }));
        let controls = div()
            .absolute()
            .right(px(14.))
            .bottom(px(10.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(pages)
            .child(
                self.hub_icon(
                    "hub-banner-previous".into(),
                    "hub-left",
                    self.ht("banner_previous"),
                    Action::Move(-1),
                    cx,
                )
                .rounded_full(),
            )
            .child(
                self.hub_icon(
                    "hub-banner-pause".into(),
                    if self.hub.paused {
                        "details-play"
                    } else {
                        "hub-pause"
                    },
                    self.ht(if self.hub.paused {
                        "banner_play"
                    } else {
                        "banner_pause"
                    }),
                    Action::Pause,
                    cx,
                )
                .size(px(24.))
                .rounded_full(),
            )
            .child(
                self.hub_icon(
                    "hub-banner-next".into(),
                    "hub-right",
                    self.ht("banner_next"),
                    Action::Move(1),
                    cx,
                )
                .rounded_full(),
            );
        div()
            .id("addon-hub-banner")
            .debug_selector(|| "addon-hub-banner".into())
            .relative()
            .flex()
            .items_center()
            .min_h(px(HEIGHT))
            .flex_shrink_0()
            .rounded(px(RADIUS))
            .overflow_hidden()
            .border_1()
            .border_color(palette(cx).line)
            .bg(rgb(0x080b14))
            .track_focus(&self.hub.banner_focus)
            .on_hover(cx.listener(|s, hovered, _, cx| {
                s.hub.hovered = *hovered;
                s.hub.banner_since = Instant::now();
                cx.notify();
            }))
            .children(
                self.hub
                    .banner_media
                    .images
                    .get(index)
                    .and_then(Clone::clone)
                    .map(|image| {
                        img(image)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .object_fit(ObjectFit::Fill)
                            .rounded(px(RADIUS))
                            .with_animation(
                                ("hub-banner-art", self.hub.banner_transition),
                                Animation::new(Duration::from_millis(300)),
                                {
                                    let reduced = self.preferences.reduce_motion;
                                    move |art, t| {
                                        art.opacity(if reduced { 1. } else { 0.65 + 0.35 * t })
                                    }
                                },
                            )
                    }),
            )
            .children(
                self.hub
                    .previous_banner
                    .filter(|_| !self.preferences.reduce_motion)
                    .and_then(|previous| self.hub.banner_media.images.get(previous).and_then(Clone::clone))
                    .map(|image| {
                        img(image)
                            .absolute()
                            .inset_0()
                            .size_full()
                            .rounded(px(RADIUS))
                            .object_fit(ObjectFit::Fill)
                            .with_animation(
                                ("hub-previous-art", self.hub.banner_transition),
                                Animation::new(Duration::from_millis(300)),
                                |art, t| art.opacity(1. - t),
                            )
                    }),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(RADIUS))
                    .border_1()
                    .border_color(palette(cx).line)
                    .bg(linear_gradient(
                        90.,
                        linear_color_stop(rgba(0x050810b3), 0.),
                        linear_color_stop(rgba(0x05081000), 1.),
                    )),
            )
            // In a narrow window the text of the last banner needs the place of its logo.
            .children((index != 3 || width >= 760.).then(|| {
                self.hub.banner_media.logos.get(index).cloned()
            }).flatten().map(|logo| {
                img(logo)
                    .absolute()
                    .right(relative(if index == 3 { 0.27 } else { 0.04 }))
                    .top(relative(if index == 3 { 0.12 } else { 0.08 }))
                    .w(relative(if index == 3 { 0.18 } else { 0.29 }))
                    .h(relative(if index == 3 { 0.76 } else { 0.84 }))
                    .object_fit(ObjectFit::Contain)
            }))
            .child(copy.with_animation(
                ("hub-banner-copy", self.hub.banner_transition),
                Animation::new(Duration::from_millis(300)),
                {
                    let reduced = self.preferences.reduce_motion;
                    move |copy, t| copy.opacity(if reduced { 1. } else { 0.65 + 0.35 * t })
                },
            ))
            .child(controls)
            .into_any_element()
    }
}

/// CSS Filter Effects hue-rotate matrix, applied once to the same canonical artwork.
fn logos() -> Vec<std::sync::Arc<RenderImage>> {
    let Ok(source) = image::load_from_memory(include_bytes!(
        "../../../assets/branding/peligames-glass.webp"
    )) else {
        return Vec::new();
    };
    let source = source.into_rgba8();
    [85_f32, 0., -130., 100.]
        .into_iter()
        .map(|angle| {
            let mut pixels = source.clone();
            let (c, s) = (angle.to_radians().cos(), angle.to_radians().sin());
            let matrix = [
                [
                    0.213 + 0.787 * c - 0.213 * s,
                    0.715 - 0.715 * c - 0.715 * s,
                    0.072 - 0.072 * c + 0.928 * s,
                ],
                [
                    0.213 - 0.213 * c + 0.143 * s,
                    0.715 + 0.285 * c + 0.140 * s,
                    0.072 - 0.072 * c - 0.283 * s,
                ],
                [
                    0.213 - 0.213 * c - 0.787 * s,
                    0.715 - 0.715 * c + 0.715 * s,
                    0.072 + 0.928 * c + 0.072 * s,
                ],
            ];
            for pixel in pixels.pixels_mut() {
                let input = [pixel[0] as f32, pixel[1] as f32, pixel[2] as f32];
                let color = matrix.map(|row| {
                    row.iter()
                        .zip(input)
                        .map(|(a, b)| a * b)
                        .sum::<f32>()
                        .round()
                        .clamp(0., 255.) as u8
                });
                *pixel = image::Rgba([color[2], color[1], color[0], pixel[3]]);
            }
            std::sync::Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
                pixels
            )]))
        })
        .collect()
}

fn banner_image(id: &str, width: f32, height: f32) -> Option<std::sync::Arc<RenderImage>> {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex, OnceLock},
    };
    static RAW_CACHE: OnceLock<Mutex<HashMap<String, image::RgbaImage>>> = OnceLock::new();
    let aspect = (width / height).clamp(1.2, 8.5);
    let raw_cache = RAW_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let src = if let Ok(guard) = raw_cache.lock()
        && let Some(found) = guard.get(id)
    {
        found.clone()
    } else {
        let bytes = crate::widgets::artwork::bytes(&format!("addons/banners/{id}.webp"))?;
        let mut rgba = image::load_from_memory(bytes).ok()?.into_rgba8();
        for pixel in rgba.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        if let Ok(mut guard) = raw_cache.lock() {
            guard.insert(id.to_string(), rgba.clone());
        }
        rgba
    };
    let (sw, sh) = src.dimensions();
    let target_aspect = f64::from(aspect);
    let src_aspect = sw as f64 / sh as f64;
    let (cw, ch) = if src_aspect > target_aspect {
        (
            ((sh as f64 * target_aspect).round() as u32).clamp(1, sw),
            sh,
        )
    } else {
        (
            sw,
            ((sw as f64 / target_aspect).round() as u32).clamp(1, sh),
        )
    };
    let cx = (sw - cw) / 2;
    let cy = (sh - ch) / 2;
    let cropped = image::imageops::crop_imm(&src, cx, cy, cw, ch).to_image();
    Some(Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        cropped
    )])))
}
