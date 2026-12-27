//! PeliGames in-game overlay controls.

use super::{
    settings_state::{
        details_action_feedback, details_card, details_row, details_save_status_badge,
        details_segment_btn, details_segmented, neural_switch,
    },
    *,
};

impl Shell {
    fn commit_bg_fps_input(&mut self, cx: &mut Context<Self>) {
        let raw = self
            .details_runtime
            .settings
            .bg_fps_input
            .as_ref()
            .map(|e| e.read(cx).content.trim().to_string())
            .unwrap_or_default();
        match raw.parse::<u32>() {
            Ok(v) if (1..=1000).contains(&v) => {
                let mut next = self.details_runtime.settings.draft.clone();
                next.overlay_enabled = Some(true);
                next.background_fps = Some(v);
                self.commit_details_advanced(next, Some("FPS sem foco salvo."), cx);
            }
            _ => {
                self.details_runtime.settings.error =
                    Some("Informe FPS sem foco entre 1 e 1000.".into());
                cx.notify();
            }
        }
    }

    pub(super) fn game_overlay_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.details_runtime.settings.ensure_inputs(cx);
        self.refresh_overlay_status(cx);
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let s = &self.details_runtime.settings;
        let draft = &s.draft;
        let blocked = s.busy;
        let bg_fps_input = s.bg_fps_input.clone().unwrap();
        let overlay_on = draft.overlay_enabled == Some(true);
        // A game that no longer supports it can still have it turned off.
        let overlay_blocked = blocked || (!overlay_on && !s.overlay.can_turn_on());

        let limiter_on = draft.background_fps.is_some();
        let limiter_supported = s.overlay.limiter_supported();
        let limiter_blocked = blocked || !overlay_on || (!limiter_on && !limiter_supported);

        details_card(cx)
            .w_full()
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        details_row(cx, true)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(px(14. * scale)).child(
                                        if self.preferences.language.starts_with("pt") {
                                            "Ativar no jogo"
                                        } else {
                                            "Enable in game"
                                        },
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12. * scale))
                                            .text_color(rgb(colors.muted))
                                            .child(
                                                self.i18n
                                                    .section(
                                                        "ui-game-performance-panel",
                                                        "in_game_controls_open_with_shortcut",
                                                    )
                                                    .replace("{shortcut}", s.overlay.shortcut()),
                                            ),
                                    ),
                            )
                            .child(
                                neural_switch(cx, "overlay-enabled", overlay_on, overlay_blocked)
                                    .debug_selector(|| "overlay-enabled".into())
                                    .when(!overlay_blocked, |d| {
                                        d.on_click(cx.listener(|shell, _, _, cx| {
                                            let mut next =
                                                shell.details_runtime.settings.draft.clone();
                                            let next_on = next.overlay_enabled != Some(true);
                                            next.overlay_enabled = Some(next_on);
                                            if !next_on {
                                                next.background_fps = None;
                                            }
                                            shell.commit_details_advanced(
                                                next,
                                                Some("Overlay atualizado."),
                                                cx,
                                            );
                                        }))
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .debug_selector(|| "overlay-support".into())
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child(match s.overlay.unavailable() {
                                Some(reason) => reason.to_owned(),
                                None => self.i18n.section(
                                    "ui-game-performance-panel",
                                    "experimental_requires_64_bit_vulkan_native_linux_input_requires_wayland_32_bit_windows_g",
                                ),
                            }),
                    ),
            )
            .when(overlay_on, |d| d.children(self.overlay_last_session(cx)))
            .child(
                div()
                    .w_full()
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(px(14. * scale)).child(
                                        self.i18n.section(
                                            "ui-game-performance-panel",
                                            "limit_fps_when_unfocused",
                                        ),
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12. * scale))
                                            .text_color(rgb(colors.muted))
                                            .child(self.i18n.section(
                                                "ui-game-performance-panel",
                                                if limiter_supported {
                                                    "uses_mangohud_while_the_overlay_is_loaded_even_with_both_panels_hidden"
                                                } else {
                                                    "unfocused_fps_limit_is_not_available_on_flatpak"
                                                },
                                            )),
                                    ),
                            )
                            .child(
                                neural_switch(
                                    cx,
                                    "overlay-bg-fps-switch",
                                    limiter_on,
                                    limiter_blocked,
                                )
                                .debug_selector(|| "overlay-bg-fps-switch".into())
                                .when(!limiter_blocked, |d| {
                                    d.on_click(cx.listener(|shell, _, _, cx| {
                                        let settings = &mut shell.details_runtime.settings;
                                        let mut next = settings.draft.clone();
                                        if next.background_fps.is_none()
                                            && let Some(error) = settings.overlay.limiter_missing()
                                        {
                                            settings.error = Some(error.to_owned());
                                            cx.notify();
                                            return;
                                        }
                                        next.overlay_enabled = Some(true);
                                        next.background_fps = if next.background_fps.is_some() {
                                            None
                                        } else {
                                            Some(0)
                                        };
                                        shell.commit_details_advanced(
                                            next,
                                            Some("FPS sem foco atualizado."),
                                            cx,
                                        );
                                    }))
                                }),
                            ),
                    )
                    .when(limiter_on, |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .pt(px(6.))
                                .border_t_1()
                                .border_color(colors.line)
                                .child(div().text_size(px(14. * scale)).child(
                                    self.i18n
                                        .section("ui-game-performance-panel", "background_fps"),
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .justify_end()
                                        .gap(px(8.))
                                        .child(details_segmented(cx).children(
                                            [0, 30, 60].into_iter().map(|n| {
                                                let label = if n == 0 {
                                                    self.i18n.section(
                                                        "ui-game-performance-panel",
                                                        "automatic",
                                                    )
                                                } else {
                                                    n.to_string()
                                                };
                                                let mut next = draft.clone();
                                                next.overlay_enabled = Some(true);
                                                next.background_fps = Some(n);
                                                details_segment_btn(
                                                    cx,
                                                    SharedString::from(format!("overlay-bg-fps-{n}")),
                                                    label,
                                                    draft.background_fps == Some(n),
                                                    blocked,
                                                )
                                                .when(!blocked, |p| {
                                                    p.on_click(cx.listener(
                                                        move |shell, _, _, cx| {
                                                            shell.commit_details_advanced(
                                                                next.clone(),
                                                                Some("FPS sem foco atualizado."),
                                                                cx,
                                                            );
                                                        },
                                                    ))
                                                })
                                            }),
                                        ))
                                        .child(
                                            div()
                                                .w(px(76.))
                                                .on_key_down(cx.listener(
                                                    |shell, e: &KeyDownEvent, _, cx| {
                                                        if e.keystroke.key == "enter"
                                                            && !shell.details_runtime.settings.busy
                                                        {
                                                            shell.commit_bg_fps_input(cx);
                                                            cx.stop_propagation();
                                                        }
                                                    },
                                                ))
                                                .child(bg_fps_input),
                                        ),
                                ),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.i18n.section(
                                "ui-game-performance-panel",
                                "automatic_uses_mangohud_s_lowest_positive_limit_or_30_fps_if_none_restores_the_configure",
                            )),
                    ),
            )
            .when_some(details_save_status_badge(cx, s, scale), |d, badge| {
                d.child(div().flex().justify_end().child(badge))
            })
            .child(details_action_feedback(s, scale))
            .into_any_element()
    }
}
