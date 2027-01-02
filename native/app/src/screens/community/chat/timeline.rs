//! Chat message timeline: E2EE notice, pagination trigger, message list, and bottom scroll.
//! Only the messages in sight are drawn.
use super::super::channels::CommunityRoom;
use super::super::crt::*;
use super::state::message_mentions_me;
use crate::{
    screens::{community::gallery::Post, social::Look},
    state::Shell,
    widgets::scrollbar::{ScrollbarState, drags_thumb, vertical_scrollbar},
};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::{ChatMessage, PREMIUM_ROOM};
use std::rc::Rc;

/// How far out of sight the height of the lines is already known.
const OVERDRAW: Pixels = px(400.);
const PADDING: Pixels = px(14.);
const GAP: Pixels = px(10.);

fn groupable(previous: &ChatMessage, next: &ChatMessage) -> bool {
    previous.sender == next.sender
        && previous.msgtype == next.msgtype
        && next.msgtype == "m.text"
        && next.reply_to.is_none()
        && next.ts >= previous.ts
        && next.ts.saturating_sub(previous.ts) <= 5 * 60 * 1000
}

#[derive(Clone, Debug, PartialEq)]
enum Line {
    /// The button that brings what was said before.
    Older,
    /// By its identifier, and where it is in the room.
    Message(String, usize),
}

impl Line {
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Message(id, _), Self::Message(other, _)) => id == other,
            _ => self == other,
        }
    }
}

/// What the list of the conversation has, and where it is.
pub struct Timeline {
    room: String,
    lines: Rc<[Line]>,
    scroll: ScrollbarState,
}

impl Timeline {
    pub(super) fn new() -> Self {
        Self {
            room: String::new(),
            lines: Rc::new([]),
            // The bar needs to know how high everything is.
            scroll: ScrollbarState::for_list(
                ListState::new(0, ListAlignment::Top, OVERDRAW).measure_all(),
            ),
        }
    }

    fn list(&self) -> &ListState {
        self.scroll.list().expect("the conversation is a list")
    }

    /// Changes only the lines that are not the ones of before, for the others to stay in place.
    fn show(&mut self, room: &str, lines: Vec<Line>) {
        if self.room != room {
            self.room = room.to_owned();
            self.list().reset(lines.len());
        } else {
            let alike = |pairs: &mut dyn Iterator<Item = (&Line, &Line)>| {
                pairs.take_while(|(old, new)| old.is(new)).count()
            };
            let (old, new) = (self.lines.len(), lines.len());
            let start = alike(&mut self.lines.iter().zip(&lines));
            let end = alike(&mut self.lines.iter().rev().zip(lines.iter().rev()));
            let end = end.min(old.min(new) - start);
            if start + end < old.max(new) {
                self.list().splice(start..old - end, new - end - start);
            }
        }
        self.lines = lines.into();
    }

    /// The mouse takes the bar at `from` and lets it go `distance` from there.
    #[cfg(test)]
    pub(super) fn drag(&mut self, from: f32, distance: f32) {
        self.scroll.start_thumb_drag(from);
        self.scroll.drag_to(from + distance);
        self.scroll.end_thumb_drag();
    }

    fn to_the_end(&self) {
        self.list().scroll_to(ListOffset { item_ix: self.lines.len(), offset_in_item: px(0.) });
    }
}

