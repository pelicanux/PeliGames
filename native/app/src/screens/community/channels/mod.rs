//! Matrix CRT channel domain: state, sidebar (`230px` wide), creation/deletion, settings, and context menu.
mod settings_change;
mod settings_modal;
pub mod state;
pub use state::*;

use super::call::VoicePhase;
use super::crt::*;
use super::sharing::ScreenSharePhase;
use crate::{state::Shell, widgets::icons::icon_colored};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::{ChannelKind, PREMIUM_ROOM, ROOM};

impl Shell {
    pub(super) fn matrix_channels_sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let accent = crate::widgets::palette(cx).accent;
        let t_list = |k| self.i18n.section("ui-matrix-channel-list", k);
        let t_chat = |k| self.i18n.section("ui-matrix-chat-panel", k);

        let community_joined = self
            .community
            .channels
            .rooms
            .get(ROOM)
            .is_some_and(|r| r.info.joined);
        let can_create = self.community.can_create_channels();
        let me = self.community.session.user_id.clone().unwrap_or_default();
        let premium_ok = self
            .community
            .channels
            .rooms
            .get(PREMIUM_ROOM)
            .is_some_and(|r| r.info.joined)
            || (self.discord_entitled() && self.community.channels.premium_granted);

        let mut text_rooms = Vec::new();
        let mut voice_rooms = Vec::new();
        for room in &self.community.channels.room_list {
            if room.is_voice() {
                voice_rooms.push(room.clone());
            } else {
                text_rooms.push(room.clone());
            }
        }

        let mut scroll_content = div().flex().flex_col().gap(px(4.0)).p(px(10.0));

