//! Matrix room chat domain: state, header, premium gate, timeline, messages, and composer.
mod composer;
mod files;
mod message;
pub mod state;
mod timeline;
#[cfg(all(test, feature = "ui-tests", target_os = "linux"))]
mod timeline_tests;
pub(crate) use files::receive_pasted;
pub use state::*;

use super::crt::*;
use crate::{screens::social::Look, state::Shell, widgets::icons::icon};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::{PREMIUM_ROOM, ROOM};

impl Shell {
    pub(super) fn matrix_chat_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale * letters();
        let accent = crate::widgets::palette(cx).accent;
        let t_chat = |k| self.matrix_text("ui-matrix-chat-panel", k);

        let room_id = self.community.channels.selected_room.clone();
        let current = self.community.channels.rooms.get(&room_id);
        let room_name = current
            .map(|r| r.info.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| {
                if room_id == ROOM {
                    "Pelicanux".into()
                } else {
                    t_chat("room")
                }
            });
        let room_topic = current
            .map(|r| r.info.topic.trim().to_string())
            .filter(|s| !s.is_empty());
        let joined = current.is_some_and(|r| r.info.joined);
        let encrypted = current.is_some_and(|r| r.info.encrypted);
        let in_call = self.community.in_selected_call();
        let premium_selected = room_id == PREMIUM_ROOM;
        let premium_ready =
            joined || (self.discord_entitled() && self.community.channels.premium_granted);
        let can_edit_this = self.community.can_edit_channel(&room_id);

        let header = div()
            .px(px(14.0))
            .py(px(10.0))
            .border_b_1()
            .border_color(ink(CRT_STATUS_BORDER))
            .bg(ink(CRT_STATUS_BG))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(10.0))
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .text_size(px(20.0 * scale))
                            .text_color(ink(0x9cb0a5))
                            .truncate()
                            .child(format!("# {room_name}")),
                    )
                    .when_some(room_topic, |d, topic| {
                        d.child(
                            div()
                                .text_size(px(16.0 * scale))
                                .text_color(ink(CRT_DIM))
                                .truncate()
                                .child(topic),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .when(in_call, |d| {
                        d.child(
                            div()
                                .id("matrix-show-call-btn")
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(rgb(accent))
                                .bg(Hsla::from(rgb(accent)).opacity(0.2))
                                .text_size(px(15.5 * scale))
                                .text_color(ink(CRT_MINT))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.community.call.call_chat = false;
                                    cx.notify();
                                }))
                                .child(t_chat("show_call")),
                        )
                    })
                    .when(
                        !premium_selected && self.community.session.ready && !joined,
                        |d| {
                            let rid = room_id.clone();
                            d.child(
                                div()
                                    .id("matrix-join-room-btn")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(4.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .bg(Hsla::from(rgb(accent)).opacity(0.2))
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .when(self.community.channels.busy, |b| b.opacity(0.6))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.join_matrix_room(rid.clone(), cx);
                                    }))
                                    .child(t_chat("join_room")),
                            )
                        },
                    )
                    .when(can_edit_this, |d| {
                        let rid = room_id.clone();
                        d.child(
                            div()
                                .id("matrix-room-edit-btn")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(4.0))
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(ink_a(0xb4ffcd33))
                                .text_size(px(15.0 * scale))
                                .text_color(ink(CRT_MUTED))
                                .hover(|h| h.text_color(ink(CRT_MINT)))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.open_channel_settings(
                                        rid.clone(),
                                        super::channels::ChannelEditTab::Overview,
                                        cx,
                                    );
                                }))
                                .child(icon(cx, "settings").size(px(16.0))),
                        )
                    }),
            );

        if premium_selected && !premium_ready {
            let checking = self.community.channels.premium_checking;
            let entitled = self.discord_entitled();
            let body_text = if checking {
                t_chat("checking_discord_and_granting_matrix_access")
            } else if !entitled {
                t_chat(
                    "for_youtube_members_and_discord_server_boosters_sign_in_with_discord_in_preferences_conn",
                )
            } else {
                self.community
                    .channels
                    .premium_error
                    .clone()
                    .unwrap_or_else(|| t_chat("confirm_your_connection_to_access_this_room"))
            };
            return div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .child(header)
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .p(px(28.0))
                        .gap(px(12.0))
                        .child(
                            div()
                                .text_size(px(24.0 * scale))
                                .text_color(ink(CRT_YELLOW))
                                .child(format!("🔒 {room_name}")),
                        )
                        .child(
                            div()
                                .max_w(px(460.0))
                                .text_center()
                                .text_size(px(15.0 * scale))
                                .text_color(ink(CRT_TEXT))
                                .child(body_text),
                        )
                        .when(!entitled && !checking, |d| {
                            let look = Look::over_chat(scale, cx);
                            d.child(self.member_invitation("matrix-premium", look, cx))
                        })
                        .when(entitled && !checking, |d| {
                            d.child(
                                div()
                                    .id("matrix-premium-retry")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(7.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .bg(Hsla::from(rgb(accent)).opacity(0.2))
                                    .text_size(px(14.5 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.check_matrix_premium_access(cx);
                                    }))
                                    .child(t_chat("try_again")),
                            )
                        }),
                )
                .into_any_element();
        }

        let _ = window;
        let timeline = self.matrix_chat_timeline(joined, encrypted, cx);
        let composer_bar = self.matrix_chat_composer(joined, encrypted, cx);

        div()
            .debug_selector(|| "matrix-chat".into())
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .drag_over::<ExternalPaths>(move |d, _, _, _| {
                d.bg(Hsla::from(rgb(accent)).opacity(0.1))
            })
            .on_drop(cx.listener(move |s, files: &ExternalPaths, window, cx| {
                // What is dropped here is never a game to add.
                cx.stop_propagation();
                if joined && !encrypted {
                    s.add_matrix_files(files.paths().to_vec(), cx);
                    s.community.chat.composer.focus_handle(cx).focus(window);
                }
            }))
            .child(header)
            .child(timeline)
            .child(composer_bar)
            .children(self.matrix_open_picture(cx))
            .into_any_element()
    }

    pub(super) fn chat_popovers(&mut self, cx: &mut Context<Self>, layers: &mut Vec<AnyElement>) {
        self.push_message_menu_popover(cx, layers);
    }
}
