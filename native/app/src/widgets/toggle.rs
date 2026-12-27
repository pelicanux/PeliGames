//! Native preference switch; dimensions from preferences.css.
use super::{icons::icon_colored, palette};
use gpui::{prelude::*, *};
use peligames_desktop::interface::InterfaceTheme;
pub fn row(cx: &App, id: &'static str, title: String, hint: String, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .focusable()
        .py(px(10.))
        .flex()
        .items_center()
        .gap(px(12.))
        .cursor_pointer()
        .child(
            div()
                .relative()
                .w(px(40.))
                .h(px(23.))
                .flex_shrink_0()
                .rounded_full()
                .border_1()
                .border_color(rgba(0xffffff33))
                .bg(match (palette(cx).theme, on) {
                    (InterfaceTheme::Hackerman, true) => rgb(palette(cx).tones.button),
                    (InterfaceTheme::Hackerman, false) => rgb(0x35523e),
                    (_, true) => rgb(palette(cx).accent),
                    (_, false) => rgba(0xffffff1f),
                })
                .child(
                    div()
                        .absolute()
                        .top(px(2.))
                        .left(px(if on { 19. } else { 2. }))
                        .size(px(17.))
                        .rounded_full()
                        .bg(rgb(0xe2e8f0)),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(14.)).child(title))
                .when(!hint.is_empty(), |d| {
                    d.child(
                        div()
                            .mt(px(4.))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(rgb(palette(cx).muted))
                            .child(hint),
                    )
                }),
        )
}

/// Preservation choices use a checkbox on the right, as MaintenancePreferences.
pub fn keep(cx: &App, id: &'static str, title: String, hint: String, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .focusable()
        .py(px(16.))
        .flex()
        .items_center()
        .gap(px(24.))
        .cursor_pointer()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .mt(px(5.))
                        .text_size(px(13.))
                        .line_height(px(19.5))
                        .text_color(rgb(palette(cx).muted))
                        .child(hint),
                ),
        )
        .child(
            div()
                .size(px(18.))
                .flex_shrink_0()
                .rounded(px(3.))
                .border_1()
                .border_color(palette(cx).line)
                .bg(if on { rgb(palette(cx).accent) } else { rgba(0) })
                .text_color(rgb(0xffffff))
                .text_size(px(13.))
                .flex()
                .justify_center()
                .items_center()
                .child(if on { "✓" } else { "" }),
        )
}

pub fn option(cx: &App, id: impl Into<ElementId>, on: bool, disabled: bool) -> Stateful<Div> {
    let colors = palette(cx);
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(44.))
        .h(px(26.))
        .rounded_full()
        .p(px(3.))
        .flex()
        .items_center()
        .justify_end()
        .when(!on, |d| d.justify_start())
        .bg(if on {
            Hsla::from(rgb(colors.accent))
        } else {
            Hsla::from(rgb(if colors.light { 0xcbd5e1 } else { 0x41434e }))
        })
        .when(disabled, |d| d.opacity(0.45))
        .when(!disabled, |d| d.cursor_pointer())
        .child(div().size(px(20.)).rounded_full().bg(white()))
}

/// Compact rail from modSwitch.css; the component owns its checked value.
pub fn rail(cx: &App, id: impl Into<ElementId>, on: bool, disabled: bool) -> Stateful<Div> {
    let p = palette(cx);
    div()
        .id(id)
        .relative()
        .w(px(40.))
        .h(px(28.))
        .flex_shrink_0()
        .when(disabled, |d| d.opacity(0.45))
        .when(!disabled, |d| d.cursor_pointer())
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(10.))
                .w(px(40.))
                .h(px(8.))
                .rounded(px(5.))
                .bg(if on {
                    Hsla::from(rgb(p.accent)).opacity(0.35)
                } else {
                    rgba(0x8c96ac5c).into()
                }),
        )
        .child(
            div()
                .absolute()
                .left(px(if on { 25. } else { 0. }))
                .top(px(5.))
                .w(px(15.))
                .h(px(18.))
                .rounded(px(5.))
                .bg(rgb(if on {
                    p.accent
                } else if p.light {
                    0x687387
                } else {
                    0xbec5d3
                })),
        )
}

/// The square of an `input[type=checkbox]`; its label belongs to the caller.
pub fn checkbox(cx: &App, on: bool) -> Div {
    let colors = palette(cx);
    div()
        .size(px(17.))
        .flex_shrink_0()
        .rounded(px(3.))
        .border_1()
        .border_color(if on { rgb(colors.accent) } else { rgb(colors.muted) })
        .flex()
        .items_center()
        .justify_center()
        .when(on, |square| {
            square.bg(rgb(colors.accent)).child(
                icon_colored("interface-check", rgb(colors.tones.foreground)).size(px(13.)),
            )
        })
}
