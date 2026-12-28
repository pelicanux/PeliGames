//! The bar that says what the keys do where the focus is.
use super::metrics::{BODY, HINTS, MARGIN, Metrics, SMALL};
use crate::widgets::palette;
use gpui::{prelude::*, *};

/// `hints` are pairs of a key and its action.
pub(super) fn bar(hints: Vec<(String, String)>, metrics: &Metrics, cx: &App) -> Div {
    let colors = palette(cx);
    div()
        .debug_selector(|| "full-screen-hints".into())
        .absolute()
        .bottom_0()
        .left_0()
        .w_full()
        .h(metrics.px(HINTS))
        .px(metrics.px(MARGIN))
        .flex()
        .items_center()
        .gap(metrics.px(28.))
        .border_t_1()
        .border_color(colors.line)
        .children(hints.into_iter().map(|(key, action)| {
            div()
                .flex()
                .items_center()
                .gap(metrics.px(10.))
                .child(
                    div()
                        .min_w(metrics.px(32.))
                        .px(metrics.px(9.))
                        .py(metrics.px(3.))
                        .rounded(metrics.px(7.))
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(colors.card2)
                        .text_center()
                        .text_size(metrics.px(SMALL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(key),
                )
                .child(div().text_size(metrics.px(BODY)).text_color(rgb(colors.muted)).child(action))
        }))
}
