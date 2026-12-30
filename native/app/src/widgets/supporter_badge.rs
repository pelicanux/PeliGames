//! Supporter badge matching `MatrixSupporterBadge.tsx` (11x8 pixel emblem + localized tooltip/pill).
use super::palette;
use gpui::{prelude::*, *};

const INVADER_ROWS: [u16; 8] = [
    0b00100000100,
    0b00010001000,
    0b00111111100,
    0b01101110110,
    0b11111111111,
    0b10111111101,
    0b10100000101,
    0b00011011000,
];

/// Paints the 11x8 pixel invader emblem at the requested dimensions.
pub(super) fn invader_canvas(color: u32, w: f32, h: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let cell_w = f32::from(bounds.size.width) / 11.0;
            let cell_h = f32::from(bounds.size.height) / 8.0;
            for (row_idx, mask) in INVADER_ROWS.iter().enumerate() {
                for col_idx in 0..11usize {
                    if (mask & (1 << (10 - col_idx))) != 0 {
                        let cell = Bounds::new(
                            point(
                                bounds.origin.x + px(col_idx as f32 * cell_w),
                                bounds.origin.y + px(row_idx as f32 * cell_h),
                            ),
                            size(px(cell_w.max(1.0)), px(cell_h.max(1.0))),
                        );
                        window.paint_quad(fill(cell, rgb(color)));
                    }
                }
            }
        },
    )
    .w(px(w))
    .h(px(h))
    .flex_shrink_0()
}

/// Renders the compact 11x8 pixel invader supporter icon without a text pill.
pub fn supporter_icon(color: u32, scale: f32) -> Div {
    div()
        .debug_selector(|| "supporter-icon".into())
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(invader_canvas(color, 15.0 * scale, 11.0 * scale))
}

/// Renders the supporter badge pill with the 11x8 pixel invader emblem and localized label.
pub fn supporter_badge(cx: &App, label: String, scale: f32) -> Div {
    let accent = palette(cx).accent;
    let tint = Hsla::from(rgb(accent));
    let px_size = 1.5 * scale;
    let w = 11.0 * px_size;
    let h = 8.0 * px_size;

    div()
        .debug_selector(|| "supporter-badge".into())
        .flex()
        .items_center()
        .gap(px(7. * scale))
        .px(px(10. * scale))
        .py(px(5. * scale))
        .rounded(px(999.))
        .border_1()
        .border_color(tint.opacity(0.45))
        .bg(tint.opacity(0.14))
        .child(invader_canvas(accent, w, h))
        .child(
            div()
                .text_size(px(11.5 * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette(cx).text))
                .child(label),
        )
}
