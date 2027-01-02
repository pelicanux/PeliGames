//! Standard modal frame with a fixed header and optional footer around the scrollable body.
use crate::widgets::{button_frame, icons::icon, palette};
use gpui::{prelude::*, *};

pub(crate) fn action(
    cx: &App,
    id: &'static str,
    glyph: &str,
    label: String,
    primary: bool,
    disabled: bool,
) -> Stateful<Div> {
    let p = palette(cx);
    let accent = Hsla::from(rgb(p.accent));
    button_frame(cx, id)
        .debug_selector(move || id.into())
        .h(px(32.))
        .gap(px(7.))
        .rounded(px(9.))
        .font_weight(FontWeight::MEDIUM)
        .when(primary, |d| {
            d.bg(accent.opacity(0.20))
                .border_color(accent.opacity(0.55))
        })
        .when(disabled, |d| d.opacity(0.45).cursor_default())
        .when(!disabled, |d| {
            d.hover(|d| {
                d.bg(if primary {
                    accent.opacity(0.30)
                } else {
                    p.card.into()
                })
                .border_color(accent.opacity(0.55))
            })
        })
        .when(!glyph.is_empty(), |d| {
            d.child(icon(cx, glyph).size(px(15.)).text_color(rgb(p.accent)))
        })
        .when(!label.is_empty(), |d| d.child(label))
}

pub(crate) fn close_button(cx: &App, id: &'static str, disabled: bool) -> Stateful<Div> {
    action(cx, id, "", String::new(), false, disabled)
        .size(px(27.))
        .flex_shrink_0()
        .px_0()
        .rounded_full()
        .child(icon(cx, "close").size(px(12.)))
}

/// What every dialog has at its top: its drawing and its name, in the room that is left.
pub(crate) fn heading(cx: &App, drawing: &str, title: String) -> Div {
    let p = palette(cx);
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .size(px(34.))
                .flex_shrink_0()
                .rounded(px(10.))
                .bg(Hsla::from(rgb(p.accent)).opacity(0.14))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(cx, drawing).size(px(17.)).text_color(rgb(p.accent))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(rgb(p.text))
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(16. * p.text_scale))
                .child(title),
        )
}

pub(crate) struct Frame<'a> {
    pub id: &'static str,
    pub close_id: &'static str,
    pub icon: &'static str,
    pub top: Pixels,
    pub title: String,
    pub focus: &'a FocusHandle,
    pub material: &'a super::Material,
    pub busy: bool,
    pub scroll_body: bool,
}

pub(crate) fn modal<S: 'static>(
    cx: &mut Context<S>,
    frame: Frame<'_>,
    body: Div,
    actions: impl Into<Option<Div>>,
    close: fn(&mut S, &mut Window, &mut Context<S>),
) -> AnyElement {
    modal_with_width(cx, frame, body, actions, close, px(740.))
}

pub(crate) fn modal_with_width<S: 'static>(
    cx: &mut Context<S>,
    frame: Frame<'_>,
    body: Div,
    actions: impl Into<Option<Div>>,
    close: fn(&mut S, &mut Window, &mut Context<S>),
    width: Pixels,
) -> AnyElement {
    let p = palette(cx);
    let id = frame.id;
    div()
        .absolute()
        .top(frame.top)
        .bottom_0()
        .left_0()
        .right_0()
        .occlude()
        .bg(rgba(0x00000090))
        .backdrop_blur(super::backdrop_blur(cx))
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |shell, _, window, cx| {
                close(shell, window, cx);
                cx.stop_propagation();
            }),
        )
        .child(
            div()
                .id(id)
                .debug_selector(move || id.into())
                .relative()
                .w(width)
                .max_w(relative(0.94))
                .max_h(relative(0.94))
                .rounded(px(22.))
                .clip_corners()
                .border_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .overflow_hidden()
                .track_focus(frame.focus)
                .text_color(rgb(p.text))
                .text_size(px(13. * p.text_scale))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_key_down(cx.listener(move |shell, e: &KeyDownEvent, window, cx| {
                    if e.keystroke.key == "escape" {
                        close(shell, window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(frame.material.layer(p))
                .child(
                    div()
                        .relative()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .px(px(20.))
                        .py(px(12.))
                        .border_b_1()
                        .border_color(p.line)
                        .child(heading(cx, frame.icon, frame.title))
                        .child(close_button(cx, frame.close_id, frame.busy).on_click(
                            cx.listener(move |shell, _, window, cx| close(shell, window, cx)),
                        )),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("{}-body", frame.id)))
                        .relative()
                        .min_h_0()
                        .when(frame.scroll_body, |d| {
                            d.overflow_y_scroll().px(px(20.)).py(px(16.))
                        })
                        .when(!frame.scroll_body, |d| {
                            d.flex().flex_col().overflow_hidden()
                        })
                        .child(body),
                )
                .children(actions.into().map(|actions| {
                    div()
                        .relative()
                        .flex_shrink_0()
                        .px(px(20.))
                        .py(px(12.))
                        .border_t_1()
                        .border_color(p.line)
                        .child(actions)
                })),
        )
        .into_any_element()
}
