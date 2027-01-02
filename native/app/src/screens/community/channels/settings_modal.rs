//! Matrix Channel Settings modal (Overview, Permissions, Roles, Invite).
use super::super::crt::*;
use super::settings_change::{can_edit_levels, can_set_permission, next_role};
use super::state::ChannelEditTab;
use crate::state::Shell;
use gpui::{prelude::*, *};
use peligames_desktop::matrix::ROOM;

impl Shell {
    pub(in crate::screens::community) fn matrix_channel_settings_modal(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.community.channels.channel_settings_modal.as_ref()?;
        let scale = self.preferences.scale * letters();
        let accent = crate::widgets::palette(cx).accent;
        let t_cs = |k| self.matrix_text("ui-matrix-channel-settings", k);
        let tab = modal.tab;

        let tab_btn = |id: &'static str, kind: ChannelEditTab, label: String| {
            let active = tab == kind;
            div()
                .id(id)
                .cursor_pointer()
                .px(px(12.0))
                .py(px(6.0))
                .rounded_t(px(2.0))
                .border_1()
                .border_b_0()
                .border_color(if active {
                    Hsla::from(ink(CRT_STATUS_BORDER))
                } else {
                    Hsla::from(rgba(0x00000000))
                })
                .bg(if active {
                    Hsla::from(ink(0x0b1712))
                } else {
                    Hsla::from(rgba(0x00000000))
                })
                .hover(|h| h.text_color(ink(CRT_MINT)))
                .text_size(px(14.5 * scale))
                .text_color(if active {
                    ink(CRT_MINT)
                } else {
                    ink(CRT_MUTED)
                })
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(m) = &mut s.community.channels.channel_settings_modal {
                        m.tab = kind;
                        m.error = None;
                        m.notice = None;
                    }
                    cx.notify();
                }))
                .child(label)
        };

        let settings = modal.settings.as_ref();
        let editable = settings.is_some_and(can_edit_levels);
        let can_save = !modal.saving && modal.pending_change(cx).is_some();
        let save_btn = |id: &'static str, label: &'static str| {
            div().flex().child(
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .px(px(14.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(rgb(accent))
                    .bg(Hsla::from(rgb(accent)).opacity(0.24))
                    .text_size(px(14.5 * scale))
                    .text_color(ink(CRT_MINT))
                    .map(|d| {
                        if can_save {
                            d.cursor_pointer()
                                .on_click(cx.listener(|s, _, _, cx| s.save_channel_settings(cx)))
                        } else {
                            d.opacity(0.5)
                        }
                    })
                    .child(label),
            )
        };

        let mut body = div().flex().flex_col().gap(px(12.0));
        if modal.loading {
            body = body.child(
                div()
                    .text_size(px(14.5 * scale))
                    .text_color(ink(CRT_MUTED))
                    .child(t_cs("reading_the_channel_from_matrix")),
            );
        } else {
            if let Some(err) = &modal.error {
                body = body.child(
                    div()
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(ink(CRT_DANGER_BORDER))
                        .bg(ink(CRT_DANGER_BG))
                        .text_size(px(13.5 * scale))
                        .text_color(ink(CRT_DANGER_TEXT))
                        .child(err.clone()),
                );
            }
            if let Some(note) = &modal.notice {
                body = body.child(
                    div()
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(ink_a(0xb4ffcd44))
                        .text_size(px(13.5 * scale))
                        .text_color(ink(CRT_GREEN))
                        .child(note.clone()),
                );
            }

            match tab {
                ChannelEditTab::Overview => {
                    body = body
                        .child(
                            div()
                                .text_size(px(14.0 * scale))
                                .text_color(ink(CRT_MINT))
                                .child(t_cs("channel_name")),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(ink_a(0xb4ffcd40))
                                .bg(ink(0x060a0e))
                                .text_color(ink(CRT_MINT))
                                .child(modal.name_input.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(14.0 * scale))
                                .text_color(ink(CRT_MINT))
                                .child(t_cs("topic")),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(ink_a(0xb4ffcd40))
                                .bg(ink(0x060a0e))
                                .text_color(ink(CRT_MINT))
                                .child(modal.topic_input.clone()),
                        );
                    if modal.room_id != ROOM {
                        let jr = &modal.join_rule;
                        body = body.child(
                            div().flex().flex_wrap().gap(px(6.0)).children(
                                [
                                    ("mcs-jr-rest", "restricted", t_cs("all_members")),
                                    ("mcs-jr-inv", "invite", "Invite".to_string()),
                                    ("mcs-jr-pub", "public", "Public".to_string()),
                                ]
                                .into_iter()
                                .map(|(id, val, label)| {
                                    let active = jr == val;
                                    div()
                                        .id(id)
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .border_1()
                                        .border_color(if active {
                                            rgb(accent)
                                        } else {
                                            ink_a(0xb4ffcd33)
                                        })
                                        .text_size(px(13.5 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            if let Some(m) =
                                                &mut s.community.channels.channel_settings_modal
                                            {
                                                m.join_rule = val.into();
                                            }
                                            cx.notify();
                                        }))
                                        .child(label)
                                }),
                            ),
                        );
                    }
                    body = body.child(save_btn(
                        "mcs-save-overview",
                        if modal.saving { "..." } else { "Salvar" },
                    ));
                }
                ChannelEditTab::Permissions => {
                    let perms: Vec<(String, i64)> = modal
                        .permissions_draft
                        .iter()
                        .map(|(k, v)| (k.clone(), *v))
                        .collect();
                    for (p_idx, (perm_key, level)) in perms.into_iter().enumerate() {
                        let pk_row = perm_key.clone();
                        body = body.child(
                            div()
                                .p(px(8.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(ink_a(0xb4ffcd22))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(14.0 * scale))
                                        .text_color(ink(CRT_TEXT))
                                        .child(perm_key.clone()),
                                )
                                .child(
                                    div().flex().gap(px(5.0)).children(
                                        [
                                            (0, t_cs("all_members")),
                                            (50, t_cs("moderators")),
                                            (100, t_cs("administrators")),
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        .map(
                                            |(b_idx, (lvl, lbl))| {
                                                let active = level == lvl;
                                                let k = pk_row.clone();
                                                let allowed = settings.is_some_and(|s| {
                                                    can_set_permission(s, &k, lvl)
                                                });
                                                div()
                                                    .id(("mcs-perm", p_idx * 8 + b_idx))
                                                    .px(px(7.0))
                                                    .py(px(2.0))
                                                    .rounded(px(4.0))
                                                    .border_1()
                                                    .border_color(if active {
                                                        rgb(accent)
                                                    } else {
                                                        ink_a(0xb4ffcd33)
                                                    })
                                                    .text_size(px(12.5 * scale))
                                                    .text_color(ink(CRT_MINT))
                                                    .when(!allowed && !active, |d| d.opacity(0.5))
                                                    .when(allowed, |d| {
                                                        d.cursor_pointer().on_click(cx.listener(
                                                            move |s, _, _, cx| {
                                                                if let Some(m) = &mut s
                                                                    .community
                                                                    .channels
                                                                    .channel_settings_modal
                                                                {
                                                                    m.permissions_draft
                                                                        .insert(k.clone(), lvl);
                                                                }
                                                                cx.notify();
                                                            },
                                                        ))
                                                    })
                                                    .child(lbl)
                                            },
                                        ),
                                    ),
                                ),
                        );
                    }
                    body = body.child(save_btn("mcs-save-perms", "Salvar"));
                }
                ChannelEditTab::Roles => {
                    for (r_idx, (uid, power)) in modal.users_draft.clone().into_iter().enumerate() {
                        let next = settings.and_then(|s| next_role(s, &uid, power));
                        body = body.child(
                            div()
                                .p(px(8.0))
                                .rounded(px(6.0))
                                .border_1()
                                .border_color(ink_a(0xb4ffcd22))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(14.0 * scale))
                                        .text_color(ink(CRT_TEXT))
                                        .child(format!(
                                            "{} · {} ({power})",
                                            self.community.display_name(&uid),
                                            if power >= 100 {
                                                t_cs("administrator")
                                            } else if power >= 50 {
                                                t_cs("moderator")
                                            } else {
                                                t_cs("member")
                                            }
                                        )),
                                )
                                .child(
                                    div()
                                        .id(("mcs-role-toggle", r_idx))
                                        .debug_selector(move || format!("mcs-role-toggle-{r_idx}"))
                                        .px(px(8.0))
                                        .py(px(3.0))
                                        .rounded(px(4.0))
                                        .border_1()
                                        .border_color(ink_a(0xb4ffcd44))
                                        .text_size(px(12.5 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .map(|d| match next {
                                            None => d.opacity(0.5),
                                            Some(next) => d.cursor_pointer().on_click(cx.listener(
                                                move |s, _, _, cx| {
                                                    if let Some(m) = &mut s
                                                        .community
                                                        .channels
                                                        .channel_settings_modal
                                                        && let Some((_, p)) =
                                                            m.users_draft.get_mut(r_idx)
                                                    {
                                                        *p = next;
                                                    }
                                                    cx.notify();
                                                },
                                            )),
                                        })
                                        .child("⇄"),
                                ),
                        );
                    }
                    body = body
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .px(px(10.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(ink_a(0xb4ffcd40))
                                        .bg(ink(0x060a0e))
                                        .text_color(ink(CRT_MINT))
                                        .child(modal.role_user_input.clone()),
                                )
                                .child(
                                    div()
                                        .id("mcs-add-role")
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .rounded(px(6.0))
                                        .border_1()
                                        .border_color(rgb(accent))
                                        .text_size(px(14.0 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .when(!editable, |d| d.opacity(0.5))
                                        .when(editable, |d| {
                                            d.cursor_pointer().on_click(cx.listener(
                                                |s, _, _, cx| {
                                                    if let Some(m) = &mut s
                                                        .community
                                                        .channels
                                                        .channel_settings_modal
                                                    {
                                                        let uid = m
                                                            .role_user_input
                                                            .read(cx)
                                                            .content
                                                            .trim()
                                                            .to_string();
                                                        if uid.starts_with('@')
                                                            && !m
                                                                .users_draft
                                                                .iter()
                                                                .any(|(u, _)| u == &uid)
                                                        {
                                                            m.users_draft.push((uid, 50));
                                                            m.role_user_input
                                                                .update(cx, |i, cx| i.clear(cx));
                                                        }
                                                    }
                                                    cx.notify();
                                                },
                                            ))
                                        })
                                        .child("+"),
                                ),
                        )
                        .child(save_btn("mcs-save-roles", "Salvar"));
                }
                ChannelEditTab::Invite => {
                    body = body.child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .px(px(10.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(ink_a(0xb4ffcd40))
                                    .bg(ink(0x060a0e))
                                    .text_color(ink(CRT_MINT))
                                    .child(modal.invite_input.clone()),
                            )
                            .child(
                                div()
                                    .id("mcs-send-invite")
                                    .cursor_pointer()
                                    .px(px(14.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .bg(Hsla::from(rgb(accent)).opacity(0.24))
                                    .text_size(px(14.0 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.invite_to_matrix_channel(cx);
                                    }))
                                    .child("Convidar"),
                            ),
                    );
                }
            }
        }

        let scroll_handle = modal.scroll.clone();
        let ch_name = modal
            .settings
            .as_ref()
            .map(|s| s.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| modal.room_id.clone());

        Some(
            div()
                .id("matrix-channel-settings-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(ink_a(0x00000090)).backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.0))
                .child(
                    div()
                        .id("matrix-channel-settings-dialog")
                        .track_focus(&self.community.overlay_focus)
                        .debug_selector(|| "matrix-channel-settings-dialog".into())
                        .w(px(660.0))
                        .h(px(440.0))
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(ink(CRT_STATUS_BORDER))
                        .bg(ink(0x090e12))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            div()
                                .px(px(14.0))
                                .py(px(10.0))
                                .border_b_1()
                                .border_color(ink(CRT_STATUS_BORDER))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(18.0 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .child(format!("{} · {ch_name}", t_cs("edit_channel"))),
                                )
                                .child(
                                    div()
                                        .id("mcs-close")
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(2.0))
                                        .text_color(ink(CRT_DANGER_TEXT))
                                        .hover(|h| h.bg(ink_a(0xff8f9c20)))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.community.channels.channel_settings_modal = None;
                                            cx.notify();
                                        }))
                                        .child("✕"),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .px(px(14.0))
                                        .pt(px(8.0))
                                        .border_b_1()
                                        .border_color(ink(CRT_STATUS_BORDER))
                                        .bg(ink(0x060a0d))
                                        .flex()
                                        .flex_wrap()
                                        .items_end()
                                        .gap(px(4.0))
                                        .child(tab_btn(
                                            "mcs-tab-overview",
                                            ChannelEditTab::Overview,
                                            t_cs("overview"),
                                        ))
                                        .child(tab_btn(
                                            "mcs-tab-perms",
                                            ChannelEditTab::Permissions,
                                            t_cs("permissions"),
                                        ))
                                        .child(tab_btn(
                                            "mcs-tab-roles",
                                            ChannelEditTab::Roles,
                                            t_cs("roles"),
                                        ))
                                        .child(tab_btn(
                                            "mcs-tab-invite",
                                            ChannelEditTab::Invite,
                                            t_cs("invite"),
                                        )),
                                )
                                .child(
                                    div()
                                        .id("mcs-body-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .track_scroll(&scroll_handle)
                                        .p(px(16.0))
                                        .child(body),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
