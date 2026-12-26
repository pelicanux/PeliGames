//! Storefront media loader: glyph icons, bundled assets and bounded remote images.
use super::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
    sync::Arc,
};

#[derive(Default)]
pub(crate) struct State {
    pub images: BTreeMap<String, Arc<RenderImage>>,
    pub pending: BTreeSet<String>,
}

impl Shell {
    pub(crate) fn hub_addon_presentation(
        &self,
        addon_id: &str,
    ) -> Option<peligames_addon_kit::storefront::Presentation> {
        self.hub
            .overview
            .as_ref()
            .and_then(|overview| {
                overview
                    .entries()
                    .into_iter()
                    .find(|entry| entry.manifest.id == addon_id)
            })
            .and_then(|entry| entry.presentation)
    }

    pub(crate) fn hub_addon_icon(
        &mut self,
        addon_id: &str,
        source: Option<&str>,
        extent: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let bundled = match (addon_id, source) {
            (
                "nexus",
                None
                | Some(
                    "https://raw.githubusercontent.com/pelicanux/pg-addons/main/addons/nexus/icon.svg",
                ),
            ) => Some("nexus-mods.svg"),
            ("mangohud", None) => Some("mangohud.svg"),
            _ => None,
        };
        let artwork_size = addon_artwork_size(extent);
        let embedded = bundled
            .or_else(|| source.and_then(|value| value.strip_prefix("asset:")))
            .and_then(crate::widgets::artwork::embedded_image);
        let artwork = if let Some(image) = embedded {
            img(image)
                .size(artwork_size)
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else if let Some(glyph) = source.and_then(|s| s.strip_prefix("glyph:")) {
            icon(cx, glyph)
                .size(artwork_size)
                .text_color(rgb(palette(cx).accent))
                .into_any_element()
        } else if let Some(image) = source.and_then(|source| self.hub_media_image(source, cx)) {
            img(image)
                .size(artwork_size)
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else {
            icon(cx, "hub-puzzle")
                .size(artwork_size)
                .text_color(rgb(palette(cx).muted))
                .into_any_element()
        };
        addon_icon_frame(cx, extent, artwork)
    }

    pub(crate) fn hub_picture(
        &mut self,
        source: Option<&str>,
        extent: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(glyph) = source.and_then(|s| s.strip_prefix("glyph:")) {
            return addon_icon_frame(
                cx,
                extent,
                icon(cx, glyph)
                    .size(px((extent * 0.56).clamp(16., 44.)))
                    .text_color(rgb(palette(cx).accent)),
            );
        }
        source
            .and_then(|source| self.hub_media_image(source, cx))
            .map_or_else(
                || fallback_picture(extent, cx),
                |image| render_loaded_image(image, extent, cx),
            )
    }

    fn hub_media_image(
        &mut self,
        source: &str,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        if let Some(asset) = source.strip_prefix("asset:") {
            if let Some(image) = self.hub.media.images.get(asset) {
                return Some(image.clone());
            }
            let bytes = crate::widgets::artwork::bytes(asset)?;
            let rendered = decode_bgra_image(bytes)?;
            self.hub.media.images.insert(asset.into(), rendered.clone());
            return Some(rendered);
        }

        if !source.starts_with("https://") {
            return None;
        }
        if let Some(image) = self.hub.media.images.get(source) {
            return Some(image.clone());
        }
        if let Some(bytes) = self.services.addon_media_cached(source)
            && let Some(rendered) = decode_bgra_image(&bytes)
        {
            self.hub
                .media
                .images
                .insert(source.into(), rendered.clone());
            return Some(rendered);
        }
        if !cfg!(test)
            && peligames_addon_kit::storefront::url(source).is_ok()
            && self.hub.media.pending.insert(source.into())
        {
            let key = source.to_owned();
            let services = self.services.clone();
            cx.spawn(async move |this, cx| {
                let key_bg = key.clone();
                let loaded = cx
                    .background_executor()
                    .spawn(async move {
                        let bytes = services.addon_media(&key_bg).ok()?;
                        decode_bgra_image(&bytes)
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.hub.media.pending.remove(&key);
                    if let Some(image) = loaded {
                        s.hub.media.images.insert(key, image);
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        None
    }
}

fn addon_artwork_size(extent: f32) -> Pixels {
    px((extent * 0.68).round())
}

fn addon_icon_frame(cx: &App, extent: f32, artwork: impl IntoElement) -> AnyElement {
    let colors = palette(cx);
    let accent = Hsla::from(rgb(colors.accent));
    div()
        .size(px(extent))
        .flex_shrink_0()
        .rounded(px((extent * 0.25).clamp(6., 18.)))
        .border_1()
        .border_color(accent.opacity(0.21))
        .bg(accent.opacity(0.08))
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(artwork)
        .into_any_element()
}

fn decode_bgra_image(bytes: &[u8]) -> Option<Arc<RenderImage>> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let mut rgba = reader.decode().ok()?.into_rgba8();
    for pixel in rgba.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(smallvec::smallvec![
        image::Frame::new(rgba)
    ])))
}

fn render_loaded_image(image: Arc<RenderImage>, extent: f32, cx: &App) -> AnyElement {
    if extent > 120. {
        let p = palette(cx);
        div()
            .w(px(extent))
            .h(px((extent * 0.56).clamp(160., 420.)))
            .rounded(px(14.))
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(img(image).size_full().object_fit(ObjectFit::Contain))
            .into_any_element()
    } else {
        let p = palette(cx);
        let radius = px((extent * 0.25).clamp(6., 18.));
        div()
            .size(px(extent))
            .flex_shrink_0()
            .rounded(radius)
            .border_1()
            .border_color(p.line)
            .bg(p.card)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(
                img(image)
                    .size(px(extent))
                    .rounded(radius)
                    .object_fit(ObjectFit::Contain),
            )
            .into_any_element()
    }
}

fn fallback_picture(extent: f32, cx: &App) -> AnyElement {
    let p = palette(cx);
    let accent = Hsla::from(rgb(p.accent));
    let height = if extent > 120. {
        (extent * 0.56).clamp(160., 420.)
    } else {
        extent
    };
    div()
        .w(px(extent))
        .h(px(height))
        .flex_shrink_0()
        .rounded(px((extent * 0.25).clamp(10., 18.)))
        .border_1()
        .border_color(accent.opacity(0.21))
        .bg(accent.opacity(0.08))
        .flex()
        .items_center()
        .justify_center()
        .child(
            icon(cx, "hub-puzzle")
                .size(px((height * 0.52).clamp(16., 42.)))
                .text_color(rgb(p.muted)),
        )
        .into_any_element()
}
