//! Individual chat message card, inline reply/reactions/moderation, and context menu.
use super::super::crt::*;
use super::super::media::contained_image_box;
use super::super::media::{avatar_tile, extract_gif_links, extract_urls};
use super::super::session::UserMenuState;
use super::state::{MessageMenuState, MessagePendingKind, PendingMessageAction};
use crate::{state::Shell, widgets::supporter_badge::supporter_icon};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::ChatMessage;

const REACTIONS: [&str; 8] = ["👍", "❤️", "😂", "😮", "😢", "🔥", "🎮", "✅"];

impl Shell {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn matrix_chat_message_row(
        &self,
        m_idx: usize,
        msg: &ChatMessage,
        me: &str,
        replied: Option<&ChatMessage>,
        is_mention: bool,
        is_supporter: bool,
        grouped: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale * letters();
        let accent = crate::widgets::palette(cx).accent;
        let t_chat = |k| self.matrix_text("ui-matrix-chat-panel", k);

        let sender_name = self.community.display_name(&msg.sender);
        let color = user_color(&msg.sender);
        let is_notice = msg.msgtype == "m.notice";
        let avatar = self
            .community
            .media
            .avatars
            .get(&msg.sender)
            .and_then(|v| v.clone());
        let time_str = crate::widgets::clock::time_of_day(msg.ts);

        let msg_for_reply = msg.clone();
        let msg_for_menu = msg.clone();
        let msg_id_react = msg.id.clone();
        let sender_click = msg.sender.clone();

        let mut body_col = div().flex_1().min_w_0().flex().flex_col().gap(px(3.0));

        let header_row = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id(("matrix-msg-author", m_idx))
                            .cursor_pointer()
                            .text_size(px(19.0 * scale))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color)
                            .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                let pos = ev.position();
                                s.community.session.user_menu = Some(UserMenuState {
                                    user_id: sender_click.clone(),
                                    profile_only: true,
                                    picture_enlarged: false,
                                    anchor: Some(MenuAnchor {
                                        x: f32::from(pos.x),
                                        y: f32::from(pos.y),
                                    }),
                                });
                                cx.notify();
                            }))
                            .child(sender_name.clone()),
                    )
                    .when(is_supporter, |d| {
                        d.child(supporter_icon(tone(0xa0dba5), scale * 1.0))
                    })
                    .child(
                        div()
                            .font_family(code_lettering())
                            .text_size(px(12.5 * scale))
                            .text_color(ink(CRT_DIM))
                            .child(time_str),
                    )
                    .when(msg.edited, |d| {
                        d.child(
                            div()
                                .text_size(px(13.5 * scale))
                                .text_color(ink(CRT_DIM))
                                .child(t_chat("edited")),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id(("matrix-reply-btn", m_idx))
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(ink_a(0xb4ffcd22))
                            .text_size(px(14.0 * scale))
                            .text_color(ink(CRT_MUTED))
                            .hover(|h| h.text_color(ink(CRT_MINT)))
                            .on_click(cx.listener(move |s, _, window, cx| {
                                s.community.chat.editing = None;
                                s.community.chat.reply_to = Some(msg_for_reply.clone());
                                s.community.chat.composer.focus_handle(cx).focus(window);
                                cx.notify();
                            }))
                            .child(t_chat("reply")),
                    )
                    .child(
                        div()
                            .id(("matrix-react-btn", m_idx))
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(ink_a(0xb4ffcd22))
                            .text_size(px(14.0 * scale))
                            .text_color(ink(CRT_MUTED))
                            .hover(|h| h.text_color(ink(CRT_MINT)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if s.community.chat.reacting_event.as_deref() == Some(&msg_id_react)
                                {
                                    s.community.chat.reacting_event = None;
                                } else {
                                    s.community.chat.reacting_event = Some(msg_id_react.clone());
                                }
                                cx.notify();
                            }))
                            .child(t_chat("react")),
                    )
                    .child(
                        div()
                            .id(("matrix-more-btn", m_idx))
                            .cursor_pointer()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(ink_a(0xb4ffcd22))
                            .text_size(px(14.0 * scale))
                            .text_color(ink(CRT_MUTED))
                            .hover(|h| h.text_color(ink(CRT_MINT)))
                            .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                let pos = ev.position();
                                s.community.chat.message_menu = Some(MessageMenuState {
                                    message: msg_for_menu.clone(),
                                    anchor: MenuAnchor {
                                        x: f32::from(pos.x),
                                        y: f32::from(pos.y),
                                    },
                                });
                                cx.notify();
                            }))
                            .child("⋯"),
                    ),
            );
        if !grouped {
            body_col = body_col.child(header_row);
        }

        // Reply quote
        if msg.reply_to.is_some() {
            let reply_line = if let Some(rep) = replied {
                let rname = self.community.display_name(&rep.sender);
                let preview: String = rep.body.chars().take(110).collect();
                format!("↳ {rname}: {preview}")
            } else {
                format!("↳ {}", t_chat("reply_to_an_earlier_message"))
            };
            body_col = body_col.child(
                div()
                    .px(px(8.0))
                    .py(px(3.0))
                    .border_l_2()
                    .border_color(ink_a(0xb4ffcd55))
                    .bg(ink_a(0x0d151b80))
                    .text_size(px(16.0 * scale))
                    .text_color(ink(CRT_MUTED))
                    .child(reply_line),
            );
        }

        // Body text + clickable web URLs + GIF/image previews
        let gif_links = extract_gif_links(&msg.body);
        let only_gif_link = gif_links.len() == 1
            && self
                .community
                .media
                .gifs
                .get(&gif_links[0])
                .and_then(|g| g.as_ref())
                .is_some()
            && msg.body.trim() == gif_links[0];

        if msg.msgtype != "m.image" && !only_gif_link {
            let prefix = if msg.msgtype == "m.emote" {
                format!("* {sender_name} ")
            } else if msg.msgtype == "m.file" {
                format!("[{}] ", t_chat("file"))
            } else {
                String::new()
            };
            let full_text = format!("{prefix}{}", msg.body);
            let urls = extract_urls(&full_text);
            if urls.is_empty() {
                body_col = body_col.child(
                    div()
                        .text_size(px(18.5 * scale))
                        .text_color(if is_notice {
                            ink(CRT_MUTED)
                        } else {
                            ink(CRT_TEXT)
                        })
                        .child(full_text),
                );
            } else {
                let mut text_flow = div().flex().flex_wrap().items_baseline().gap(px(4.0));
                text_flow = text_flow.child(
                    div()
                        .text_size(px(18.5 * scale))
                        .text_color(ink(CRT_TEXT))
                        .child(full_text.clone()),
                );
                for (u_idx, u) in urls.into_iter().take(4).enumerate() {
                    let url_str = u.to_string();
                    text_flow = text_flow.child(
                        div()
                            .id(("matrix-link", m_idx * 16 + u_idx))
                            .cursor_pointer()
                            .text_size(px(17.0 * scale))
                            .text_color(ink(CRT_LINK))
                            .hover(|h| h.underline())
                            .on_click(move |_, _, cx| {
                                cx.open_url(&url_str);
                            })
                            .child(u.to_string()),
                    );
                }
                body_col = body_col.child(text_flow);
            }
        }

        if msg.msgtype == "m.image"
            && let Some(mxc) = &msg.url
            && let Some(img_arc) = self.community.media.picture(mxc)
        {
            let (id, selector) = (msg.id.clone(), format!("matrix-picture-{}", msg.id));
            let picture = div()
                .id(("matrix-picture", m_idx))
                .debug_selector(move || selector)
                .cursor_pointer()
                .hover(|d| d.opacity(0.9))
                .child(contained_image_box(img_arc.clone(), 360.0, 260.0))
                .on_click(cx.listener(move |s, _, window, cx| s.view_matrix_picture(&id, window, cx)));
            body_col = body_col.child(div().flex().child(picture));
        }

        for glink in gif_links {
            if let Some(Some(gif_media)) = self.community.media.gifs.get(&glink)
                && let Some(img_arc) = self.community.media.image(&gif_media.src)
            {
                body_col = body_col.child(contained_image_box(img_arc.clone(), 320.0, 240.0));
            }
        }

        if self.community.chat.reacting_event.as_deref() == Some(&msg.id) {
            let mut picker = div()
                .mt(px(4.0))
                .p(px(4.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(ink_a(0xb4ffcd44))
                .bg(ink(CRT_STATUS_BG))
                .flex()
                .items_center()
                .gap(px(4.0));
            for (r_idx, emoji) in REACTIONS.iter().enumerate() {
                let target = msg.id.clone();
                let key = (*emoji).to_string();
                picker = picker.child(
                    div()
                        .id(("matrix-quick-react", m_idx * 16 + r_idx))
                        .cursor_pointer()
                        .px(px(6.0))
                        .py(px(2.0))
                        .rounded(px(4.0))
                        .hover(|h| h.bg(ink_a(0xb4ffcd22)))
                        .text_size(px(15.0 * scale))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.toggle_matrix_reaction(target.clone(), key.clone(), cx);
                        }))
                        .child(*emoji),
                );
            }
            body_col = body_col.child(picker);
        }

        if !msg.reactions.is_empty() {
            let mut rx_row = div().mt(px(4.0)).flex().flex_wrap().gap(px(5.0));
            for (rx_idx, (key, senders)) in msg.reactions.iter().enumerate() {
                let mine = !me.is_empty() && senders.iter().any(|(u, _)| u == me);
                let target = msg.id.clone();
                let k = key.clone();
                rx_row = rx_row.child(
                    div()
                        .id(("matrix-reaction-pill", m_idx * 32 + rx_idx))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(if mine { rgb(accent) } else { ink_a(0xb4ffcd33) })
                        .bg(if mine {
                            Hsla::from(rgb(accent)).opacity(0.22)
                        } else {
                            Hsla::from(ink_a(0x0d151bb0))
                        })
                        .text_size(px(13.0 * scale))
                        .text_color(ink(CRT_MINT))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.toggle_matrix_reaction(target.clone(), k.clone(), cx);
                        }))
                        .child(format!("{key} {}", senders.len())),
                );
            }
            body_col = body_col.child(rx_row);
        }

        if let Some(pending) = &self.community.chat.pending_action
            && pending.event_id == msg.id
        {
            let title = match pending.kind {
                MessagePendingKind::Report => t_chat("report_to_moderators"),
                MessagePendingKind::Redact => t_chat("remove_this_message_for_everyone"),
                MessagePendingKind::Kick => format!(
                    "{}: {sender_name}",
                    t_chat("remove_the_person_from_the_room_they_can_come_back")
                ),
                MessagePendingKind::Ban => {
                    format!("{}: {sender_name}", t_chat("ban_the_person_from_this_room"))
                }
            };
            let confirm_btn = match pending.kind {
                MessagePendingKind::Report => t_chat("send_report"),
                MessagePendingKind::Redact => t_chat("remove"),
                MessagePendingKind::Kick => t_chat("kick"),
                MessagePendingKind::Ban => t_chat("ban"),
            };
            body_col = body_col.child(
                div()
                    .mt(px(6.0))
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(ink(CRT_DANGER_BORDER))
                    .bg(ink(CRT_DANGER_BG))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(14.0 * scale))
                            .text_color(ink(CRT_DANGER_TEXT))
                            .child(title),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(4.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(ink_a(0xb4ffcd33))
                            .bg(ink(CRT_FRAME_BG))
                            .text_color(ink(CRT_MINT))
                            .child(self.community.chat.pending_reason.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id(("matrix-confirm-msg-action", m_idx))
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .bg(ink(CRT_RED_LEAVE))
                                    .text_color(ink(0xffffff))
                                    .text_size(px(13.5 * scale))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.confirm_pending_message_action(cx);
                                    }))
                                    .child(confirm_btn),
                            )
                            .child(
                                div()
                                    .id(("matrix-cancel-msg-action", m_idx))
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(ink_a(0xb4ffcd33))
                                    .text_color(ink(CRT_MUTED))
                                    .text_size(px(13.5 * scale))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.community.chat.pending_action = None;
                                        cx.notify();
                                    }))
                                    .child(t_chat("cancel")),
                            ),
                    ),
            );
        }

        div()
            .id(("matrix-message", m_idx))
            .debug_selector(|| format!("matrix-message-{}", msg.id))
            .px(px(8.0))
            .py(px(if grouped { 1.0 } else { 6.0 }))
            .rounded(px(6.0))
            .border_1()
            .border_color(if is_mention {
                ink_a(0xd6e56280)
            } else {
                rgba(0x00000000)
            })
            .bg(if is_mention {
                ink_a(0xd6e56214)
            } else {
                rgba(0x00000000)
            })
            .hover(|h| h.bg(ink_a(0xb4ffcd0a)))
            .flex()
            .items_start()
            .gap(px(10.0))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener({
                    let msg = msg.clone();
                    move |s, e: &MouseDownEvent, _, cx| {
                        s.community.chat.message_menu = Some(MessageMenuState {
                            message: msg.clone(),
                            anchor: MenuAnchor {
                                x: f32::from(e.position.x),
                                y: f32::from(e.position.y),
                            },
                        });
                        cx.stop_propagation();
                        cx.notify();
                    }
                }),
            )
            .child(if grouped {
                div().w(px(34.)).flex_shrink_0().into_any_element()
            } else {
                avatar_tile(avatar, &sender_name, 34.0, 6.0, color, color, 14.0 * scale)
                    .into_any_element()
            })
            .child(body_col)
            .into_any_element()
    }

    pub(super) fn push_message_menu_popover(
        &mut self,
        cx: &mut Context<Self>,
        layers: &mut Vec<AnyElement>,
    ) {
        let Some(mmenu) = self.community.chat.message_menu.clone() else {
            return;
        };
        let scale = self.preferences.scale * letters();
        let t_chat = |k| self.matrix_text("ui-matrix-chat-panel", k);
        let me = self.community.session.user_id.as_deref().unwrap_or("");
        let own = mmenu.message.sender == me;
        let editable = own && matches!(mmenu.message.msgtype.as_str(), "m.text" | "m.emote");
        let room_info = self
            .community
            .channels
            .rooms
            .get(&self.community.channels.selected_room)
            .map(|r| &r.info);
        let can_redact = own || room_info.is_some_and(|r| r.can_redact);
        let can_kick = !own && room_info.is_some_and(|r| r.can_kick);
        let can_ban = !own && room_info.is_some_and(|r| r.can_ban);

        let m_edit = mmenu.message.clone();
        let m_rep = mmenu.message.clone();
        let m_red = mmenu.message.clone();
        let m_kick = mmenu.message.clone();
        let m_ban = mmenu.message.clone();
        let sender_prof = mmenu.message.sender.clone();
        let sender_block = mmenu.message.sender.clone();

        let row = |id: &'static str, danger: bool, label: String| {
            div()
                .id(id)
                .cursor_pointer()
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(4.0))
                .hover(|h| h.bg(ink_a(0xb4ffcd18)))
                .text_size(px(15.5 * scale))
                .text_color(if danger {
                    ink(CRT_DANGER_TEXT)
                } else {
                    ink(CRT_MINT)
                })
                .child(label)
        };

        let popover =
            div()
                .id("matrix-msg-menu-popover")
                .occlude()
                .w(px(190.0))
                .p(px(6.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(ink(CRT_STATUS_BORDER))
                .bg(ink(CRT_STATUS_BG))
                .shadow_lg()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    row("mmm-profile", false, t_chat("profile")).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.community.chat.message_menu = None;
                            s.community.session.user_menu = Some(UserMenuState {
                                user_id: sender_prof.clone(),
                                profile_only: true,
                                picture_enlarged: false,
                                anchor: None,
                            });
                            cx.notify();
                        },
                    )),
                )
                .when_some(mmenu.message.caption().map(str::to_owned), |d, text| {
                    let label = self.i18n.section("social", "copy_text");
                    d.child(row("mmm-copy", false, label).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.community.chat.message_menu = None;
                            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                            cx.notify();
                        },
                    )))
                })
                .when(editable, |d| {
                    d.child(row("mmm-edit", false, t_chat("edit")).on_click(cx.listener(
                        move |s, _, window, cx| {
                            s.community.chat.message_menu = None;
                            s.community.chat.reply_to = None;
                            s.community.chat.editing = Some(m_edit.clone());
                            s.community.chat.composer.update(cx, |i, cx| {
                                i.set_content(m_edit.body.clone(), cx);
                            });
                            s.community.chat.composer.focus_handle(cx).focus(window);
                            cx.notify();
                        },
                    )))
                })
                .when(!own, |d| {
                    d.child(
                        row("mmm-report", false, t_chat("report")).on_click(cx.listener(
                            move |s, _, _, cx| {
                                s.community.chat.message_menu = None;
                                s.community.chat.pending_action = Some(PendingMessageAction {
                                    event_id: m_rep.id.clone(),
                                    sender: m_rep.sender.clone(),
                                    kind: MessagePendingKind::Report,
                                });
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        row("mmm-block", true, t_chat("block")).on_click(cx.listener(
                            move |s, _, _, cx| {
                                s.community.chat.message_menu = None;
                                s.set_matrix_user_blocked(sender_block.clone(), true, cx);
                            },
                        )),
                    )
                })
                .when(can_redact, |d| {
                    d.child(row("mmm-redact", true, t_chat("remove_message")).on_click(
                        cx.listener(move |s, _, _, cx| {
                            s.community.chat.message_menu = None;
                            s.community.chat.pending_action = Some(PendingMessageAction {
                                event_id: m_red.id.clone(),
                                sender: m_red.sender.clone(),
                                kind: MessagePendingKind::Redact,
                            });
                            cx.notify();
                        }),
                    ))
                })
                .when(can_kick, |d| {
                    d.child(row("mmm-kick", true, t_chat("kick")).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.community.chat.message_menu = None;
                            s.community.chat.pending_action = Some(PendingMessageAction {
                                event_id: m_kick.id.clone(),
                                sender: m_kick.sender.clone(),
                                kind: MessagePendingKind::Kick,
                            });
                            cx.notify();
                        },
                    )))
                })
                .when(can_ban, |d| {
                    d.child(row("mmm-ban", true, t_chat("ban")).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.community.chat.message_menu = None;
                            s.community.chat.pending_action = Some(PendingMessageAction {
                                event_id: m_ban.id.clone(),
                                sender: m_ban.sender.clone(),
                                kind: MessagePendingKind::Ban,
                            });
                            cx.notify();
                        },
                    )))
                });

        layers.push(
            div()
                .id("matrix-msg-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.community.chat.message_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    deferred(
                        anchored()
                            .position(point(px(mmenu.anchor.x), px(mmenu.anchor.y)))
                            .anchor(Corner::TopRight)
                            .snap_to_window_with_margin(px(8.0))
                            .child(popover),
                    )
                    .with_priority(10),
                )
                .into_any_element(),
        );
    }
}
