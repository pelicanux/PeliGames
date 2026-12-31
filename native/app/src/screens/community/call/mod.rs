//! Matrix Voice Call domain: state, stage UI, voice dock, noise suppression popover,
//! and persistent titlebar CallIndicator.
pub mod state;
pub use state::*;

use super::crt::*;
use super::media::{avatar_tile, user_of_identity};
use super::session::UserMenuState;
use super::sharing::ScreenSharePhase;
use crate::{
    state::Shell,
    widgets::icons::{icon, icon_colored},
};
use gpui::{prelude::*, *};

impl Shell {
    pub(super) fn matrix_call_stage_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.poll_matrix_stage_frame(window, false);

        let scale = self.preferences.scale;
        let accent = crate::widgets::palette(cx).accent;
        let t_stage = |k| self.i18n.section("ui-matrix-call-stage", k);
        let t_share = |k| self.i18n.section("ui-matrix-share-button", k);

        let room_id = self.community.channels.selected_room.clone();
        let current = self.community.channels.rooms.get(&room_id).cloned();
        let room_name = current
            .as_ref()
            .map(|r| r.info.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| "Voz".into());
        let me = self.community.session.user_id.clone().unwrap_or_default();
        let connected = self.community.call.voice_phase == VoicePhase::Connected;
        let busy_voice = matches!(
            self.community.call.voice_phase,
            VoicePhase::Joining | VoicePhase::Leaving
        );
        let focused = self.community.sharing.watching.clone();
        let members_hidden = self.preferences.matrix.call_members_hidden;

        // Deduplicated participants in call (from MatrixRTC call_members)
        #[derive(Clone)]
        struct Tile {
            identity: String,
            user_id: String,
            name: String,
            own: bool,
            share: Option<String>,
        }
        let mut tiles: Vec<Tile> = Vec::new();
        let mut seen_own = false;
        if let Some(r) = &current {
            for cm in &r.call_members {
                let id = format!("{}:{}", cm.user_id, cm.device_id);
                let own = cm.user_id == me && !seen_own && {
                    seen_own = true;
                    true
                };
                let share = if own {
                    (self.community.sharing.screen_share == ScreenSharePhase::Live)
                        .then(|| "local".to_string())
                } else {
                    self.community
                        .sharing
                        .shares
                        .iter()
                        .find(|s| *s == &id || user_of_identity(s) == cm.user_id)
                        .cloned()
                };
                tiles.push(Tile {
                    identity: id,
                    user_id: cm.user_id.clone(),
                    name: self.community.display_name(&cm.user_id),
                    own,
                    share,
                });
            }
        }
        if !seen_own && !me.is_empty() {
            let own_share = (self.community.sharing.screen_share == ScreenSharePhase::Live)
                .then(|| "local".to_string());
            tiles.push(Tile {
                identity: me.clone(),
                user_id: me.clone(),
                name: self.community.display_name(&me),
                own: true,
                share: own_share,
            });
        }
        tiles.sort_by(|a, b| b.own.cmp(&a.own));

        let subtitle = if connected {
            t_stage("in_the_call").replace("{{tiles_length}}", &tiles.len().to_string())
        } else if self.community.call.voice_phase == VoicePhase::Reconnecting {
            t_stage("reconnecting")
        } else {
            t_stage("connecting")
        };

