//! ConfirmModal: a short question with one way out and one way ahead.
use crate::widgets::{button, icons::icon, palette, typography};
use gpui::{prelude::*, *};

pub(crate) struct Confirm<'a> {
    /// Prefix of every identifier inside the dialog.
    pub id: &'static str,
    pub title: String,
    pub message: String,
    pub cancel: String,
    pub accept: String,
    pub tone: u32,
    pub busy: bool,
    pub scale: f32,
    /// Cancel and accept, in this order.
    pub focus: &'a [FocusHandle; 2],
    pub material: &'a super::Material,
}

type Answer<S> = fn(&mut S, &mut Window, &mut Context<S>);

pub(crate) fn layer<S: 'static>(
    confirm: Confirm<'_>,
    window: &mut Window,
    cx: &mut Context<S>,
    cancel: Answer<S>,
    accept: Answer<S>,
) -> AnyElement {
    let colors = palette(cx);
    let (id, scale, busy) = (confirm.id, confirm.scale, confirm.busy);
    let part = move |name: &str| SharedString::from(format!("{id}-{name}"));
    let tone = Hsla::from(rgb(confirm.tone));
    if !confirm.focus.iter().any(|f| f.contains_focused(window, cx)) {
        confirm.focus[0].focus(window);
    }
    let answer = |name: &'static str,
                  label: String,
                  focus: &FocusHandle,
                  answer: Answer<S>,
                  cx: &mut Context<S>| {
        button(cx, part(name), label)
            .debug_selector(move || format!("{id}-{name}"))
            .track_focus(focus)
            .focusable()
            .h(px(38.))
            .px(px(14.))
            .rounded(px(12.))
            .when(busy, |d| d.opacity(0.5))
            .when(!busy, |d| {
                d.on_click(cx.listener(move |s, event: &ClickEvent, window, cx| {
                    if !matches!(event, ClickEvent::Keyboard(_)) {
                        answer(s, window, cx);
                    }
                }))
                .on_key_down(cx.listener(
                    move |s, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            answer(s, window, cx);
                            cx.stop_propagation();
                        }
                    },
                ))
            })
    };
    let cancel_button = answer("cancel", confirm.cancel, &confirm.focus[0], cancel, cx);
    let accept_button = answer("accept", confirm.accept, &confirm.focus[1], accept, cx)
        .bg(tone.opacity(0.18))
        .border_color(tone.opacity(0.4));
    let header = div()
        .relative()
        .debug_selector(move || format!("{id}-header"))
        .min_h(px(68.))
        .pt(px(20.))
        .pb(px(16.))
        .pl(px(24.))
        .pr(px(68.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(
            icon(cx, "runner-warning")
                .size(px(21.))
                .flex_shrink_0()
                .text_color(tone),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(18. * scale))
                .line_height(px(24. * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .child(confirm.title),
        )
        .child(
            div()
                .id(part("close"))
                .absolute()
                .top(px(18.))
                .right(px(18.))
                .size(px(28.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .child(icon(cx, "close").size(px(15.)))
                .when(!busy, |d| {
                    d.cursor_pointer()
                        .hover(|d| d.bg(colors.card2))
                        .on_click(cx.listener(move |s, _, window, cx| cancel(s, window, cx)))
                }),
        );
    let body = div()
        .id(part("body"))
        .debug_selector(move || format!("{id}-body"))
        .relative()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(24.))
        .pb(px(22.))
        .text_size(px(14. * scale))
        .line_height(px(21. * scale))
        .text_color(rgb(colors.muted))
        .child(confirm.message);
    let footer = div()
        .relative()
        .flex_shrink_0()
        .px(px(24.))
        .py(px(14.))
        .border_t_1()
        .border_color(colors.line)
        .bg(rgba(0x0000000f))
        .rounded_b(px(22.))
        .flex()
        .flex_wrap()
        .justify_end()
        .gap(px(8.))
        .child(cancel_button)
        .child(accept_button);
    let focus = confirm.focus.clone();
    div()
        .id(part("overlay"))
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x000000b3))
        .backdrop_blur(super::backdrop_blur(cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .id(id)
                .debug_selector(move || id.into())
                .relative()
                .w(px(450.))
                .max_w(relative(0.95))
                .max_h(relative(0.95))
                .flex()
                .flex_col()
                .rounded(px(22.))
                .clip_corners()
                .font_family(typography::BODY)
                .text_color(rgb(colors.text))
                .child(confirm.material.layer(colors))
                .on_key_down(cx.listener(move |s, event: &KeyDownEvent, window, cx| {
                    match event.keystroke.key.as_str() {
                        "escape" if !busy => cancel(s, window, cx),
                        "escape" => {}
                        "tab" => focus[usize::from(focus[0].is_focused(window))].focus(window),
                        _ => return,
                    }
                    cx.stop_propagation();
                }))
                .child(header)
                .child(body)
                .child(footer),
        )
        .into_any_element()
}
