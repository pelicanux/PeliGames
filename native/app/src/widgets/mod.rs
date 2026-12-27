pub mod accent_tones;
pub mod artwork;
pub mod brand;
pub mod background;
pub mod category_rail;
pub mod dialog;
pub mod facets;
pub mod file_filter;
pub mod hint;
pub mod icons;
pub mod input;
pub mod motion;
pub mod nav_subtitle;
pub mod neon;
pub mod progress_ring;
pub mod scrollbar;
pub mod selection;
pub mod proton_picker;
pub mod supporter_badge;
pub mod theme;
pub mod typography;
pub mod theme_sample;
pub mod toggle;
pub mod window_control;
use gpui::{prelude::*, *};
pub use theme::palette;
pub fn button(cx: &App, id: impl Into<ElementId>, label: impl IntoElement) -> Stateful<Div> {
    button_frame(cx, id)
        .hover(|s| s.bg(palette(cx).card))
        .child(label)
}
pub fn button_frame(cx: &App, id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap_2()
        .h(px(34.))
        .px_3()
        .rounded_lg()
        .bg(palette(cx).card2)
        .border_1()
        .border_color(rgb(palette(cx).border))
        .text_color(rgb(palette(cx).text))
        .text_size(px(12.))
        .when(neon::active(cx), |b| b.font_family(typography::WAVE))
        .cursor_pointer()
}
pub fn heading(cx: &App, title: impl IntoElement, description: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .mb_5()
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .child(title),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(palette(cx).muted))
                .child(description),
        )
}
pub fn panel(cx: &App) -> Div {
    div()
        .p_4()
        .rounded_xl()
        .border_1()
        .border_color(rgb(palette(cx).border))
        .bg(rgb(palette(cx).surface))
        .flex()
        .flex_col()
        .gap_3()
}
pub fn row(cx: &App, title: impl IntoElement, description: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .py_3()
        .border_b_1()
        .border_color(rgb(palette(cx).border))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(palette(cx).muted))
                .child(description),
        )
}

pub fn format_transfer_bytes(value: f64) -> String {
    let value = if value.is_finite() { value.max(0.) } else { 0. };
    let units = ["B", "kB", "MB", "GB"];
    let index = if value > 0. {
        ((value.log10() / 3.).floor().max(0.) as usize).min(3)
    } else {
        0
    };
    let value = value / 1000_f64.powi(index as i32);
    if index == 0 {
        format!("{value:.0} {}", units[index])
    } else {
        format!("{value:.1} {}", units[index])
    }
}

pub mod horizontal_scrollbar;
