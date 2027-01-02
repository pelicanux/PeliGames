//! Visual media helpers, decoded media caches, and avatar/preview builders for Matrix community UI.
pub mod post;
pub mod state;
pub use state::*;

use super::crt::*;
use gpui::{prelude::*, *};
use std::sync::Arc;

/// Renders a square rounded avatar tile with an optional decoded image or user initials fallback.
pub(crate) fn avatar_tile(
    avatar: Option<Arc<RenderImage>>,
    name: &str,
    size: f32,
    radius: f32,
    border: Hsla,
    text_color: Hsla,
    font_size: f32,
) -> Div {
    let inner_radius = (radius - 1.0).max(0.0);
    div()
        .w(px(size))
        .h(px(size))
        .rounded(px(radius))
        .keep_corners()
        .flex_shrink_0()
        .border_1()
        .border_color(border)
        .bg(ink(0x0d151b))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(font_size))
        .text_color(text_color)
        .child(if let Some(img_arc) = avatar {
            img(img_arc)
                .size_full()
                .rounded(px(inner_radius))
                .keep_corners()
                .into_any_element()
        } else {
            div().child(user_initials(name)).into_any_element()
        })
}

/// Renders a contained rounded image attachment or resolved GIF preview inside a message card,
/// without room to spare around it.
pub(super) fn contained_image_box(image: Arc<RenderImage>, max_w: f32, max_h: f32) -> Div {
    let own = image.size(0);
    let (width, height) = (own.width.0.max(1) as f32, own.height.0.max(1) as f32);
    let fits = (max_w / width).min(max_h / height).min(1.0);
    div().mt(px(4.0)).child(
        img(image)
            .w(px(width * fits))
            .h(px(height * fits))
            .rounded(px(6.0))
            .object_fit(ObjectFit::Contain),
    )
}