        let is_temporary =
            self.community.channels.current_room().is_some_and(|room| room.temporary);
        let header = div()
            .px(px(14.0))
            .py(px(10.0))
            .border_b_1()
            .border_color(rgb(CRT_STATUS_BORDER))
            .bg(rgb(CRT_STATUS_BG))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(21.0 * scale))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(CRT_MINT))
                            .child(
                                icon_colored("matrix-speaker", rgb(CRT_MINT))
                                    .size(px(19.0 * scale)),
                            )
                            .child(room_name),
                    )
                    .child(
                        div()
                            .text_size(px(15.5 * scale))
                            .text_color(rgb(CRT_SUBTLE))
                            .child(subtitle),
                    ),
            )
            // A temporary room is only for voice.
            .children((!is_temporary).then(|| {
                div()
                    .id("matrix-stage-open-chat")
                    .debug_selector(|| "matrix-stage-open-chat".into())
                    .cursor_pointer()
                    .px(px(12.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(rgba(0xb4ffcd33))
                    .bg(rgb(0x0d151b))
                    .text_size(px(16.0 * scale))
                    .text_color(rgb(CRT_MINT))
                    .hover(|h| h.bg(rgba(0xb4ffcd18)))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.community.call.call_chat = true;
                        cx.notify();
                    }))
                    .child(if focused.is_some() {
                        t_stage("minimize_and_open_chat")
                    } else {
                        t_stage("open_chat")
                    })
            }));

        let focused_name = if focused.as_deref() == Some("local") {
            t_stage("your_screen")
        } else {
            focused
                .as_deref()
                .and_then(|fid| {
                    tiles
                        .iter()
                        .find(|t| t.identity == fid || t.share.as_deref() == Some(fid))
                })
                .map(|t| t.name.clone())
                .unwrap_or_default()
        };

        let mut body = div()
            .flex_1()
            .min_h_0()
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(10.0));

        // Focused screen stream area + member strip toggle
        if let Some(foc) = focused.clone() {
            body = body.child(self.matrix_stage_video_slot(&foc, &focused_name, scale, cx));
            body = body.child(
                div().flex().justify_end().child(
                    div()
                        .id("matrix-stage-toggle-members")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(rgba(0xb4ffcd33))
                        .bg(rgb(CRT_STATUS_BG))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .text_size(px(12.5 * scale))
                        .text_color(rgb(CRT_MUTED))
                        .on_click(cx.listener(|s, _, _, cx| {
                            let mut next = s.preferences.clone();
                            next.matrix.call_members_hidden = !next.matrix.call_members_hidden;
                            let _ = s.services.save_preferences(&next);
                            s.preferences = next;
                            cx.notify();
                        }))
                        .child(if members_hidden { "▴" } else { "▾" })
                        .child(icon_colored("matrix-people", rgb(CRT_MINT)).size(px(14.0))),
                ),
            );
        }

        // Participant Grid (no video focused) or Horizontal Strip (video focused)
        if !(focused.is_some() && members_hidden) {
            let mut list = div()
                .id("matrix-call-tiles")
                .track_scroll(&self.community.call.members_scroll.scroll)
                .flex()
                .items_start()
                .content_start()
                .gap(px(10.0))
                .when(focused.is_none(), |d| {
                    d.flex_wrap().flex_1().min_h_0().overflow_y_scroll()
                })
                .when(focused.is_some(), |d| {
                    d.flex_shrink_0().w_full().overflow_x_scroll()
                });

            for (t_idx, tile) in tiles.iter().enumerate() {
                let speaking = connected && self.community.call.speaking.contains(&tile.user_id);
                let watching = tile.share.is_some() && tile.share == focused;
                let avatar = self
                    .community
                    .media
                    .avatars
                    .get(&tile.user_id)
                    .and_then(|v| v.clone());
                let user_muted_for_me = !tile.own
                    && self
                        .preferences
                        .matrix
                        .user_volumes
                        .get(&tile.user_id)
                        .is_some_and(|p| p.muted);
                let status = if tile.own {
                    if self.preferences.matrix.deafened {
                        Some(t_stage("deafened"))
                    } else if self.preferences.matrix.muted {
                        Some(t_stage("muted"))
                    } else {
                        None
                    }
                } else {
                    let muted = connected && self.community.call.muted.contains(&tile.user_id);
                    muted.then(|| t_stage("muted"))
                };
                let uid_menu = tile.user_id.clone();
                let share_target = tile.share.clone();
                let color = user_color(&tile.user_id);
                let avatar_size = if focused.is_some() { 38.0 } else { 56.0 };

                list = list.child(
                    div()
                        .id(("matrix-call-tile", t_idx))
                        .relative()
                        .when(focused.is_some(), |d| d.flex_shrink_0())
                        .w(px(if focused.is_some() { 190.0 } else { 220.0 }))
                        .min_h(px(if focused.is_some() { 96.0 } else { 132.0 }))
                        .p(px(12.0))
                        .rounded(px(2.0))
                        .border_1()
                        .border_color(if speaking {
                            Hsla::from(rgb(CRT_GREEN))
                        } else if watching {
                            Hsla::from(rgb(CRT_YELLOW))
                        } else if tile.share.is_some() {
                            Hsla::from(rgb(accent)).opacity(0.6)
                        } else {
                            Hsla::from(rgb(0x24473b))
                        })
                        .bg(if speaking {
                            rgba(0x62d6941a)
                        } else {
                            rgb(0x0d1713)
                        })
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .when(speaking, |d| {
                            d.child(
                                div().absolute().top(px(6.0)).left(px(6.0)).child(
                                    icon_colored("matrix-speaker", rgb(CRT_GREEN))
                                        .size(px(16.0 * scale)),
                                ),
                            )
                        })
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |s, ev: &MouseDownEvent, _, cx| {
                                s.community.session.user_menu = Some(UserMenuState {
                                    user_id: uid_menu.clone(),
                                    profile_only: false,
                                    picture_enlarged: false,
                                    anchor: Some(MenuAnchor {
                                        x: f32::from(ev.position.x),
                                        y: f32::from(ev.position.y),
                                    }),
                                });
                                cx.notify();
                            }),
                        )
                        .child(avatar_tile(
                            avatar,
                            &tile.name,
                            avatar_size,
                            avatar_size * 0.5,
                            color,
                            color,
                            18.0 * scale,
                        ))
                        .child(
                            div()
                                .text_center()
                                .text_size(px(18.0 * scale))
                                .text_color(rgb(CRT_MINT))
                                .child(format!(
                                    "{}{}{}",
                                    tile.name,
                                    if tile.own {
                                        t_stage("you")
                                    } else {
                                        String::new()
                                    },
                                    status
                                        .or_else(|| {
                                            user_muted_for_me.then(|| t_stage("muted_for_you"))
                                        })
                                        .unwrap_or_default(),
                                )),
                        )
                        .when_some(share_target, |d, sid| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .px(px(5.0))
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(rgb(CRT_RED_LIVE))
                                            .text_color(rgb(0xffffff))
                                            .text_size(px(13.0 * scale))
                                            .child(t_stage("live")),
                                    )
                                    .when(!watching, |b| {
                                        let is_local = sid == "local";
                                        b.child(
                                            div()
                                                .id(("matrix-tile-watch", t_idx))
                                                .cursor_pointer()
                                                .px(px(7.0))
                                                .py(px(1.0))
                                                .rounded(px(4.0))
                                                .border_1()
                                                .border_color(rgb(accent))
                                                .text_size(px(15.0 * scale))
                                                .text_color(rgb(CRT_MINT))
                                                .on_click(cx.listener(move |s, _, _, cx| {
                                                    s.watch_matrix_screen(Some(sid.clone()), cx);
                                                }))
                                                .child(if is_local {
                                                    t_stage("preview")
                                                } else {
                                                    t_stage("watch")
                                                }),
                                        )
                                    }),
                            )
                        }),
                );
            }
            let scrollbar = crate::widgets::scrollbar::vertical_scrollbar(
                "matrix-call-members-scroll",
                &self.community.call.members_scroll,
                2.,
                |s, hover, _| s.community.call.members_scroll.hover = hover,
                |s, y, _| s.community.call.members_scroll.start_thumb_drag(y),
                self.preferences.reduce_motion,
                cx,
            );
            let horizontal = focused.is_some().then(|| {
                crate::widgets::horizontal_scrollbar::horizontal_scrollbar(
                    "matrix-members-horizontal",
                    &self.community.call.members_scroll.scroll,
                    self.community.call.members_horizontal_drag.clone(),
                    cx,
                )
            });
            body = body.child(
                div()
                    .relative()
                    .min_h_0()
                    .flex()
                    .when(focused.is_none(), |d| d.flex_1())
                    .when(focused.is_some(), |d| d.h(px(150.)).flex_shrink_0())
                    .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                        if s.community.call.members_scroll.is_dragging() {
                            s.community
                                .call
                                .members_scroll
                                .drag_to(f32::from(e.position.y));
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.community.call.members_scroll.end_thumb_drag();
                            cx.notify();
                        }),
                    )
                    .child(list)
                    .children(scrollbar)
                    .children(horizontal),
            );
        }

        // Bottom Call Controls Bar + Share Button Popover
        let mic_off = self.preferences.matrix.muted || self.preferences.matrix.deafened;
        let deafened = self.preferences.matrix.deafened;
        let sharing_live = self.community.sharing.screen_share == ScreenSharePhase::Live;
        let share_choosing = self.community.sharing.screen_share == ScreenSharePhase::Choosing;

        let controls = div()
            .relative()
            .px(px(14.0))
            .py(px(10.0))
            .border_t_1()
            .border_color(rgb(CRT_STATUS_BORDER))
            .bg(rgb(CRT_STATUS_BG))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(12.0))
            .child(
                div()
                    .id("matrix-stage-mic")
                    .w(px(46.0))
                    .h(px(40.0))
                    .rounded(px(20.0))
                    .border_1()
                    .border_color(if mic_off {
                        rgb(CRT_DANGER_BORDER)
                    } else {
                        rgba(0xb4ffcd44)
                    })
                    .bg(if mic_off {
                        rgb(CRT_DANGER_BG)
                    } else {
                        rgb(0x0d151b)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!busy_voice, |d| {
                        d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                            s.toggle_matrix_mic(cx);
                        }))
                    })
                    .child(
                        icon_colored(
                            if mic_off {
                                "matrix-mic-off"
                            } else {
                                "matrix-mic"
                            },
                            if mic_off {
                                rgb(CRT_DANGER_TEXT)
                            } else {
                                rgb(CRT_MINT)
                            },
                        )
                        .size(px(20.0)),
                    ),
            )
            .child(
                div()
                    .id("matrix-stage-deafen")
                    .w(px(46.0))
                    .h(px(40.0))
                    .rounded(px(20.0))
                    .border_1()
                    .border_color(if deafened {
                        rgb(CRT_DANGER_BORDER)
                    } else {
                        rgba(0xb4ffcd44)
                    })
                    .bg(if deafened {
                        rgb(CRT_DANGER_BG)
                    } else {
                        rgb(0x0d151b)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!busy_voice, |d| {
                        d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                            s.toggle_matrix_deafen(cx);
                        }))
                    })
                    .child(
                        icon_colored(
                            if deafened {
                                "matrix-headphones-off"
                            } else {
                                "matrix-headphones"
                            },
                            if deafened {
                                rgb(CRT_DANGER_TEXT)
                            } else {
                                rgb(CRT_MINT)
                            },
                        )
                        .size(px(20.0)),
                    ),
            )
            .child(
                div()
                    .relative()
                    .child(
                        div()
                            .id("matrix-stage-share-btn")
                            .px(px(14.0))
                            .h(px(40.0))
                            .rounded(px(20.0))
                            .border_1()
                            .border_color(if sharing_live {
                                rgb(CRT_DANGER_BORDER)
                            } else {
                                rgba(0xb4ffcd44)
                            })
                            .bg(if sharing_live {
                                rgb(CRT_DANGER_BG)
                            } else {
                                rgb(0x0d151b)
                            })
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .when(!share_choosing, |d| {
                                d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                                    if s.community.sharing.screen_share != ScreenSharePhase::Off {
                                        s.start_or_stop_matrix_screen_share(cx);
                                    } else {
                                        s.community.sharing.dock_share_popover_open = false;
                                        s.community.sharing.share_popover_open =
                                            !s.community.sharing.share_popover_open;
                                        if s.community.sharing.share_popover_open {
                                            s.refresh_matrix_audio_apps(cx);
                                        }
                                        cx.notify();
                                    }
                                }))
                            })
                            .child(crate::widgets::hint::anchor(
                                self.hints
                                    .register("matrix-stage-share-btn".into(), String::new()),
                            ))
                            .child(
                                icon_colored(
                                    if sharing_live {
                                        "matrix-screen-off"
                                    } else {
                                        "matrix-screen"
                                    },
                                    if sharing_live {
                                        rgb(CRT_DANGER_TEXT)
                                    } else {
                                        rgb(CRT_MINT)
                                    },
                                )
                                .size(px(20.0)),
                            )
                            .child(
                                div()
                                    .text_size(px(16.5 * scale))
                                    .text_color(if sharing_live {
                                        rgb(CRT_DANGER_TEXT)
                                    } else {
                                        rgb(CRT_MINT)
                                    })
                                    .child(if share_choosing {
                                        t_share("choosing_screen")
                                    } else if sharing_live {
                                        t_share("stop_sharing")
                                    } else {
                                        t_share("share_screen")
                                    }),
                            ),
                    )
                    .when(self.community.sharing.share_popover_open, |d| {
                        d.child(
                            div().absolute().top(px(0.0)).left(px(0.0)).child(
                                deferred(
                                    anchored()
                                        .anchor(Corner::BottomLeft)
                                        .offset(point(px(-90.0), px(-10.0)))
                                        .snap_to_window_with_margin(px(8.0))
                                        .child(
                                            self.matrix_share_popover("matrix-stage-share-btn", cx),
                                        ),
                                )
                                .with_priority(10),
                            ),
                        )
                    }),
            )
            .child(
                div()
                    .id("matrix-stage-leave")
                    .w(px(50.0))
                    .h(px(40.0))
                    .rounded(px(20.0))
                    .bg(rgb(CRT_RED_LEAVE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(
                        self.community.call.voice_phase != VoicePhase::Leaving,
                        |d| {
                            d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                                s.leave_matrix_voice(None, cx);
                            }))
                        },
                    )
                    .child(icon_colored("matrix-leave", rgb(0xffffff)).size(px(20.0))),
            );

        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(rgb(CRT_STAGE_BG))
            .flex()
            .flex_col()
            .child(header)
            .child(body)
            .child(controls)
            .into_any_element()
    }

    pub(super) fn matrix_voice_dock(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let t_panel = |k| self.i18n.section("ui-matrix-user-panel", k);
        let mic_off = self.preferences.matrix.muted || self.preferences.matrix.deafened;
        let deafened = self.preferences.matrix.deafened;
        let in_voice = self.community.call.voice_phase != VoicePhase::Idle;
        let voice_room_id = self.community.call.voice_room.clone().unwrap_or_default();
        let busy_voice = matches!(
            self.community.call.voice_phase,
            VoicePhase::Joining | VoicePhase::Leaving
        );
        let sharing_live = self.community.sharing.screen_share == ScreenSharePhase::Live;
        let share_choosing = self.community.sharing.screen_share == ScreenSharePhase::Choosing;
        let can_share_now =
            self.community.call.voice_phase == VoicePhase::Connected && !share_choosing;
        let noise_label = t_panel("noise");
        let current_noise_label = match self.preferences.matrix.noise_mode.as_str() {
            "off" => t_panel("off"),
            "standard" => t_panel("standard"),
            _ => "RNNoise".to_string(),
        };
        let voice_room_label = self
            .community
            .call
            .voice_room
            .as_ref()
            .and_then(|rid| self.community.channels.rooms.get(rid))
            .map(|r| r.info.name.clone())
            .filter(|n| !n.is_empty());

        let dock_key = |id: &'static str, danger: bool| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex_1()
                .h(px(28.0))
                .rounded(px(2.0))
                .border_1()
                .border_color(if danger {
                    rgba(0xe05d6777)
                } else {
                    rgba(0x24473bff)
                })
                .bg(if danger { rgb(0x221014) } else { rgb(0x0c1713) })
                .hover(move |h| {
                    if danger {
                        h.bg(rgb(0x2e151a)).border_color(rgb(CRT_DANGER_TEXT))
                    } else {
                        h.bg(rgb(0x13241d)).border_color(rgb(CRT_MINT))
                    }
                })
                .flex()
                .items_center()
                .justify_center()
        };

        let dock_share_anchor = self
            .hints
            .register("matrix-dock-share".into(), String::new());
        let noise_anchor = self
            .hints
            .register("matrix-noise-select".into(), String::new());

        let mut root = div()
            .flex_shrink_0()
            .px(px(8.0))
            .py(px(6.0))
            .border_t_1()
            .border_color(rgb(CRT_STATUS_BORDER))
            .bg(rgb(0x07100c))
            .flex()
            .flex_col()
            .gap(px(5.0));

        if in_voice {
            let status_dot = match self.community.call.voice_phase {
                VoicePhase::Connected => CRT_GREEN,
                VoicePhase::Reconnecting | VoicePhase::Joining => CRT_YELLOW,
                _ => CRT_MUTED,
            };
            let room_jump_id = voice_room_id.clone();
            let mut banner = div()
                .px(px(6.0))
                .py(px(4.0))
                .rounded(px(2.0))
                .border_1()
                .border_color(rgba(0x62d69466))
                .bg(rgb(0x0a1c14))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .id("matrix-dock-open-call")
                        .cursor_pointer()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !room_jump_id.is_empty() {
                                s.select_matrix_room(room_jump_id.clone(), cx);
                            }
                            s.community.call.call_chat = false;
                            cx.notify();
                        }))
                        .child(
                            div()
                                .size(px(6.0))
                                .rounded_full()
                                .bg(rgb(status_dot))
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .text_size(px(14.5 * scale))
                                .text_color(rgb(CRT_GREEN))
                                .truncate()
                                .child(voice_room_label.clone().unwrap_or_else(|| "Voice".into())),
                        ),
                );

            let mut share_anchor_wrap = div().relative().child(
                div()
                    .id("matrix-dock-share")
                    .debug_selector(|| "matrix-dock-share".into())
                    .w(px(32.0))
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(2.0))
                    .border_1()
                    .border_color(if sharing_live {
                        rgba(0xe05d6777)
                    } else {
                        rgba(0x38644fcc)
                    })
                    .bg(if sharing_live {
                        rgb(0x1e0e11)
                    } else {
                        rgb(0x0d1b15)
                    })
                    .when(can_share_now || sharing_live, |b| {
                        b.cursor_pointer()
                            .hover(move |h| {
                                if sharing_live {
                                    h.bg(rgb(0x2f1519)).border_color(rgb(CRT_DANGER_TEXT))
                                } else {
                                    h.bg(rgb(0x13241d)).border_color(rgb(CRT_MINT))
                                }
                            })
                            .on_click(cx.listener(|s, _, _, cx| {
                                if s.community.sharing.screen_share != ScreenSharePhase::Off {
                                    s.start_or_stop_matrix_screen_share(cx);
                                } else {
                                    s.community.sharing.share_popover_open = false;
                                    s.community.sharing.dock_share_popover_open =
                                        !s.community.sharing.dock_share_popover_open;
                                    if s.community.sharing.dock_share_popover_open {
                                        s.refresh_matrix_audio_apps(cx);
                                    }
                                    cx.notify();
                                }
                            }))
                    })
                    .when(!can_share_now && !sharing_live, |b| b.opacity(0.45))
                    .child(crate::widgets::hint::anchor(dock_share_anchor))
                    .child(
                        icon_colored(
                            if sharing_live {
                                "matrix-screen-off"
                            } else {
                                "matrix-screen"
                            },
                            if sharing_live {
                                rgb(CRT_DANGER_TEXT)
                            } else {
                                rgb(CRT_MINT)
                            },
                        )
                        .size(px(17.0)),
                    ),
            );
            if self.community.sharing.dock_share_popover_open {
                let share_popover = self.matrix_share_popover("matrix-dock-share", cx);
                share_anchor_wrap = share_anchor_wrap.child(
                    div().absolute().top(px(0.0)).left(px(0.0)).child(
                        deferred(
                            anchored()
                                .anchor(Corner::BottomLeft)
                                .offset(point(px(0.0), px(-6.0)))
                                .snap_to_window_with_margin(px(8.0))
                                .child(share_popover),
                        )
                        .with_priority(10),
                    ),
                );
            }

            banner = banner.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .flex_shrink_0()
                    .child(share_anchor_wrap)
                    .child(
                        div()
                            .id("matrix-dock-leave")
                            .cursor_pointer()
                            .w(px(32.0))
                            .h(px(28.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(2.0))
                            .border_1()
                            .border_color(rgba(0xe05d6755))
                            .bg(rgb(0x1e0e11))
                            .hover(|h| h.bg(rgb(0x2f1519)).border_color(rgb(CRT_DANGER_TEXT)))
                            .when(!busy_voice, |b| {
                                b.on_click(cx.listener(|s, _, _, cx| {
                                    s.leave_matrix_voice(None, cx);
                                }))
                            })
                            .child(
                                icon_colored("matrix-leave", rgb(CRT_DANGER_TEXT)).size(px(17.0)),
                            ),
                    ),
            );
            root = root.child(banner);
        }

        root.child(
            div()
                .px(px(6.0))
                .py(px(3.0))
                .rounded(px(2.0))
                .border_1()
                .border_color(rgb(0x1b372c))
                .bg(rgb(0x09130f))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(14.5 * scale))
                        .text_color(rgb(CRT_SUBTLE))
                        .child(noise_label),
                )
                .child(
                    div()
                        .relative()
                        .child(
                            div()
                                .id("matrix-noise-select")
                                .debug_selector(|| "matrix-noise-select".into())
                                .cursor_pointer()
                                .px(px(6.0))
                                .py(px(1.5))
                                .rounded(px(2.0))
                                .border_1()
                                .border_color(rgb(0x285440))
                                .bg(rgb(0x0d1b15))
                                .hover(|h| h.border_color(rgb(CRT_MINT)).bg(rgb(0x13241d)))
                                .text_size(px(14.5 * scale))
                                .text_color(rgb(CRT_MINT))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.community.call.noise_menu_open =
                                        !s.community.call.noise_menu_open;
                                    cx.notify();
                                }))
                                .child(crate::widgets::hint::anchor(noise_anchor))
                                .child(format!("{current_noise_label} ▾")),
                        )
                        .when(self.community.call.noise_menu_open, |d| {
                            d.child(
                                div().absolute().top(px(0.0)).left(px(0.0)).child(
                                    deferred(
                                        anchored()
                                            .anchor(Corner::BottomLeft)
                                            .offset(point(px(0.0), px(-6.0)))
                                            .snap_to_window_with_margin(px(8.0))
                                            .child(self.noise_popover_card(cx)),
                                    )
                                    .with_priority(10),
                                ),
                            )
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(5.0))
                .child(
                    dock_key("matrix-panel-mic", mic_off)
                        .when(!busy_voice, |d| {
                            d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                                s.toggle_matrix_mic(cx);
                            }))
                        })
                        .child(
                            icon_colored(
                                if mic_off {
                                    "matrix-mic-off"
                                } else {
                                    "matrix-mic"
                                },
                                if mic_off {
                                    rgb(CRT_DANGER_TEXT)
                                } else {
                                    rgb(CRT_MINT)
                                },
                            )
                            .size(px(17.0)),
                        ),
                )
                .child(
                    dock_key("matrix-panel-deafen", deafened)
                        .when(!busy_voice, |d| {
                            d.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                                s.toggle_matrix_deafen(cx);
                            }))
                        })
                        .child(
                            icon_colored(
                                if deafened {
                                    "matrix-headphones-off"
                                } else {
                                    "matrix-headphones"
                                },
                                if deafened {
                                    rgb(CRT_DANGER_TEXT)
                                } else {
                                    rgb(CRT_MINT)
                                },
                            )
                            .size(px(17.0)),
                        ),
                )
                .child(
                    dock_key("matrix-panel-settings", false)
                        .cursor_pointer()
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.open_matrix_settings(cx);
                        }))
                        .child(
                            icon(cx, "settings")
                                .size(px(17.0))
                                .text_color(rgb(CRT_MINT)),
                        ),
                ),
        )
        .into_any_element()
    }

    fn noise_popover_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let scale = self.preferences.scale;
        let accent = crate::widgets::palette(cx).accent;
        let t_panel = |k| self.i18n.section("ui-matrix-user-panel", k);
        div()
            .id("matrix-noise-popover")
            .occlude()
            .w(px(200.0))
            .p(px(6.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(rgb(CRT_STATUS_BORDER))
            .bg(rgb(CRT_STATUS_BG))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, _, cx| {
                if !s.anchor_contains("matrix-noise-select", e.position) {
                    s.community.call.noise_menu_open = false;
                    cx.notify();
                }
            }))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(
                [
                    ("off", t_panel("off")),
                    ("standard", t_panel("standard_webrtc")),
                    ("rnnoise", t_panel("rnnoise_recommended")),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (val, label))| {
                    let active = self.preferences.matrix.noise_mode == val;
                    div()
                        .id(("matrix-noise-opt", i))
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(2.0))
                        .bg(if active {
                            Hsla::from(rgb(accent)).opacity(0.2)
                        } else {
                            Hsla::from(rgba(0x00000000))
                        })
                        .hover(|h| h.bg(rgba(0xb4ffcd18)))
                        .text_size(px(13.5 * scale))
                        .text_color(rgb(CRT_MINT))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.community.call.noise_menu_open = false;
                            let m = &s.preferences.matrix;
                            s.apply_voice_prefs(
                                m.muted,
                                m.deafened,
                                m.volume,
                                m.mic_volume,
                                val.to_string(),
                                m.agc,
                                cx,
                            );
                        }))
                        .child(label)
                }),
            )
    }

    pub fn matrix_call_indicator(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.community.call.voice_phase == VoicePhase::Idle {
            return None;
        }
        let scale = self.preferences.scale;
        let compact_scale = scale.min(1.15);
        let light = crate::widgets::palette(cx).light;
        let primary_ink = if light { rgb(0x1f2532) } else { rgb(0xf2f3f8) };
        let muted_ink = if light { rgb(0x526074) } else { rgb(0x9aa1b8) };
        let hover_bg = if light {
            rgba(0x0000000f)
        } else {
            rgba(0xffffff17)
        };
        let t_ind = |k| self.i18n.section("ui-matrix-call-indicator", k);
        let room_id = self.community.call.voice_room.clone().unwrap_or_default();
        let room_name = self
            .community
            .channels
            .rooms
            .get(&room_id)
            .map(|r| r.info.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| t_ind("matrix_call"));
        let status = match self.community.call.voice_phase {
            VoicePhase::Connected => t_ind("connected"),
            VoicePhase::Reconnecting => t_ind("reconnecting"),
            VoicePhase::Leaving => t_ind("leaving"),
            VoicePhase::Joining | VoicePhase::Idle => t_ind("connecting"),
        };
        let dot_color = match self.community.call.voice_phase {
            VoicePhase::Connected => 0x4cda9b,
            _ => 0xefc66c,
        };
        let mic_muted = self.preferences.matrix.muted || self.preferences.matrix.deafened;
        let deafened = self.preferences.matrix.deafened;
        let leaving = self.community.call.voice_phase == VoicePhase::Leaving;

        let pill = div()
            .id("matrix-titlebar-call-indicator")
            .debug_selector(|| "matrix-titlebar-call-indicator".into())
            .flex_shrink_0()
            .h(px(34.0))
            .px(px(4.0))
            .py(px(2.0))
            .rounded(px(11.0))
            .border_1()
            .border_color(rgba(0x34d39947))
            .bg(if light {
                rgba(0x10644a1c)
            } else {
                rgba(0x10644a22)
            })
            .flex()
            .items_center()
            .gap(px(3.0))
            .child(
                div()
                    .id("matrix-indicator-open")
                    .cursor_pointer()
                    .h(px(30.0))
                    .px(px(6.0))
                    .rounded(px(7.0))
                    .hover(move |h| h.bg(hover_bg))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if !room_id.is_empty() {
                            s.community.select_room(&room_id);
                        }
                        s.community.call.call_chat = false;
                        s.open_matrix_chat(cx);
                    }))
                    .child(
                        div()
                            .size(px(6.0))
                            .rounded_full()
                            .bg(rgb(dot_color))
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .min_w_0()
                            .child(
                                div()
                                    .max_w(px(135.0))
                                    .truncate()
                                    .text_size(px(11.5 * compact_scale))
                                    .line_height(px(13.0 * compact_scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(primary_ink)
                                    .child(room_name),
                            )
                            .child(
                                div()
                                    .text_size(px(9.5 * compact_scale))
                                    .line_height(px(10.5 * compact_scale))
                                    .text_color(muted_ink)
                                    .child(status),
                            ),
                    ),
            )
            .child(
                div()
                    .id("matrix-indicator-mic")
                    .debug_selector(|| "matrix-indicator-mic".into())
                    .cursor_pointer()
                    .w(px(28.0))
                    .h(px(30.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_matrix_mic(cx)))
                    .child(
                        icon_colored(
                            if mic_muted {
                                "matrix-mic-off"
                            } else {
                                "matrix-mic"
                            },
                            if mic_muted {
                                rgb(0xefc66c)
                            } else {
                                primary_ink
                            },
                        )
                        .size(px(15.5)),
                    ),
            )
            .child(
                div()
                    .id("matrix-indicator-deafen")
                    .debug_selector(|| "matrix-indicator-deafen".into())
                    .cursor_pointer()
                    .w(px(28.0))
                    .h(px(30.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |s| s.bg(hover_bg))
                    .on_click(cx.listener(|s, _, _, cx| s.toggle_matrix_deafen(cx)))
                    .child(
                        icon_colored(
                            if deafened {
                                "matrix-headphones-off"
                            } else {
                                "matrix-headphones"
                            },
                            if deafened { rgb(0xefc66c) } else { primary_ink },
                        )
                        .size(px(15.5)),
                    ),
            )
            .child(
                div()
                    .id("matrix-indicator-leave")
                    .debug_selector(|| "matrix-indicator-leave".into())
                    .cursor_pointer()
                    .w(px(28.0))
                    .h(px(30.0))
                    .rounded(px(7.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(move |s| s.bg(hover_bg))
                    .when(!leaving, |d| {
                        d.on_click(cx.listener(|s, _, _, cx| s.leave_matrix_voice(None, cx)))
                    })
                    .child(icon_colored("matrix-leave", rgb(0xf28b98)).size(px(15.5))),
            )
            .into_any_element();

        Some(pill)
    }
}