        if self.community.session.ready && !community_joined {
            scroll_content = scroll_content.child(
                div()
                    .id("matrix-join-community-btn")
                    .cursor_pointer()
                    .mb(px(8.0))
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(rgb(accent))
                    .bg(Hsla::from(rgb(accent)).opacity(0.2))
                    .text_color(rgb(CRT_MINT))
                    .text_size(px(14.0 * scale))
                    .text_center()
                    .when(self.community.channels.busy, |d| d.opacity(0.6))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.join_matrix_room(ROOM.into(), cx);
                    }))
                    .child(t_chat("join_the_community")),
            );
        }

        // Delete confirmation box
        if let Some(target_room) = self.community.channels.delete_channel_confirm.clone() {
            let room_label = self
                .community
                .channels
                .rooms
                .get(&target_room)
                .map(|r| r.info.name.clone())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| target_room.clone());
            scroll_content = scroll_content.child(
                div()
                    .mb(px(8.0))
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(rgb(CRT_DANGER_BORDER))
                    .bg(rgb(CRT_DANGER_BG))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(14.0 * scale))
                            .text_color(rgb(CRT_DANGER_TEXT))
                            .child(format!("> {} {room_label}?", t_list("delete_channel"))),
                    )
                    .child(
                        div()
                            .text_size(px(12.0 * scale))
                            .text_color(rgb(CRT_MUTED))
                            .child(t_list("everyone_leaves_the_channel_and_it_disappears_from_the_community_its_history_is_no_longe")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("matrix-confirm-delete-channel")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .bg(rgb(CRT_RED_LEAVE))
                                    .text_color(rgb(0xffffff))
                                    .text_size(px(13.0 * scale))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.delete_matrix_channel(target_room.clone(), cx);
                                    }))
                                    .child(t_list("delete_2")),
                            )
                            .child(
                                div()
                                    .id("matrix-cancel-delete-channel")
                                    .cursor_pointer()
                                    .px(px(8.0))
                                    .py(px(3.0))
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(rgba(0xb4ffcd33))
                                    .text_color(rgb(CRT_MUTED))
                                    .text_size(px(13.0 * scale))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.community.channels.delete_channel_confirm = None;
                                        cx.notify();
                                    }))
                                    .child(t_list("cancel")),
                            ),
                    ),
            );
        }

        // Section header helper
        let section_header = |cx: &mut Context<Self>,
                              title: String,
                              kind: ChannelKind,
                              show_refresh: bool| {
            let plus_id = if kind == ChannelKind::Text {
                "matrix-add-text-channel"
            } else {
                "matrix-add-voice-channel"
            };
            div()
                .mt(px(6.0))
                .mb(px(2.0))
                .px(px(4.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(15.5 * scale))
                        .text_color(rgb(CRT_DIM))
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .when(show_refresh, |d| {
                            d.child(
                                div()
                                    .id("matrix-refresh-rooms")
                                    .cursor_pointer()
                                    .p(px(3.0))
                                    .rounded(px(4.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|h| h.bg(rgba(0xb4ffcd14)))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.refresh_matrix_rooms(cx);
                                    }))
                                    .child(if self.community.channels.refreshing_rooms {
                                        div()
                                            .text_size(px(15.5 * scale))
                                            .text_color(rgb(CRT_MUTED))
                                            .child("…")
                                            .into_any_element()
                                    } else {
                                        icon_colored("repair", rgb(CRT_DIM))
                                            .size(px(16.0 * scale))
                                            .into_any_element()
                                    }),
                            )
                        })
                        .when(can_create, |d| {
                            d.child(
                                div()
                                    .id(plus_id)
                                    .cursor_pointer()
                                    .p(px(3.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .hover(|h| h.bg(rgba(0xb4ffcd14)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if s.community.channels.create_channel_kind == Some(kind) {
                                            s.community.channels.create_channel_kind = None;
                                        } else {
                                            s.community.channels.create_channel_kind = Some(kind);
                                            s.community
                                                .channels
                                                .create_channel_input
                                                .update(cx, |i, cx| i.clear(cx));
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        icon_colored("matrix-plus", rgb(CRT_DIM))
                                            .size(px(21.0 * scale)),
                                    ),
                            )
                        }),
                )
        };

        let inline_create_form = |s: &Self, cx: &mut Context<Self>| {
            div()
                .my(px(4.0))
                .p(px(6.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(rgba(0xb4ffcd44))
                .bg(rgba(0x0d151be6))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(rgba(0xb4ffcd33))
                        .bg(rgb(0x070b0f))
                        .text_color(rgb(CRT_MINT))
                        .child(s.community.channels.create_channel_input.clone()),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("matrix-create-channel-submit")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .bg(Hsla::from(rgb(accent)).opacity(0.25))
                                .border_1()
                                .border_color(rgb(accent))
                                .text_size(px(13.0 * scale))
                                .text_color(rgb(CRT_MINT))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.create_matrix_channel(cx);
                                }))
                                .child(if s.community.channels.busy {
                                    t_list("creating")
                                } else {
                                    t_list("create")
                                }),
                        )
                        .child(
                            div()
                                .id("matrix-create-channel-cancel")
                                .cursor_pointer()
                                .px(px(8.0))
                                .py(px(2.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(rgba(0xb4ffcd33))
                                .text_size(px(13.0 * scale))
                                .text_color(rgb(CRT_MUTED))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.community.channels.create_channel_kind = None;
                                    cx.notify();
                                }))
                                .child(t_list("cancel")),
                        ),
                )
        };

        // TEXT CHANNELS
        scroll_content = scroll_content.child(section_header(
            cx,
            t_list("text_channels"),
            ChannelKind::Text,
            true,
        ));
        if self.community.channels.create_channel_kind == Some(ChannelKind::Text) {
            scroll_content = scroll_content.child(inline_create_form(self, cx));
        }
        for (idx, room) in text_rooms.into_iter().enumerate() {
            let rid = room.room_id.clone();
            let active = self.community.channels.selected_room == rid;
            let room_state = self.community.channels.rooms.get(&rid);
            let unread = room_state.map_or(0, |r| r.unread);
            let locked = rid == PREMIUM_ROOM && !premium_ok;
            let label = if room.name.is_empty() {
                if rid == ROOM {
                    "Pelicanux".to_string()
                } else {
                    rid.clone()
                }
            } else {
                room.name.clone()
            };
            let rid_click = rid.clone();
            let rid_menu = rid.clone();
            scroll_content = scroll_content.child(
                div()
                    .id(("matrix-text-room", idx))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(if active {
                        rgb(0x38644f)
                    } else {
                        rgba(0x00000000)
                    })
                    .bg(if active {
                        rgb(0x14251e)
                    } else {
                        rgba(0x00000000)
                    })
                    .hover(|h| h.bg(rgb(0x14251e)).border_color(rgb(0x38644f)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.select_matrix_room(rid_click.clone(), cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |s, ev: &MouseDownEvent, _, cx| {
                            s.community.channels.channel_menu = Some(ChannelMenuState {
                                room_id: rid_menu.clone(),
                                anchor: MenuAnchor {
                                    x: f32::from(ev.position.x),
                                    y: f32::from(ev.position.y),
                                },
                            });
                            cx.notify();
                        }),
                    )
                    .child(
                        div().flex().items_center().gap(px(5.0)).min_w_0().child(
                            div()
                                .text_size(px(17.5 * scale))
                                .text_color(if active { rgb(CRT_MINT) } else { rgb(0x82978c) })
                                .truncate()
                                .child(format!("# {}{}", label, if locked { " 🔒" } else { "" })),
                        ),
                    )
                    .when(unread > 0, |d| {
                        let unread_text = if unread > 99 {
                            "99+".to_string()
                        } else {
                            unread.to_string()
                        };
                        d.child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(2.0))
                                .bg(rgb(CRT_GREEN))
                                .text_color(rgb(CRT_STATUS_BG))
                                .text_size(px(12.5 * scale))
                                .font_weight(FontWeight::BOLD)
                                .child(unread_text),
                        )
                    }),
            );
        }

        // VOICE CHANNELS
        scroll_content = scroll_content.child(section_header(
            cx,
            t_list("voice_channels"),
            ChannelKind::Voice,
            false,
        ));
        if self.community.channels.create_channel_kind == Some(ChannelKind::Voice) {
            scroll_content = scroll_content.child(inline_create_form(self, cx));
        }
        for (idx, room) in voice_rooms.into_iter().enumerate() {
            let rid = room.room_id.clone();
            let active = self.community.channels.selected_room == rid;
            let in_this_voice = self.community.call.voice_room.as_deref() == Some(rid.as_str())
                && self.community.call.voice_phase != VoicePhase::Idle;
            let label = if room.name.is_empty() {
                rid.clone()
            } else {
                room.name.clone()
            };
            let rid_click = rid.clone();
            let rid_menu = rid.clone();

            let mut vgroup = div().flex().flex_col().gap(px(2.0));
            vgroup = vgroup.child(
                div()
                    .id(("matrix-voice-room", idx))
                    .cursor_pointer()
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(if in_this_voice {
                        rgb(CRT_GREEN)
                    } else if active {
                        rgb(0x38644f)
                    } else {
                        rgba(0x00000000)
                    })
                    .bg(if in_this_voice {
                        rgba(0x62d6941f)
                    } else if active {
                        rgb(0x14251e)
                    } else {
                        rgba(0x00000000)
                    })
                    .hover(|h| h.bg(rgb(0x14251e)).border_color(rgb(0x38644f)))
                    .flex()
                    .items_center()
                    .justify_between()
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if s.community.call.voice_room.as_deref() == Some(rid_click.as_str())
                            && s.community.call.voice_phase != VoicePhase::Idle
                        {
                            s.select_matrix_room(rid_click.clone(), cx);
                        } else {
                            s.join_matrix_voice(rid_click.clone(), cx);
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |s, ev: &MouseDownEvent, _, cx| {
                            s.community.channels.channel_menu = Some(ChannelMenuState {
                                room_id: rid_menu.clone(),
                                anchor: MenuAnchor {
                                    x: f32::from(ev.position.x),
                                    y: f32::from(ev.position.y),
                                },
                            });
                            cx.notify();
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .child(
                                icon_colored(
                                    "matrix-speaker",
                                    if in_this_voice {
                                        rgb(CRT_GREEN)
                                    } else if active {
                                        rgb(CRT_MINT)
                                    } else {
                                        rgb(0x748a7f)
                                    },
                                )
                                .size(px(16.0 * scale))
                                .flex_shrink_0(),
                            )
                            .child(
                                div()
                                    .text_size(px(17.5 * scale))
                                    .text_color(if in_this_voice {
                                        rgb(CRT_GREEN)
                                    } else if active {
                                        rgb(CRT_MINT)
                                    } else {
                                        rgb(0x82978c)
                                    })
                                    .truncate()
                                    .child(label),
                            ),
                    ),
            );

            // Live participants list under voice room (always include local user immediately while connected)
            let mut participant_ids: Vec<String> = Vec::new();
            let mut seen_users = std::collections::HashSet::new();
            if let Some(rstate) = self.community.channels.rooms.get(&rid) {
                for cm in &rstate.call_members {
                    if seen_users.insert(cm.user_id.clone()) {
                        participant_ids.push(cm.user_id.clone());
                    }
                }
            }
            if in_this_voice && !me.is_empty() && seen_users.insert(me.clone()) {
                participant_ids.insert(0, me.clone());
            }
            for (u_idx, user_id) in participant_ids.into_iter().enumerate() {
                let u_name = self.community.display_name(&user_id);
                let speaking = self.community.call.voice_phase == VoicePhase::Connected
                    && self.community.call.speaking.contains(&user_id);
                let is_me = user_id == me;
                // The own microphone answers at once, without the way to the server.
                let muted = if is_me {
                    self.preferences.matrix.muted
                } else {
                    in_this_voice && self.community.call.muted.contains(&user_id)
                };
                let deafened = is_me && self.preferences.matrix.deafened;
                let share_id =
                    if is_me && self.community.sharing.screen_share == ScreenSharePhase::Live {
                        Some("local".to_string())
                    } else {
                        self.community
                            .sharing
                            .shares
                            .iter()
                            .find(|id| id.starts_with(&user_id))
                            .cloned()
                    };
                vgroup = vgroup.child(
                    div()
                        .pl(px(18.0))
                        .pr(px(6.0))
                        .py(px(2.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .size(px(16.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(if speaking {
                                            rgb(CRT_GREEN)
                                        } else {
                                            rgba(0xb4ffcd44)
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(9.0 * scale))
                                        .text_color(rgb(CRT_MINT))
                                        .child(user_initials(&u_name)),
                                )
                                .child(
                                    div()
                                        .text_size(px(15.0 * scale))
                                        .text_color(if speaking {
                                            rgb(CRT_GREEN)
                                        } else {
                                            rgb(CRT_MUTED)
                                        })
                                        .truncate()
                                        .child(u_name),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .when(speaking, |d| {
                                    d.child(
                                        icon_colored("matrix-speaker", rgb(CRT_GREEN))
                                            .size(px(13.0 * scale)),
                                    )
                                })
                                .when(deafened, |d| {
                                    d.child(
                                        icon_colored("matrix-headphones-off", rgb(CRT_DANGER_TEXT))
                                            .size(px(13.5)),
                                    )
                                })
                                .when(!deafened && muted, |d| {
                                    d.child(
                                        div()
                                            .debug_selector(|| format!("matrix-muted-{user_id}"))
                                            .child(
                                                icon_colored(
                                                    "matrix-mic-off",
                                                    rgb(CRT_DANGER_TEXT),
                                                )
                                                .size(px(13.5)),
                                            ),
                                    )
                                })
                                .when_some(share_id, |d, sid| {
                                    d.child(
                                        div()
                                            .id(("matrix-watch-inline", idx * 1024 + u_idx))
                                            .cursor_pointer()
                                            .px(px(4.0))
                                            .rounded(px(3.0))
                                            .bg(rgb(CRT_RED_LIVE))
                                            .text_color(rgb(0xffffff))
                                            .text_size(px(10.0 * scale))
                                            .on_click(cx.listener(move |s, _, _, cx| {
                                                s.watch_matrix_screen(Some(sid.clone()), cx);
                                            }))
                                            .child("LIVE"),
                                    )
                                }),
                        ),
                );
            }
            scroll_content = scroll_content.child(vgroup);
        }

        div()
            .w(px(230.0))
            .flex_shrink_0()
            .h_full()
            .border_r_1()
            .border_color(rgb(CRT_STATUS_BORDER))
            .bg(rgb(CRT_STATUS_BG))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("matrix-rooms-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.community.channels.sidebar_scroll)
                    .child(scroll_content),
            )
            .child(self.matrix_voice_dock(cx))
            .into_any_element()
    }

    pub(super) fn push_channel_menu_popover(
        &mut self,
        cx: &mut Context<Self>,
        layers: &mut Vec<AnyElement>,
    ) {
        let Some(menu) = self.community.channels.channel_menu.clone() else {
            return;
        };
        let scale = self.preferences.scale;
        let t_list = |k| self.i18n.section("ui-matrix-channel-list", k);
        let rid = menu.room_id.clone();
        let room_info = self
            .community
            .channels
            .rooms
            .get(&rid)
            .map(|r| r.info.clone());
        let is_voice = room_info.as_ref().is_some_and(|r| r.is_voice());
        let in_this_voice = self.community.call.voice_room.as_deref() == Some(rid.as_str())
            && self.community.call.voice_phase != VoicePhase::Idle;
        let permanent = rid == ROOM || rid == PREMIUM_ROOM;
        let can_edit = self.community.can_edit_channel(&rid);

        let item_row = |id: &'static str, danger: bool, label: String| {
            div()
                .id(id)
                .cursor_pointer()
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(4.0))
                .hover(|h| h.bg(rgba(0xb4ffcd18)))
                .text_size(px(15.5 * scale))
                .text_color(if danger {
                    rgb(CRT_DANGER_TEXT)
                } else {
                    rgb(CRT_MINT)
                })
                .child(label)
        };

        let rid_v = rid.clone();
        let rid_chat = rid.clone();
        let rid_inv = rid.clone();
        let rid_edit = rid.clone();
        let rid_del = rid.clone();
        let rid_copy = rid.clone();
        let link_copy = format!("https://matrix.to/#/{rid}");

        let popover = div()
            .id("matrix-channel-menu-popover")
            .occlude()
            .w(px(210.0))
            .p(px(6.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(rgb(CRT_STATUS_BORDER))
            .bg(rgb(CRT_STATUS_BG))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(2.0))
            .when(is_voice, |d| {
                d.child(
                    item_row(
                        "mcm-voice",
                        false,
                        if in_this_voice {
                            t_list("leave_voice")
                        } else {
                            t_list("join_voice")
                        },
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.community.channels.channel_menu = None;
                        if in_this_voice {
                            s.leave_matrix_voice(None, cx);
                        } else {
                            s.join_matrix_voice(rid_v.clone(), cx);
                        }
                    })),
                )
            })
            .child(
                item_row("mcm-open-chat", false, t_list("open_chat")).on_click(cx.listener(
                    move |s, _, _, cx| {
                        s.community.channels.channel_menu = None;
                        s.select_matrix_room(rid_chat.clone(), cx);
                        s.community.call.call_chat = true;
                        cx.notify();
                    },
                )),
            )
            .child(
                item_row("mcm-invite", false, t_list("invite_people")).on_click(cx.listener(
                    move |s, _, _, cx| {
                        s.community.channels.channel_menu = None;
                        s.open_channel_settings(rid_inv.clone(), ChannelEditTab::Invite, cx);
                    },
                )),
            )
            .child(
                item_row("mcm-copy-link", false, t_list("copy_link")).on_click(cx.listener(
                    move |s, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(link_copy.clone()));
                        s.community.channels.channel_menu = None;
                        cx.notify();
                    },
                )),
            )
            .child(
                item_row("mcm-copy-id", false, t_list("copy_channel_id")).on_click(cx.listener(
                    move |s, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(rid_copy.clone()));
                        s.community.channels.channel_menu = None;
                        cx.notify();
                    },
                )),
            )
            .when(can_edit, |d| {
                d.child(
                    item_row("mcm-edit", false, t_list("edit_channel")).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.community.channels.channel_menu = None;
                            s.open_channel_settings(rid_edit.clone(), ChannelEditTab::Overview, cx);
                        },
                    )),
                )
            })
            .when(can_edit && !permanent, |d| {
                d.child(
                    item_row("mcm-delete", true, t_list("delete_channel")).on_click(cx.listener(
                        move |s, _, _, cx| {
                            s.community.channels.channel_menu = None;
                            s.community.channels.delete_channel_confirm = Some(rid_del.clone());
                            cx.notify();
                        },
                    )),
                )
            });

        layers.push(
            div()
                .id("matrix-channel-menu-backdrop")
                .absolute()
                .inset_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.community.channels.channel_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    deferred(
                        anchored()
                            .position(point(px(menu.anchor.x), px(menu.anchor.y)))
                            .anchor(Corner::TopLeft)
                            .snap_to_window_with_margin(px(8.0))
                            .child(popover),
                    )
                    .with_priority(10),
                )
                .into_any_element(),
        );
    }
}
