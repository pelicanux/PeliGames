//! The outline of what is in focus, readable from a distance.
use crate::widgets::palette;
use gpui::{prelude::*, *};

/// Goes over the focused element, as its child. `scale` is the one of the screen and `radius`
/// the one of the element, which must not clip its content.
pub(crate) fn ring(radius: f32, scale: f32, cx: &App) -> Div {
    let (width, gap) = (3. * scale, 3. * scale);
    div()
        .absolute()
        .inset(px(-(width + gap)))
        .rounded(px(radius + width + gap))
        .border(px(width))
        .border_color(rgb(palette(cx).accent))
}