impl Shell {
    pub(super) fn matrix_chat_timeline(
        &mut self,
        joined: bool,
        encrypted: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale * letters();
        let t_chat = |k| self.matrix_text("ui-matrix-chat-panel", k);
        let timeline = div()
            .id("matrix-terminal-messages")
            .debug_selector(|| "matrix-terminal-messages".into())
            .flex_1()
            .min_h_0();
        if encrypted {
            let note = div()
                .p(px(14.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(ink_a(0xd6e56244))
                .bg(ink_a(0xd6e56212))
                .text_size(px(15.0 * scale))
                .text_color(ink(CRT_YELLOW))
                .child(t_chat("this_room_uses_encryption_open_element_to_chat_securely"));
            return timeline.p(PADDING).child(note).into_any_element();
        }
        let lines = self.timeline_lines();
        if lines.is_empty() {
            let empty_msg = if !self.community.session.ready {
                t_chat("connecting")
            } else if joined {
                t_chat("no_messages_yet_say_hi")
            } else {
                t_chat("join_the_room_to_see_the_messages")
            };
            let note = div()
                .py(px(28.0))
                .text_center()
                .text_size(px(15.0 * scale))
                .text_color(ink(CRT_SUBTLE))
                .child(empty_msg);
            return timeline.p(PADDING).child(note).into_any_element();
        }

        let state = &mut self.community.chat;
        state.timeline.show(&self.community.channels.selected_room, lines);
        if std::mem::take(&mut state.scroll_to_bottom) {
            state.timeline.to_the_end();
        }
        let bar = vertical_scrollbar(
            "matrix-messages-scrollbar",
            &state.timeline.scroll,
            3.,
            |s: &mut Self, hover, _| s.community.chat.timeline.scroll.hover = hover,
            |s, y, _| s.community.chat.timeline.scroll.start_thumb_drag(y),
            self.preferences.reduce_motion,
            cx,
        );
        let list = list(
            self.community.chat.timeline.list().clone(),
            cx.processor(|shell, index, _, cx| shell.timeline_line(index, cx)),
        );
        drags_thumb(timeline, |s: &mut Self| &mut s.community.chat.timeline.scroll, cx)
            .relative()
            .child(list.size_full())
            .children(bar)
            .into_any_element()
    }

    /// Shows the picture of a message of the open room over the conversation.
    pub(super) fn view_matrix_picture(
        &mut self,
        message: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let messages = self.timeline_room().map(|room| room.messages.as_slice());
        let sent = messages.unwrap_or_default().iter().find(|sent| sent.id == message);
        // The full screen mode does not have where it is shown.
        if let Some(sent) = sent.filter(|_| !self.visiting(cx)).map(Post::of) {
            self.social.update(cx, |social, cx| social.view_sent(sent, window, cx));
        }
    }

    /// The picture that was opened from the conversation, over it.
    pub(super) fn matrix_open_picture(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let messages = &self.timeline_room()?.messages;
        let look = Look::over_chat(self.preferences.scale, cx);
        self.social.update(cx, |social, cx| social.picture_in_chat(self, messages, look, cx))
    }

    fn timeline_room(&self) -> Option<&CommunityRoom> {
        self.community.channels.rooms.get(&self.community.channels.selected_room)
    }

    /// The messages of the room, without the ones of who is ignored.
    fn timeline_lines(&self) -> Vec<Line> {
        let Some(room) = self.timeline_room() else { return vec![] };
        let ignored = &self.community.session.ignored;
        let messages = room.messages.iter().enumerate();
        let mut lines: Vec<_> = messages
            .filter(|(_, message)| !ignored.contains(&message.sender))
            .map(|(place, message)| Line::Message(message.id.clone(), place))
            .collect();
        if room.prev_batch.is_some() && !lines.is_empty() {
            lines.insert(0, Line::Older);
        }
        lines
    }

    fn timeline_line(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let lines = self.community.chat.timeline.lines.clone();
        let content = match &lines[index] {
            Line::Older => self.older_messages_button(cx),
            Line::Message(_, place) => {
                let before = index.checked_sub(1).map(|index| &lines[index]);
                let before = before.and_then(|line| match line {
                    Line::Message(_, place) => Some(*place),
                    Line::Older => None,
                });
                self.timeline_message(*place, before, cx)
            }
        };
        let last = index + 1 == lines.len();
        div()
            .w_full()
            .flex()
            .flex_col()
            .px(PADDING)
            .pt(if index == 0 { PADDING } else { px(0.) })
            .pb(if last { PADDING } else { GAP })
            .child(content)
            .into_any_element()
    }

    /// The message at `place` in the room. `before` is the one drawn over it.
    fn timeline_message(
        &self,
        place: usize,
        before: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let messages = self.timeline_room().map(|room| room.messages.as_slice());
        let Some(messages) = messages.filter(|messages| place < messages.len()) else {
            return div().into_any_element();
        };
        let message = &messages[place];
        let session = &self.community.session;
        let me = session.user_id.as_deref().unwrap_or_default();
        let my_display = session.names.get(me).map(String::as_str);
        let is_mention = !me.is_empty() && message_mentions_me(&message.body, me, my_display);
        let premium = self.community.channels.rooms.get(PREMIUM_ROOM);
        let is_supporter = premium.is_some_and(|room| room.members.contains(&message.sender))
            || (message.sender == me && self.discord_entitled());
        let replied = message.reply_to.as_ref().and_then(|id| {
            let ignored = &session.ignored;
            messages.iter().find(|found| found.id == *id && !ignored.contains(&found.sender))
        });
        let grouped =
            before.and_then(|place| messages.get(place)).is_some_and(|b| groupable(b, message));
        self.matrix_chat_message_row(
            place,
            message,
            me,
            replied,
            is_mention,
            is_supporter,
            grouped,
            cx,
        )
    }

    fn older_messages_button(&self, cx: &mut Context<Self>) -> AnyElement {
        let loading_older = self.timeline_room().is_some_and(|room| room.loading_older);
        let label = if loading_older { "loading" } else { "load_older_messages" };
        let button = div()
            .id("matrix-load-older")
            .debug_selector(|| "matrix-load-older".into())
            .cursor_pointer()
            .px(px(12.0))
            .py(px(4.0))
            .rounded(px(5.0))
            .border_1()
            .border_color(ink_a(0xb4ffcd33))
            .bg(ink_a(0x0d151b99))
            .text_size(px(13.5 * self.preferences.scale * letters()))
            .text_color(ink(CRT_MUTED))
            .hover(|h| h.text_color(ink(CRT_MINT)))
            .when(!loading_older, |d| {
                d.on_click(cx.listener(|s, _, _, cx| {
                    let room = s.community.channels.selected_room.clone();
                    s.load_older_matrix_messages(room, cx);
                }))
            })
            .child(self.matrix_text("ui-matrix-chat-panel", label));
        div().flex().justify_center().child(button).into_any_element()
    }
}

#[cfg(test)]
mod line_tests {
    use super::{Line, Timeline};
    use gpui::{ListOffset, px};

    fn said(ids: &[&str]) -> Vec<Line> {
        ids.iter().enumerate().map(|(place, id)| Line::Message((*id).into(), place)).collect()
    }

    /// The line at the top after going from `before` to `after` with `top` at the top.
    fn top_after(before: Vec<Line>, top: usize, after: Vec<Line>) -> usize {
        let mut timeline = Timeline::new();
        timeline.show("room", before);
        timeline.list().scroll_to(ListOffset { item_ix: top, offset_in_item: px(3.) });
        let count = after.len();
        timeline.show("room", after);
        assert_eq!((timeline.lines.len(), timeline.list().item_count()), (count, count));
        timeline.list().logical_scroll_top().item_ix
    }

    #[test]
    fn what_is_read_stays_in_place_when_other_lines_change() {
        assert_eq!(top_after(said(&["a", "b"]), 1, said(&["a", "b", "c"])), 1);
        assert_eq!(top_after(said(&["a", "b", "c"]), 2, said(&["b", "c"])), 1);
        assert_eq!(top_after(said(&["c", "d"]), 1, said(&["a", "b", "c", "d"])), 3);
        // The last one went away: what is left is at the end.
        assert_eq!(top_after(said(&["a", "b"]), 1, said(&["a"])), 1);
        // With the button at the top, what came is seen from its start.
        let older = |ids| [vec![Line::Older], said(ids)].concat();
        assert_eq!(top_after(older(&["c"]), 0, older(&["a", "b", "c"])), 0);
        assert_eq!(top_after(older(&["c"]), 1, older(&["a", "b", "c"])), 3);
    }

    #[test]
    fn another_room_starts_again() {
        let mut timeline = Timeline::new();
        timeline.show("one", said(&["a", "b", "c"]));
        timeline.to_the_end();
        timeline.show("two", said(&["a", "b"]));
        assert_eq!(timeline.list().item_count(), 2);
        assert_eq!(timeline.list().logical_scroll_top().item_ix, 0);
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
