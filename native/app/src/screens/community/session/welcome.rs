//! Disconnected Matrix welcome terminal view inside the CRT frame.
use super::super::crt::*;
use crate::{
    state::Shell,
    widgets::icons::{icon, icon_colored},
};
use gpui::{prelude::*, *};
use peligames_desktop::connections::{Action as ConnAction, Service};

impl Shell {
    pub(in crate::screens::community) fn matrix_welcome_view(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let card = &self.connections.cards[Service::Matrix.index()];
        let accent = crate::widgets::palette(cx).accent;
        let t = |k| self.i18n.section("ui-matrix-chat-panel", k);
        let locked = card.busy || card.pending || card.connected || card.in_use;

        let storage_box = {
            let st_t = |k| self.i18n.section("ui-connection-storage-choice", k);
            let tmp = card.temporary;
            let btn = |id: &'static str, selected: bool, label: String| {
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .px(px(12.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(if selected {
                        rgb(accent)
                    } else {
                        rgba(0xb4ffcd33)
                    })
                    .bg(if selected {
                        Hsla::from(rgb(accent)).opacity(0.22)
                    } else {
                        Hsla::from(rgba(0x090e12b8))
                    })
                    .text_color(if selected {
                        rgb(CRT_MINT)
                    } else {
                        rgb(CRT_MUTED)
                    })
                    .text_size(px(14.0 * scale))
                    .when(!locked, |d| d.cursor_pointer())
                    .when(locked, |d| d.opacity(0.6))
                    .child(label)
            };
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .mb(px(8.0))
                .child(
                    div()
                        .text_size(px(14.0 * scale))
                        .text_color(rgb(CRT_MUTED))
                        .child(st_t("where_to_save_sign_in")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            btn(
                                "matrix-welcome-storage-keyring",
                                !tmp,
                                st_t("remember_in_keyring"),
                            )
                            .when(!locked, |d| {
                                d.on_click(cx.listener(|s, _, _, cx| {
                                    s.connection_operation(
                                        Service::Matrix,
                                        ConnAction::Storage(false),
                                        cx,
                                    );
                                }))
                            }),
                        )
                        .child(
                            btn(
                                "matrix-welcome-storage-temp",
                                tmp,
                                st_t("temporary_session"),
                            )
                            .when(!locked, |d| {
                                d.on_click(cx.listener(|s, _, _, cx| {
                                    s.connection_operation(
                                        Service::Matrix,
                                        ConnAction::Storage(true),
                                        cx,
                                    );
                                }))
                            }),
                        ),
                )
        };

        let sign_in_label = if card.pending {
            t("waiting_for_sign_in")
        } else {
            t("sign_in_with_matrix")
        };

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .p(px(28.0))
            .gap(px(12.0))
            .child(storage_box)
            .child(icon_colored("connection-matrix", rgb(accent)).size(px(40.0)))
            .child(
                div()
                    .text_size(px(28.0 * scale))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(CRT_MINT))
                    .child(t("connect_to_the_community")),
            )
            .child(
                div()
                    .max_w(px(460.0))
                    .text_center()
                    .text_size(px(16.0 * scale))
                    .text_color(rgb(CRT_TEXT))
                    .child(t("talk_about_games_mods_and_linux_in_a_terminal_style_chat_sign_in_with_your_matrix_accoun")),
            )
            .child(
                div()
                    .id("matrix-welcome-signin")
                    .debug_selector(|| "matrix-welcome-signin".into())
                    .mt(px(4.0))
                    .px(px(18.0))
                    .py(px(9.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(accent))
                    .bg(Hsla::from(rgb(accent)).opacity(0.24))
                    .text_color(rgb(CRT_MINT))
                    .text_size(px(17.0 * scale))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .when(!card.busy && !card.pending, |d| {
                        d.cursor_pointer()
                            .hover(|h| h.bg(Hsla::from(rgb(accent)).opacity(0.35)))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.connection_operation(Service::Matrix, ConnAction::Connect, cx);
                            }))
                    })
                    .when(card.busy || card.pending, |d| d.opacity(0.65))
                    .child(icon(cx, "connection-matrix").size(px(18.0)))
                    .child(sign_in_label),
            )
            .when_some(card.error.clone(), |d, err| {
                d.child(
                    div()
                        .max_w(px(440.0))
                        .px(px(12.0))
                        .py(px(6.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(rgb(CRT_DANGER_BORDER))
                        .bg(rgb(CRT_DANGER_BG))
                        .text_size(px(14.0 * scale))
                        .text_color(rgb(CRT_DANGER_TEXT))
                        .child(err),
                )
            })
            .child(
                div()
                    .max_w(px(420.0))
                    .text_center()
                    .text_size(px(14.0 * scale))
                    .text_color(rgb(CRT_SUBTLE))
                    .child(if card.pending {
                        t("authorize_in_your_browser_and_return_here_sign_in_expires_in_three_minutes")
                    } else {
                        t("your_password_is_not_saved_in_the_launcher")
                    }),
            )
            .into_any_element()
    }
}
