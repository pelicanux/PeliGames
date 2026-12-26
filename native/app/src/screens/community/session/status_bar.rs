//! 3-column CRT status bar: Own identity & presence | Calculator-LCD member activity | Sync status.
use super::super::call::VoicePhase;
use super::super::crt::*;
use super::super::media::avatar_tile;
use super::state::UserMenuState;
use crate::state::Shell;
use gpui::{prelude::*, *};
use peligames_desktop::{
    connections::Service,
    matrix::{MatrixPresence, PREMIUM_ROOM, chat},
};

impl Shell {
    pub(in crate::screens::community) fn matrix_status_bar(
        &mut self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let t_panel = |k| self.i18n.section("ui-matrix-user-panel", k);
        let t_chat = |k| self.i18n.section("ui-matrix-chat-panel", k);
        let t_act = |k| self.i18n.section("ui-matrix-game-activity", k);

        // Left column: own profile or disconnected indicator
        let left_col = if let Some(me) = self.community.session.user_id.clone() {
            let name = self.community.display_name(&me);
            let avatar = self
                .community
                .media
                .avatars
                .get(&me)
                .and_then(|v| v.clone());
            let connected =
                self.community.session.ready && self.community.session.sync_error.is_none();
            let speaking = self.community.call.voice_phase == VoicePhase::Connected
                && self.community.call.speaking.contains(&me);
            let presence = if connected {
                self.preferences.matrix.presence_for(&me)
            } else {
                MatrixPresence::Offline
            };
            let presence_label = match presence {
                MatrixPresence::Online => "Online".to_string(),
                MatrixPresence::Idle => t_panel("idle"),
                MatrixPresence::Dnd => t_panel("do_not_disturb"),
                MatrixPresence::Offline => t_panel("invisible"),
            };
            let my_game = if self.preferences.connections.matrix_sharing
                && presence != MatrixPresence::Offline
            {
                self.community
                    .session
                    .last_published_game
                    .clone()
                    .or_else(|| {
                        self.community
                            .session
                            .presence_msg
                            .get(&me)
                            .and_then(|m| chat::parse_game_activity_name(m))
                    })
            } else {
                None
            };

            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(4.0))
                .py(px(2.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(if speaking {
                    rgb(CRT_GREEN)
                } else {
                    rgba(0x00000000)
                })
                .child(
                    div()
                        .relative()
                        .child(avatar_tile(
                            avatar,
                            &name,
                            32.0,
                            0.0,
                            if speaking {
                                Hsla::from(rgb(CRT_GREEN))
                            } else {
                                Hsla::from(rgb(CRT_STATUS_BORDER))
                            },
                            Hsla::from(rgb(CRT_MINT)),
                            14.0 * scale,
                        ))
                        .when(connected, |d| {
                            d.child(
                                div()
                                    .absolute()
                                    .bottom(px(-2.0))
                                    .right(px(-2.0))
                                    .size(px(9.0))
                                    .rounded_full()
                                    .border_2()
                                    .border_color(rgb(CRT_STATUS_BG))
                                    .bg(rgb(presence_color(presence))),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(19.0 * scale))
                                .text_color(rgb(CRT_MINT))
                                .truncate()
                                .child(name),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .relative()
                                        .child(
                                            div()
                                                .id("matrix-presence-btn")
                                                .debug_selector(|| "matrix-presence-btn".into())
                                                .cursor_pointer()
                                                .px(px(2.0))
                                                .py(px(1.0))
                                                .rounded(px(2.0))
                                                .flex()
                                                .items_center()
                                                .text_size(px(15.5 * scale))
                                                .text_color(rgb(CRT_MUTED))
                                                .hover(|h| h.text_color(rgb(CRT_MINT)))
                                                .on_click(cx.listener(|s, _, _, cx| {
                                                    s.community.session.presence_menu_open =
                                                        !s.community.session.presence_menu_open;
                                                    cx.notify();
                                                }))
                                                .child(crate::widgets::hint::anchor(
                                                    self.hints.register(
                                                        "matrix-presence-btn".into(),
                                                        String::new(),
                                                    ),
                                                ))
                                                .child(format!("{presence_label} ▾")),
                                        )
                                        .when(self.community.session.presence_menu_open, |d| {
                                            d.child(
                                                div().absolute().top(px(0.0)).left(px(0.0)).child(
                                                    deferred(
                                                        anchored()
                                                            .anchor(Corner::TopLeft)
                                                            .offset(point(px(0.0), px(24.0)))
                                                            .snap_to_window_with_margin(px(8.0))
                                                            .child(self.presence_popover_card(cx)),
                                                    )
                                                    .with_priority(10),
                                                ),
                                            )
                                        }),
                                )
                                .when_some(my_game, |d, g| {
                                    d.child(
                                        div()
                                            .text_size(px(14.0 * scale))
                                            .text_color(rgb(CRT_GREEN))
                                            .truncate()
                                            .child(format!("{} · {g}", t_act("playing"))),
                                    )
                                }),
                        ),
                )
                .into_any_element()
        } else {
            let pending = self.connections.cards[Service::Matrix.index()].pending;
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(div().size(px(8.0)).rounded_full().bg(if pending {
                    rgb(CRT_PRESENCE_IDLE)
                } else {
                    rgb(CRT_RED_LIVE)
                }))
                .child(
                    div()
                        .text_size(px(17.5 * scale))
                        .text_color(rgb(CRT_MUTED))
                        .child(t_chat("disconnected_session")),
                )
                .into_any_element()
        };

        // Center column: Calculator LCD member activity ticker (hidden when empty, matching MatrixGameActivity.tsx)
        let lcd_strip = {
            let me = self.community.session.user_id.as_deref().unwrap_or("");
            let mut last_msg_ts: std::collections::HashMap<String, i64> =
                std::collections::HashMap::new();
            let mut member_ids: Vec<String> = Vec::new();
            if let Some(room) = self
                .community
                .channels
                .current_room()
                .filter(|r| r.info.joined)
            {
                for m in &room.messages {
                    last_msg_ts
                        .entry(m.sender.clone())
                        .and_modify(|ts| *ts = (*ts).max(m.ts))
                        .or_insert(m.ts);
                }
                member_ids.extend(room.members.iter().cloned());
            }
            if !me.is_empty() && !member_ids.iter().any(|u| u == me) {
                member_ids.push(me.to_string());
            }

            let mut active_members: Vec<(String, String, i64, MatrixPresence, Option<String>)> =
                Vec::new();
            for uid in member_ids {
                if self.community.session.ignored.contains(&uid) {
                    continue;
                }
                let p = self
                    .community
                    .session
                    .presence
                    .get(&uid)
                    .copied()
                    .unwrap_or(MatrixPresence::Offline);
                let game = self
                    .community
                    .session
                    .presence_msg
                    .get(&uid)
                    .and_then(|m| chat::parse_game_activity_name(m));
                let ts = last_msg_ts.get(&uid).copied().unwrap_or(0);
                active_members.push((uid.clone(), self.community.display_name(&uid), ts, p, game));
            }
            active_members.sort_by(|a, b| {
                b.2.cmp(&a.2)
                    .then_with(|| b.4.is_some().cmp(&a.4.is_some()))
                    .then_with(|| {
                        (b.3 != MatrixPresence::Offline).cmp(&(a.3 != MatrixPresence::Offline))
                    })
                    .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
            });

            if active_members.is_empty() {
                div()
                    .id("matrix-lcd-strip")
                    .debug_selector(|| "matrix-lcd-strip".into())
                    .flex_grow()
                    .flex_1()
                    .h(px(64.0))
                    .into_any_element()
            } else {
                let premium_members = &self
                    .community
                    .channels
                    .rooms
                    .get(PREMIUM_ROOM)
                    .map(|r| &r.members);
                let my_entitled = self.discord_entitled();
                let mut list = div()
                    .id("matrix-lcd-strip")
                    .debug_selector(|| "matrix-lcd-strip".into())
                    .flex()
                    .items_center()
                    .gap(px(18.0))
                    .overflow_x_scroll()
                    .track_scroll(&self.community.session.lcd_scroll);

                for (idx, (uid, name, _, _pres, game)) in active_members.into_iter().enumerate() {
                    let is_supporter = (uid == me && my_entitled)
                        || premium_members.is_some_and(|m| m.contains(&uid));
                    let avatar = self
                        .community
                        .media
                        .avatars
                        .get(&uid)
                        .and_then(|v| v.clone());
                    let uid_click = uid.clone();
                    list = list.child(
                        div()
                            .id(("matrix-lcd-item", idx))
                            .cursor_pointer()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .px(px(6.0))
                            .py(px(3.0))
                            .hover(|h| h.bg(rgba(0x17271a1a)))
                            .on_click(cx.listener(move |s, ev: &ClickEvent, _, cx| {
                                let pos = ev.position();
                                s.community.session.user_menu = Some(UserMenuState {
                                    user_id: uid_click.clone(),
                                    profile_only: true,
                                    picture_enlarged: false,
                                    anchor: Some(MenuAnchor {
                                        x: f32::from(pos.x),
                                        y: f32::from(pos.y),
                                    }),
                                });
                                cx.notify();
                            }))
                            .child(
                                avatar_tile(
                                    avatar,
                                    &name,
                                    42.0,
                                    0.0,
                                    Hsla::from(rgb(LCD_BORDER)),
                                    Hsla::from(rgb(LCD_TEXT)),
                                    15.0 * scale,
                                )
                                .bg(rgba(0x364c271f)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(
                                                div()
                                                    .text_size(px(19.0 * scale))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(rgb(LCD_TEXT))
                                                    .child(name),
                                            )
                                            .when(is_supporter, |d| {
                                                d.child(
                                                    crate::widgets::supporter_badge::supporter_icon(
                                                        0x1b3821,
                                                        scale * 1.1,
                                                    ),
                                                )
                                            }),
                                    )
                                    .when_some(game, |d, g| {
                                        d.child(
                                            div()
                                                .text_size(px(15.0 * scale))
                                                .text_color(rgb(LCD_SUBTEXT))
                                                .child(format!("{} · {g}", t_act("playing"))),
                                        )
                                    }),
                            ),
                    );
                }

                div()
                    .flex_grow()
                    .flex_1()
                    .min_w(px(260.0))
                    .max_w(px(820.0))
                    .h(px(64.0))
                    .relative()
                    .px(px(12.0))
                    .rounded(px(4.0))
                    .border_2()
                    .border_color(rgb(0x283623))
                    .bg(lcd_strip_bg())
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .child(list)
                    .child(div().absolute().inset_0().child(lcd_recess_overlay()))
                    .into_any_element()
            }
        };

        // Right column: Community chat header tag matching `.matrix-terminal-status`
        let right_col = div()
            .flex_shrink_0()
            .pb(px(16.0))
            .flex()
            .items_center()
            .justify_end()
            .child(
                div()
                    .font_family(MONO_FONT)
                    .text_size(px(14.5 * scale))
                    .text_color(rgb(CRT_DIM))
                    .child(t_chat("community_chat")),
            );

        div()
            .min_h(px(72.0))
            .px(px(14.0))
            .pt(px(4.0))
            .pb(px(2.0))
            .bg(rgb(CRT_STATUS_BG))
            .border_b_1()
            .border_color(rgb(CRT_STATUS_BORDER))
            .flex()
            .items_end()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex_shrink_0()
                    .min_w(px(160.0))
                    .pb(px(6.0))
                    .child(left_col),
            )
            .child(lcd_strip)
            .child(right_col)
            .into_any_element()
    }
}
