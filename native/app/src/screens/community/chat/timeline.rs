//! Chat message timeline: E2EE notice, pagination trigger, message list, and bottom scroll.
use super::super::channels::CommunityRoom;
use super::super::crt::*;
use super::state::message_mentions_me;
use crate::state::Shell;
use gpui::{prelude::*, *};
use peligames_desktop::matrix::PREMIUM_ROOM;
use std::collections::HashMap;

fn groupable(
    previous: &peligames_desktop::matrix::ChatMessage,
    next: &peligames_desktop::matrix::ChatMessage,
) -> bool {
    previous.sender == next.sender
        && previous.msgtype == next.msgtype
        && next.msgtype == "m.text"
        && next.reply_to.is_none()
        && next.ts >= previous.ts
        && next.ts.saturating_sub(previous.ts) <= 5 * 60 * 1000
}

impl Shell {
    pub(super) fn matrix_chat_timeline(
        &mut self,
        current: Option<&CommunityRoom>,
        joined: bool,
        encrypted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let t_chat = |k| self.i18n.section("ui-matrix-chat-panel", k);
        let me = self.community.session.user_id.clone().unwrap_or_default();
        let my_display = self.community.session.names.get(&me).cloned();
        let ignored = self.community.session.ignored.clone();
        let visible_messages: Vec<_> = current
            .map(|r| {
                r.messages
                    .iter()
                    .filter(|m| !ignored.contains(&m.sender))
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let by_id: HashMap<String, _> = visible_messages
            .iter()
            .map(|m| (m.id.clone(), m.clone()))
            .collect();
        let premium_members = self
            .community
            .channels
            .rooms
            .get(PREMIUM_ROOM)
            .map(|r| r.members.clone())
            .unwrap_or_default();

        let mut timeline = div()
            .id("matrix-terminal-messages")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.community.chat.timeline_scroll)
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(10.0));

        if encrypted {
            timeline = timeline.child(
                div()
                    .p(px(14.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(rgba(0xd6e56244))
                    .bg(rgba(0xd6e56212))
                    .text_size(px(15.0 * scale))
                    .text_color(rgb(CRT_YELLOW))
                    .child(t_chat(
                        "this_room_uses_encryption_open_element_to_chat_securely",
                    )),
            );
        } else {
            let loading_older = current.is_some_and(|r| r.loading_older);
            let has_prev =
                current.is_some_and(|r| r.prev_batch.is_some()) && !visible_messages.is_empty();
            if has_prev {
                timeline = timeline.child(
                    div().flex().justify_center().child(
                        div()
                            .id("matrix-load-older")
                            .cursor_pointer()
                            .px(px(12.0))
                            .py(px(4.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(rgba(0xb4ffcd33))
                            .bg(rgba(0x0d151b99))
                            .text_size(px(13.5 * scale))
                            .text_color(rgb(CRT_MUTED))
                            .hover(|h| h.text_color(rgb(CRT_MINT)))
                            .when(!loading_older, |d| {
                                d.on_click(cx.listener(|s, _, _, cx| {
                                    let room = s.community.channels.selected_room.clone();
                                    s.load_older_matrix_messages(room, cx);
                                }))
                            })
                            .child(if loading_older {
                                t_chat("loading")
                            } else {
                                t_chat("load_older_messages")
                            }),
                    ),
                );
            }

            if visible_messages.is_empty() {
                let empty_msg = if !self.community.session.ready {
                    t_chat("connecting")
                } else if joined {
                    t_chat("no_messages_yet_say_hi")
                } else {
                    t_chat("join_the_room_to_see_the_messages")
                };
                timeline = timeline.child(
                    div()
                        .py(px(28.0))
                        .text_center()
                        .text_size(px(15.0 * scale))
                        .text_color(rgb(CRT_SUBTLE))
                        .child(empty_msg),
                );
            } else {
                for (m_idx, msg) in visible_messages.iter().enumerate() {
                    let is_mention = !me.is_empty()
                        && message_mentions_me(&msg.body, &me, my_display.as_deref());
                    let is_supporter = premium_members.contains(&msg.sender)
                        || (msg.sender == me && self.discord_entitled());
                    let grouped = m_idx
                        .checked_sub(1)
                        .and_then(|idx| visible_messages.get(idx))
                        .is_some_and(|previous| groupable(previous, msg));
                    timeline = timeline.child(self.matrix_chat_message_row(
                        m_idx,
                        msg,
                        &me,
                        &by_id,
                        is_mention,
                        is_supporter,
                        grouped,
                        cx,
                    ));
                }
            }
        }

        if self.community.chat.scroll_to_bottom {
            self.community.chat.scroll_to_bottom = false;
            self.community.chat.timeline_scroll.scroll_to_bottom();
        }

        timeline.into_any_element()
    }
}

#[cfg(test)]
mod polish_tests {
    #[test]
    fn polish_message_groups_respect_author_time_reply_and_type() {
        use peligames_desktop::matrix::ChatMessage;
        let make = |sender: &str, ts: i64, kind: &str| {
            serde_json::from_value::<ChatMessage>(serde_json::json!({"id":"fixture","sender":sender,"ts":ts,"msgtype":kind,"body":"fixture","edited":false,"reply_to":null,"url":null,"thumbnail_url":null,"mimetype":null,"filename":null,"size":null,"reactions":{},"pending":false})).unwrap()
        };
        let first = make("@one:fixture", 1_000_000, "m.text");
        assert!(super::groupable(
            &first,
            &make("@one:fixture", 1_000_001, "m.text")
        ));
        assert!(!super::groupable(
            &first,
            &make("@two:fixture", 1_000_001, "m.text")
        ));
        assert!(!super::groupable(
            &first,
            &make("@one:fixture", 1_300_001, "m.text")
        ));
        assert!(!super::groupable(
            &first,
            &make("@one:fixture", 999_999, "m.text")
        ));
        assert!(!super::groupable(
            &first,
            &make("@one:fixture", 1_000_001, "m.image")
        ));
        let mut reply = make("@one:fixture", 1_000_001, "m.text");
        reply.reply_to = Some("previous".into());
        assert!(!super::groupable(&first, &reply));
    }
}
