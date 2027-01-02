//! Session popovers: presence status selector and user profile / per-user volume menu.
use super::super::crt::*;
use super::super::media::avatar_tile;
use crate::state::Shell;
use gpui::{prelude::*, *};
use peligames_desktop::matrix::{MatrixPresence, chat};

impl Shell {
    pub(super) fn presence_popover_card(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let scale = self.preferences.scale * letters();
        let t_panel = |k| self.matrix_text("ui-matrix-user-panel", k);
        div()
            .id("matrix-presence-popover")
            .occlude()
            .w(px(180.0))
            .p(px(6.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(ink(CRT_STATUS_BORDER))
            .bg(ink(CRT_STATUS_BG))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, _, cx| {
                if !s.anchor_contains("matrix-presence-btn", e.position) {
                    s.community.session.presence_menu_open = false;
                    cx.notify();
                }
            }))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(
                [
                    ("online", "Online".to_string(), CRT_PRESENCE_ONLINE),
                    ("unavailable", t_panel("idle"), CRT_PRESENCE_IDLE),
                    ("dnd", t_panel("do_not_disturb"), CRT_PRESENCE_DND),
                    ("offline", t_panel("invisible"), CRT_PRESENCE_OFFLINE),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, (val, label, dot_c))| {
                    div()
                        .id(("matrix-presence-opt", i))
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(2.0))
                        .hover(|h| h.bg(ink_a(0xb4ffcd18)))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.set_matrix_presence(val, cx);
                        }))
                        .child(div().size(px(8.0)).rounded_full().bg(rgb(dot_c)))
                        .child(
                            div()
                                .text_size(px(14.0 * scale))
                                .text_color(ink(CRT_MINT))
                                .child(label),
                        )
                }),
            )
    }

    pub(super) fn push_user_menu_modal(
        &mut self,
        cx: &mut Context<Self>,
        layers: &mut Vec<AnyElement>,
    ) {
        let Some(umenu) = self.community.session.user_menu.clone() else {
            return;
        };
        let scale = self.preferences.scale * letters();
        let t_um = |k| self.matrix_text("ui-matrix-user-menu", k);
        let uid = umenu.user_id.clone();
        let name = self.community.display_name(&uid);
        let me = self.community.session.user_id.as_deref().unwrap_or("");
        let is_me = uid == me;
        let avatar = self
            .community
            .media
            .avatars
            .get(&uid)
            .and_then(|v| v.clone());
        let pres = self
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
        let vol_pref = self
            .preferences
            .matrix
            .user_volumes
            .get(&uid)
            .cloned()
            .unwrap_or_default();
        let pic_sz = if umenu.picture_enlarged { 112.0 } else { 48.0 };

        let uid_vol_dec = uid.clone();
        let uid_vol_inc = uid.clone();
        let uid_mute = uid.clone();
        let uid_copy = uid.clone();
        let uid_block = uid.clone();

        let card = div()
            .id("matrix-user-profile-card")
            .occlude()
            .w(px(320.0))
            .p(px(16.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(ink(CRT_STATUS_BORDER))
            .bg(ink(CRT_STATUS_BG))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                avatar_tile(
                                    avatar,
                                    &name,
                                    pic_sz,
                                    4.0,
                                    user_color(&uid),
                                    Hsla::from(ink(CRT_MINT)),
                                    18.0 * scale,
                                )
                                .id("mum-avatar-zoom")
                                .cursor_pointer()
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        if let Some(m) = &mut s.community.session.user_menu {
                                            m.picture_enlarged = !m.picture_enlarged;
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(17.0 * scale))
                                            .text_color(ink(CRT_MINT))
                                            .child(format!(
                                                "{name}{}",
                                                if is_me { t_um("you") } else { String::new() }
                                            )),
                                    )
                                    .child(
                                        div()
                                            .font_family(code_lettering())
                                            .text_size(px(11.5 * scale))
                                            .text_color(ink(CRT_DIM))
                                            .child(uid.clone()),
                                    )
                                    .child(
                                        div()
                                            .mt(px(2.0))
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(
                                                div()
                                                    .size(px(7.0))
                                                    .rounded_full()
                                                    .bg(rgb(presence_color(pres))),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(12.5 * scale))
                                                    .text_color(ink(CRT_MUTED))
                                                    .child(match pres {
                                                        MatrixPresence::Online => "Online".into(),
                                                        MatrixPresence::Idle => t_um("idle"),
                                                        MatrixPresence::Dnd => {
                                                            t_um("do_not_disturb")
                                                        }
                                                        MatrixPresence::Offline => "Offline".into(),
                                                    }),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .id("mum-close")
                            .cursor_pointer()
                            .px(px(6.0))
                            .text_color(ink(CRT_MUTED))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.community.session.user_menu = None;
                                cx.notify();
                            }))
                            .child("✕"),
                    ),
            )
            .child(
                div()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .bg(ink(CRT_FRAME_BG))
                    .border_1()
                    .border_color(ink_a(0xb4ffcd22))
                    .text_size(px(13.5 * scale))
                    .text_color(if game.is_some() {
                        ink(CRT_GREEN)
                    } else {
                        ink(CRT_DIM)
                    })
                    .child(match game {
                        Some(g) => format!("🎮 {}: {g}", t_um("playing")),
                        None => t_um("not_playing_right_now"),
                    }),
            )
            .when(!is_me && !umenu.profile_only, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.5 * scale))
                                .text_color(ink(CRT_TEXT))
                                .child(format!("{}: {}%", t_um("user_volume"), vol_pref.volume)),
                        )
                        .child(
                            div()
                                .flex()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .id("mum-vol-dec")
                                        .cursor_pointer()
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(ink_a(0xb4ffcd33))
                                        .text_size(px(12.5 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.set_matrix_user_volume(
                                                uid_vol_dec.clone(),
                                                vol_pref.volume.saturating_sub(15),
                                                vol_pref.muted,
                                                cx,
                                            );
                                        }))
                                        .child("-15%"),
                                )
                                .child(
                                    div()
                                        .id("mum-vol-inc")
                                        .cursor_pointer()
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(ink_a(0xb4ffcd33))
                                        .text_size(px(12.5 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.set_matrix_user_volume(
                                                uid_vol_inc.clone(),
                                                (vol_pref.volume + 15).min(200),
                                                vol_pref.muted,
                                                cx,
                                            );
                                        }))
                                        .child("+15%"),
                                )
                                .child(
                                    div()
                                        .id("mum-mute")
                                        .cursor_pointer()
                                        .px(px(7.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(if vol_pref.muted {
                                            ink(CRT_DANGER_BORDER)
                                        } else {
                                            ink_a(0xb4ffcd33)
                                        })
                                        .text_size(px(12.5 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.set_matrix_user_volume(
                                                uid_mute.clone(),
                                                vol_pref.volume,
                                                !vol_pref.muted,
                                                cx,
                                            );
                                        }))
                                        .child(t_um("mute")),
                                ),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id("mum-copy-id")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(ink_a(0xb4ffcd33))
                            .text_size(px(13.0 * scale))
                            .text_color(ink(CRT_MINT))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(uid_copy.clone()));
                                s.community.session.user_menu = None;
                                cx.notify();
                            }))
                            .child(t_um("copy_user_id")),
                    )
                    .when(!is_me, |d| {
                        d.child(
                            div()
                                .id("mum-block")
                                .cursor_pointer()
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(ink(CRT_DANGER_BORDER))
                                .bg(ink(CRT_DANGER_BG))
                                .text_size(px(13.0 * scale))
                                .text_color(ink(CRT_DANGER_TEXT))
                                .on_click(cx.listener(move |s, _, _, cx| {
                                    s.community.session.user_menu = None;
                                    s.set_matrix_user_blocked(uid_block.clone(), true, cx);
                                }))
                                .child(t_um("block")),
                        )
                    }),
            );

        if let Some(anchor) = umenu.anchor {
            layers.push(
                div()
                    .id("matrix-user-profile-backdrop")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.community.session.user_menu = None;
                            cx.notify();
                        }),
                    )
                    .child(
                        deferred(
                            anchored()
                                .position(point(px(anchor.x), px(anchor.y)))
                                .anchor(Corner::TopLeft)
                                .snap_to_window_with_margin(px(10.0))
                                .child(card),
                        )
                        .with_priority(10),
                    )
                    .into_any_element(),
            );
        } else {
            layers.push(
                div()
                    .id("matrix-user-profile-backdrop")
                    .occlude()
                    .absolute()
                    .inset_0()
                    .bg(ink_a(0x00000070))
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.community.session.user_menu = None;
                            cx.notify();
                        }),
                    )
                    .child(card)
                    .into_any_element(),
            );
        }
    }
}
