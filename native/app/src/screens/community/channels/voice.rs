//! A voice channel in the sidebar, with who is in the call under it.
use super::*;

pub(super) struct VoiceRow {
    /// Which row of the sidebar it is.
    pub index: usize,
    pub id: String,
    pub label: String,
    /// Who is in it, when it is a temporary room.
    pub temporary: Option<Vec<String>>,
    /// What is at the end of the line.
    pub end: Option<AnyElement>,
}

impl Shell {
    pub(super) fn voice_channel_row(&self, row: VoiceRow, cx: &mut Context<Self>) -> Div {
        let VoiceRow { index: idx, id: rid, label, temporary, end } = row;
        let is_temporary = temporary.is_some();
        let scale = self.preferences.scale;
        let me = self.community.session.user_id.clone().unwrap_or_default();
        let active = self.community.channels.selected_room == rid;
        let in_this_voice = self.in_voice_of(&rid);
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
                    } else if is_temporary {
                        s.enter_temporary_room(rid_click.clone(), cx);
                    } else {
                        s.join_matrix_voice(rid_click.clone(), cx);
                    }
                }))
                // What the menu does is for the channels that stay.
                .when(!is_temporary, |d| {
                    d.on_mouse_down(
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
                })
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
                )
                .children(end),
        );

        // Live participants list under voice room (always include local user immediately while connected)
        let mut participant_ids: Vec<String> = Vec::new();
        let mut seen_users = std::collections::HashSet::new();
        if let Some(people) = temporary {
            seen_users.extend(people.iter().cloned());
            participant_ids = people;
        } else if let Some(rstate) = self.community.channels.rooms.get(&rid) {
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
            let share_id = if is_me && self.community.sharing.screen_share == ScreenSharePhase::Live
            {
                Some("local".to_string())
            } else {
                self.community.sharing.shares.iter().find(|id| id.starts_with(&user_id)).cloned()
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
                                            icon_colored("matrix-mic-off", rgb(CRT_DANGER_TEXT))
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
        vgroup
    }
}
