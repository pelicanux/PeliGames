//! Shared searchable Proton menu for installation drafts and game settings.
use super::{input::TextInput, palette};
use gpui::{prelude::*, *};

pub fn query(placeholder: String, scale: f32, cx: &mut Context<TextInput>) -> TextInput {
    let mut input = TextInput::new(placeholder, cx);
    input.compact_chrome = true;
    input.compact_font_size = 13. * scale;
    input.compact_font_family = super::typography::BODY.into();
    input
}

pub fn content(
    query: Entity<TextInput>,
    rows: Vec<AnyElement>,
    manage: AnyElement,
    empty: String,
    max_height: f32,
    scale: f32,
    cx: &App,
) -> Div {
    let no_rows = rows.is_empty();
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .relative()
                .mx(px(3.))
                .mt(px(2.))
                .h(px(38.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(10.))
                .border_1()
                .border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.55))
                .bg(palette(cx).card)
                .child(
                    super::icons::icon(cx, "search")
                        .size(px(14.))
                        .text_color(rgb(palette(cx).muted)),
                )
                .child(div().flex_1().min_w_0().child(query)),
        )
        .child(
            div()
                .id("proton-picker-list")
                .debug_selector(|| "proton-picker-list".into())
                .max_h(px((max_height - 84.).max(56.)))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .when(no_rows, |d| {
                    d.child(
                        div()
                            .p(px(8.))
                            .text_size(px(12. * scale))
                            .text_color(rgb(palette(cx).muted))
                            .child(empty),
                    )
                })
                .children(rows),
        )
        .child(
            div()
                .pt(px(4.))
                .border_t_1()
                .border_color(palette(cx).line)
                .child(manage),
        )
}
