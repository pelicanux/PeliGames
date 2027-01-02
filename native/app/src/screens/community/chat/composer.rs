//! Chat message composer: typing banner, reply/edit indicators, attachments, emoji picker, and send button.
use super::super::crt::*;
use crate::{state::Shell, widgets::icons::icon_colored};
use gpui::{prelude::*, *};

impl Shell {
    pub(super) fn matrix_chat_composer(
        &mut self,
        joined: bool,
        encrypted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale * letters();
        let accent = crate::widgets::palette(cx).accent;
        let t_chat = |k| self.matrix_text("ui-matrix-chat-panel", k);
        let me = self.community.session.user_id.as_deref().unwrap_or("");
        let ignored = &self.community.session.ignored;

        let channels = &self.community.channels;
        let typing_names: Vec<String> = channels
            .rooms
            .get(&channels.selected_room)
            .map(|r| {
                r.typing
                    .iter()
                    .filter(|u| !ignored.contains(*u) && *u != me)
                    .map(|u| self.community.display_name(u))
                    .collect()
            })
            .unwrap_or_default();
        let composer_disabled = self.community.chat.busy || encrypted || !joined;
        let has_text = !self
            .community
            .chat
            .composer
            .read(cx)
            .content
            .trim()
            .is_empty();

        let compose_banner = if !typing_names.is_empty() {
            div()
                .text_size(px(13.0 * scale))
                .text_color(ink(CRT_GREEN))
                .child(if typing_names.len() > 3 {
                    t_chat("several_people_are_typing")
                } else {
                    format!(
                        "> {} {}",
                        typing_names.join(", "),
                        if typing_names.len() > 1 {
                            t_chat("are_typing")
                        } else {
                            t_chat("is_typing")
                        }
                    )
                })
                .into_any_element()
        } else if self.community.chat.editing.is_some() {
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(13.5 * scale))
                .text_color(ink(CRT_YELLOW))
                .child(format!("✎ {}", t_chat("editing_your_message_esc_cancels")))
                .child(
                    div()
                        .id("matrix-cancel-edit")
                        .cursor_pointer()
                        .px(px(6.0))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.community.chat.editing = None;
                            s.community.chat.composer.update(cx, |i, cx| i.clear(cx));
                            cx.notify();
                        }))
                        .child("✕"),
                )
                .into_any_element()
        } else if let Some(reply) = &self.community.chat.reply_to {
            let rname = self.community.display_name(&reply.sender);
            let rprev: String = reply.body.chars().take(72).collect();
            div()
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(13.5 * scale))
                .text_color(ink(CRT_MINT))
                .child(format!("↳ {} {rname}: {rprev}", t_chat("replying_to")))
                .child(
                    div()
                        .id("matrix-cancel-reply")
                        .cursor_pointer()
                        .px(px(6.0))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.community.chat.reply_to = None;
                            cx.notify();
                        }))
                        .child("✕"),
                )
                .into_any_element()
        } else {
            div()
                .text_size(px(15.5 * scale))
                .text_color(ink(CRT_SUBTLE))
                .child(t_chat(
                    "message_enter_sends_shift_enter_new_line_me_for_actions",
                ))
                .into_any_element()
        };

        let emoji_grid = (self.community.chat.emoji_open && !composer_disabled).then(|| {
            let grid = div()
                .id("matrix-emoji-popover")
                .occlude()
                .w(px(336.0))
                .p(px(8.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(ink(CRT_STATUS_BORDER))
                .bg(ink(CRT_STATUS_BG))
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    if !s.anchor_contains("matrix-emoji-btn", e.position) {
                        s.community.chat.emoji_open = false;
                        cx.notify();
                    }
                }))
                .child(self.community.chat.emojis.clone());
            deferred(
                anchored()
                    .anchor(Corner::BottomRight)
                    .offset(point(px(27.0), px(-8.0)))
                    .snap_to_window_with_margin(px(8.0))
                    .child(grid),
            )
            .with_priority(10)
        });

        div()
            .relative()
            .px(px(14.0))
            .py(px(10.0))
            .border_t_1()
            .border_color(ink(CRT_STATUS_BORDER))
            .bg(ink(CRT_STATUS_BG))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(compose_banner)
            .children(self.matrix_files(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("matrix-attach-btn")
                            .w(px(36.0))
                            .h(px(36.0))
                            .rounded(px(2.0))
                            .border_1()
                            .border_color(ink(CRT_STATUS_BORDER))
                            .bg(ink(0x0b1218))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(!composer_disabled, |d| {
                                d.cursor_pointer()
                                    .hover(|h| h.bg(ink_a(0xb4ffcd18)))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.pick_matrix_files(cx);
                                    }))
                            })
                            .when(composer_disabled, |d| d.opacity(0.4))
                            .child(icon_colored("matrix-plus", rgb(accent)).size(px(19.0))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px(px(10.0))
                            .py(px(6.0))
                            .rounded(px(2.0))
                            .border_1()
                            .border_color(ink(CRT_STATUS_BORDER))
                            .bg(ink(0x060a0e))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .on_key_down(cx.listener(|s, ev: &KeyDownEvent, _, cx| {
                                if ev.keystroke.key == "enter" && !ev.keystroke.modifiers.shift {
                                    s.submit_matrix_composer(cx);
                                    cx.stop_propagation();
                                } else {
                                    let non_empty = !s
                                        .community
                                        .chat
                                        .composer
                                        .read(cx)
                                        .content
                                        .trim()
                                        .is_empty();
                                    s.send_matrix_typing(non_empty, cx);
                                }
                            }))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(ink(CRT_MINT))
                                    .when(!composer_disabled, |d| {
                                        d.child(self.community.chat.composer.clone())
                                    })
                                    .when(composer_disabled, |d| {
                                        d.text_size(px(18.0 * scale))
                                            .text_color(ink(CRT_DIM))
                                            .child(t_chat("type_your_message"))
                                    }),
                            )
                            .child(
                                div()
                                    .relative()
                                    .child(
                                        div()
                                            .id("matrix-emoji-btn")
                                            .debug_selector(|| "matrix-emoji-btn".into())
                                            .p(px(4.0))
                                            .rounded(px(2.0))
                                            .when(!composer_disabled, |d| {
                                                d.cursor_pointer()
                                                    .hover(|h| h.bg(ink_a(0xb4ffcd18)))
                                                    .on_click(cx.listener(|s, _, _, cx| {
                                                        s.community.chat.emoji_open =
                                                            !s.community.chat.emoji_open;
                                                        cx.notify();
                                                    }))
                                            })
                                            .when(composer_disabled, |d| d.opacity(0.4))
                                            .child(crate::widgets::hint::anchor(
                                                self.hints.register(
                                                    "matrix-emoji-btn".into(),
                                                    String::new(),
                                                ),
                                            ))
                                            .child(
                                                icon_colored("matrix-emoji", ink(CRT_MUTED))
                                                    .size(px(19.0)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .top(px(0.0))
                                            .left(px(0.0))
                                            .children(emoji_grid),
                                    ),
                            ),
                    )
                    .child({
                        let written = has_text || !self.community.chat.files.is_empty();
                        let active = !composer_disabled && written;
                        let key_color = if active {
                            ink(CRT_MINT)
                        } else {
                            ink(CRT_SUBTLE)
                        };
                        div()
                            .id("matrix-send-btn")
                            .debug_selector(|| "matrix-send-btn".into())
                            .relative()
                            .w(px(46.0))
                            .h(px(52.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_shrink_0()
                            .when(active, |d| {
                                d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                                    s.submit_matrix_composer(cx);
                                }))
                            })
                            .when(!active, |d| d.opacity(0.45))
                            .child(
                                icon_colored("matrix-enter-key", key_color)
                                    .w(px(44.0))
                                    .h(px(50.0)),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .top(px(9.0))
                                    .left(px(8.0))
                                    .right(px(6.0))
                                    .text_center()
                                    .font_family(lettering())
                                    .text_size(px(13.0 * scale))
                                    .text_color(key_color)
                                    .child("Enter"),
                            )
                    }),
            )
            .into_any_element()
    }
}
