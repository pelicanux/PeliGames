//! Matrix Settings domain: state, audio devices, shortcuts, and settings modal.
mod address;
pub mod state;
pub use state::*;

use super::crt::*;
use super::media::avatar_tile;
use crate::state::Shell;
use gpui::{prelude::*, *};
use peligames_desktop::{
    connections::{Action as ConnAction, Service},
    matrix::ShortcutPreferences,
};

impl Shell {
    pub(super) fn matrix_settings_modal(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.community.settings.settings_modal.as_ref()?;
        let scale = self.preferences.scale * letters();
        let accent = crate::widgets::palette(cx).accent;
        let t_set = |k| self.matrix_text("ui-matrix-settings", k);
        let t_panel = |k| self.matrix_text("ui-matrix-user-panel", k);
        let t_sc = |k| self.matrix_text("ui-matrix-shortcut-settings", k);
        let me = self.community.session.user_id.clone().unwrap_or_default();
        let tab = modal.tab;

        let tab_btn = |id: &'static str, kind: SettingsTab, label: String| {
            let active = tab == kind;
            div()
                .id(id)
                .cursor_pointer()
                .px(px(9.0))
                .py(px(3.0))
                .rounded(px(4.0))
                .border_1()
                .border_color(if active {
                    Hsla::from(ink(CRT_STATUS_BORDER))
                } else {
                    Hsla::from(ink(0x2d4a3c))
                })
                .bg(if active {
                    Hsla::from(ink(0x0b1712))
                } else {
                    Hsla::from(rgba(0x00000000))
                })
                .hover(|h| h.text_color(ink(CRT_MINT)))
                .text_size(px(17. * scale))
                .text_color(if active {
                    ink(CRT_MINT)
                } else {
                    ink(CRT_MUTED)
                })
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Some(m) = &mut s.community.settings.settings_modal {
                        m.tab = kind;
                        m.notice = None;
                    }
                    cx.notify();
                }))
                .child(label)
        };

        let tabs_nav = div()
            .flex_shrink_0()
            .px(px(14.0))
            .pt(px(8.0))
            .border_b_1()
            .border_color(ink(CRT_STATUS_BORDER))
            .flex()
            .flex_wrap()
            .items_end()
            .gap(px(4.0))
            .child(tab_btn(
                "ms-tab-profile",
                SettingsTab::Profile,
                t_set("profile"),
            ))
            .child(tab_btn("ms-tab-look", SettingsTab::Look, t_set("look")))
            .child(tab_btn("ms-tab-voice", SettingsTab::Voice, t_set("voice_audio")))
            .child(tab_btn(
                "ms-tab-screen",
                SettingsTab::Screen,
                t_set("screen"),
            ))
            .child(tab_btn(
                "ms-tab-shortcuts",
                SettingsTab::Shortcuts,
                t_set("shortcuts"),
            ))
            .child(tab_btn(
                "ms-tab-blocked",
                SettingsTab::Blocked,
                t_set("blocked"),
            ))
            .child(tab_btn(
                "ms-tab-account",
                SettingsTab::Account,
                t_set("account"),
            ));

        let mut content = div().flex().flex_col().gap(px(12.0));
        if let Some(note) = &modal.notice {
            content = content.child(
                div()
                    .p(px(8.0))
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(ink_a(0xb4ffcd44))
                    .bg(ink_a(0x0d151be6))
                    .text_size(px(15.0 * scale))
                    .text_color(ink(CRT_MINT))
                    .child(note.clone()),
            );
        }

        let choice = |id: &'static str, active: bool, label: String, desc: String| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .cursor_pointer()
                .p(px(10.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(if active { rgb(accent) } else { ink_a(0xb4ffcd33) })
                .bg(if active {
                    Hsla::from(rgb(accent)).opacity(0.16)
                } else {
                    Hsla::from(ink(0x0d151b))
                })
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().text_size(px(16.5 * scale)).text_color(ink(CRT_MINT)).child(label))
                .child(div().text_size(px(14.0 * scale)).text_color(ink(CRT_MUTED)).child(desc))
        };

        match tab {
            SettingsTab::Look => {
                let follows = self.preferences.matrix.launcher_theme;
                content = content.children(
                    [
                        ("ms-look-terminal", false, "terminal", "terminal_description"),
                        ("ms-look-launcher", true, "launcher_theme", "launcher_theme_description"),
                    ]
                    .map(|(id, value, label, description)| {
                        choice(id, follows == value, t_set(label), t_set(description)).on_click(
                            cx.listener(move |s, _, _, cx| s.follow_launcher_theme(value, cx)),
                        )
                    }),
                );
            }
            SettingsTab::Profile => {
                let avatar = self
                    .community
                    .media
                    .avatars
                    .get(&me)
                    .and_then(|v| v.clone());
                let name = self.community.display_name(&me);
                content = content
                    .child(
                        div()
                            .text_size(px(17.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(t_set("picture")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(avatar_tile(
                                avatar,
                                &name,
                                72.0,
                                0.0,
                                Hsla::from(ink_a(0xb4ffcd55)),
                                Hsla::from(ink(CRT_MINT)),
                                20.0 * scale,
                            ))
                            .child(
                                div()
                                    .id("ms-change-avatar")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .bg(Hsla::from(rgb(accent)).opacity(0.2))
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.pick_and_save_matrix_avatar(cx);
                                    }))
                                    .child(if modal.saving_avatar {
                                        t_set("uploading")
                                    } else {
                                        t_set("change_picture")
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(16.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(t_set("display_name")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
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
                                    .child(modal.name_input.clone()),
                            )
                            .child(
                                div()
                                    .id("ms-save-name")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .bg(Hsla::from(rgb(accent)).opacity(0.22))
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.save_matrix_profile_name(cx);
                                    }))
                                    .child(if modal.saving_name {
                                        t_set("saving")
                                    } else {
                                        t_set("save")
                                    }),
                            ),
                    )
                    .children(self.address_row(scale, cx))
                    .child(
                        div()
                            .debug_selector(|| "ms-my-card".into())
                            .pt(px(8.0))
                            .text_size(px(16.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(t_set("my_card")),
                    )
                    .child(self.card_editor(cx));
            }
            SettingsTab::Voice => {
                let mp = &self.preferences.matrix;
                let mic_level = (modal.mic_meter.output * 100.0).min(100.0);
                let step_btn = |id: &'static str, label: &'static str| {
                    div()
                        .id(id)
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(2.0))
                        .border_1()
                        .border_color(ink_a(0xb4ffcd33))
                        .bg(ink(0x0d151b))
                        .text_size(px(14.5 * scale))
                        .text_color(ink(CRT_MINT))
                        .child(label)
                };

                // Output & input devices list
                let mut inputs_row = div().flex().flex_wrap().gap(px(5.0)).child(
                    div()
                        .id("ms-in-default")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(if mp.input.is_none() {
                            rgb(accent)
                        } else {
                            ink_a(0xb4ffcd33)
                        })
                        .text_size(px(14.5 * scale))
                        .text_color(ink(CRT_MINT))
                        .on_click(cx.listener(|s, _, _, cx| {
                            let out = s.preferences.matrix.output.clone();
                            s.set_matrix_audio_device(None, out, cx);
                        }))
                        .child(t_set("system_default")),
                );
                for (i, dev) in modal.audio_devices.inputs.iter().enumerate() {
                    let selected = mp.input.as_deref() == Some(&dev.id);
                    let id = dev.id.clone();
                    inputs_row = inputs_row.child(
                        div()
                            .id(("ms-in-dev", i))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(if selected {
                                rgb(accent)
                            } else {
                                ink_a(0xb4ffcd33)
                            })
                            .text_size(px(14.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let out = s.preferences.matrix.output.clone();
                                s.set_matrix_audio_device(Some(id.clone()), out, cx);
                            }))
                            .child(dev.name.clone()),
                    );
                }

                let mut outputs_row = div().flex().flex_wrap().gap(px(5.0)).child(
                    div()
                        .id("ms-out-default")
                        .cursor_pointer()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(5.0))
                        .border_1()
                        .border_color(if mp.output.is_none() {
                            rgb(accent)
                        } else {
                            ink_a(0xb4ffcd33)
                        })
                        .text_size(px(14.5 * scale))
                        .text_color(ink(CRT_MINT))
                        .on_click(cx.listener(|s, _, _, cx| {
                            let inp = s.preferences.matrix.input.clone();
                            s.set_matrix_audio_device(inp, None, cx);
                        }))
                        .child(t_set("system_default")),
                );
                for (i, dev) in modal.audio_devices.outputs.iter().enumerate() {
                    let selected = mp.output.as_deref() == Some(&dev.id);
                    let id = dev.id.clone();
                    outputs_row = outputs_row.child(
                        div()
                            .id(("ms-out-dev", i))
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(5.0))
                            .border_1()
                            .border_color(if selected {
                                rgb(accent)
                            } else {
                                ink_a(0xb4ffcd33)
                            })
                            .text_size(px(14.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let inp = s.preferences.matrix.input.clone();
                                s.set_matrix_audio_device(inp, Some(id.clone()), cx);
                            }))
                            .child(dev.name.clone()),
                    );
                }

                content = content
                    .child(
                        div()
                            .text_size(px(16.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(t_set("microphone")),
                    )
                    .child(inputs_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_TEXT))
                                    .child(format!(
                                        "{}: {}%",
                                        t_set("microphone_volume"),
                                        mp.mic_volume
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(step_btn("ms-mic-dec", "-10%").on_click(cx.listener(
                                        |s, _, _, cx| {
                                            let m = &s.preferences.matrix;
                                            s.apply_voice_prefs(
                                                m.muted,
                                                m.deafened,
                                                m.volume,
                                                m.mic_volume.saturating_sub(10),
                                                m.noise_mode.clone(),
                                                m.agc,
                                                cx,
                                            );
                                        },
                                    )))
                                    .child(step_btn("ms-mic-inc", "+10%").on_click(cx.listener(
                                        |s, _, _, cx| {
                                            let m = &s.preferences.matrix;
                                            s.apply_voice_prefs(
                                                m.muted,
                                                m.deafened,
                                                m.volume,
                                                (m.mic_volume + 10).min(200),
                                                m.noise_mode.clone(),
                                                m.agc,
                                                cx,
                                            );
                                        },
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(16.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(t_set("audio_output")),
                    )
                    .child(outputs_row)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_TEXT))
                                    .child(format!("{}: {}%", t_set("reception_volume"), mp.volume)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(step_btn("ms-vol-dec", "-10%").on_click(cx.listener(
                                        |s, _, _, cx| {
                                            let m = &s.preferences.matrix;
                                            s.apply_voice_prefs(
                                                m.muted,
                                                m.deafened,
                                                m.volume.saturating_sub(10),
                                                m.mic_volume,
                                                m.noise_mode.clone(),
                                                m.agc,
                                                cx,
                                            );
                                        },
                                    )))
                                    .child(step_btn("ms-vol-inc", "+10%").on_click(cx.listener(
                                        |s, _, _, cx| {
                                            let m = &s.preferences.matrix;
                                            s.apply_voice_prefs(
                                                m.muted,
                                                m.deafened,
                                                (m.volume + 10).min(200),
                                                m.mic_volume,
                                                m.noise_mode.clone(),
                                                m.agc,
                                                cx,
                                            );
                                        },
                                    ))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .id("ms-test-mic")
                                    .cursor_pointer()
                                    .px(px(10.0))
                                    .py(px(5.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .text_size(px(15.0 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.toggle_matrix_mic_test(cx);
                                    }))
                                    .child(if modal.testing_mic {
                                        t_set("stop_test")
                                    } else {
                                        t_set("test_microphone")
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .h(px(10.0))
                                    .rounded(px(999.0))
                                    .bg(ink(0x060a0e))
                                    .border_1()
                                    .border_color(ink_a(0xb4ffcd33))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative((mic_level / 100.0).clamp(0.0, 1.0)))
                                            .bg(if modal.mic_meter.output > 0.015 {
                                                ink(CRT_GREEN)
                                            } else {
                                                rgb(accent)
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        div().flex().flex_wrap().gap(px(6.0)).children(
                            [
                                ("ms-noise-off", "off", t_panel("off")),
                                ("ms-noise-std", "standard", t_panel("standard_webrtc")),
                                ("ms-noise-rnn", "rnnoise", t_panel("rnnoise_recommended")),
                            ]
                            .into_iter()
                            .map(|(id, code, label)| {
                                let active = mp.noise_mode == code;
                                let c = code.to_string();
                                div()
                                    .id(id)
                                    .cursor_pointer()
                                    .px(px(9.0))
                                    .py(px(4.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(if active {
                                        rgb(accent)
                                    } else {
                                        ink_a(0xb4ffcd33)
                                    })
                                    .text_size(px(14.5 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        let m = &s.preferences.matrix;
                                        s.apply_voice_prefs(
                                            m.muted,
                                            m.deafened,
                                            m.volume,
                                            m.mic_volume,
                                            c.clone(),
                                            m.agc,
                                            cx,
                                        );
                                    }))
                                    .child(label)
                            }),
                        ),
                    )
                    .child(
                        div()
                            .id("ms-agc-toggle")
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .p(px(8.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(ink_a(0xb4ffcd33))
                            .on_click(cx.listener(|s, _, _, cx| {
                                let m = &s.preferences.matrix;
                                s.apply_voice_prefs(
                                    m.muted,
                                    m.deafened,
                                    m.volume,
                                    m.mic_volume,
                                    m.noise_mode.clone(),
                                    !m.agc,
                                    cx,
                                );
                            }))
                            .child(
                                div()
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .child(t_set("automatic_microphone_gain")),
                            )
                            .child(
                                div()
                                    .text_size(px(15.0 * scale))
                                    .text_color(if mp.agc { ink(CRT_GREEN) } else { ink(CRT_DIM) })
                                    .child(if mp.agc { "ON" } else { "OFF" }),
                            ),
                    );
            }
            SettingsTab::Screen => {
                let fits = [
                    (
                        "ms-fit-fill",
                        "fill",
                        "fill_the_frame",
                        "fills_the_curved_screen_without_stretching_edges_may_be_cropped",
                    ),
                    (
                        "ms-fit-contain",
                        "contain",
                        "fit_the_entire_picture",
                        "shows_the_entire_picture_inside_the_frame_with_margins_when_needed",
                    ),
                ];
                content = content
                    .child(
                        div()
                            .text_size(px(17.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(t_set("full_screen_picture")),
                    )
                    .children(fits.map(|(id, value, label, description)| {
                        let active = self.preferences.matrix.screen_fit == value;
                        choice(id, active, t_set(label), t_set(description)).on_click(
                            cx.listener(move |s, _, _, cx| {
                                let mut next = s.preferences.clone();
                                next.matrix.screen_fit = value.into();
                                let _ = s.services.save_preferences(&next);
                                s.preferences = next;
                                cx.notify();
                            }),
                        )
                    }));
            }
            SettingsTab::Shortcuts => {
                let sc = &self.preferences.matrix.shortcuts;
                let row = |id: &'static str,
                           clear_id: &'static str,
                           target: &'static str,
                           label: String,
                           val: String| {
                    let recording = modal.recording_shortcut == Some(target);
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .p(px(8.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(ink_a(0xb4ffcd33))
                        .child(
                            div()
                                .text_size(px(16.0 * scale))
                                .text_color(ink(CRT_TEXT))
                                .child(label),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .id(id)
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .border_1()
                                        .border_color(if recording {
                                            ink(CRT_YELLOW)
                                        } else {
                                            ink_a(0xb4ffcd44)
                                        })
                                        .bg(ink(0x060a0e))
                                        .text_size(px(15.0 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            if let Some(m) =
                                                &mut s.community.settings.settings_modal
                                            {
                                                m.recording_shortcut = Some(target);
                                                m.shortcut_error = None;
                                            }
                                            cx.notify();
                                        }))
                                        .child(if recording {
                                            t_sc("press_keys")
                                        } else if val.is_empty() {
                                            "—".into()
                                        } else {
                                            val
                                        }),
                                )
                                .child(
                                    div()
                                        .id(clear_id)
                                        .cursor_pointer()
                                        .px(px(6.0))
                                        .py(px(4.0))
                                        .rounded(px(4.0))
                                        .text_color(ink(CRT_MUTED))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            let mut next = s.preferences.clone();
                                            if target == "microphone" {
                                                next.matrix.shortcuts.microphone.clear();
                                            } else {
                                                next.matrix.shortcuts.deafen.clear();
                                            }
                                            let _ = s.services.save_preferences(&next);
                                            s.preferences = next;
                                            cx.notify();
                                        }))
                                        .child(words("[x]".into())),
                                ),
                        )
                };

                content = content
                    .child(
                        div()
                            .text_size(px(15.0 * scale))
                            .text_color(ink(CRT_MUTED))
                            .child(t_sc("record_shortcuts_to_control_the_call_with_matrix_closed_for_use_while_gaming_apply_globa")),
                    )
                    .child(row(
                        "ms-sc-mic",
                        "ms-sc-mic-clr",
                        "microphone",
                        t_sc("microphone"),
                        sc.microphone.clone(),
                    ))
                    .child(row(
                        "ms-sc-deafen",
                        "ms-sc-deafen-clr",
                        "deafen",
                        t_sc("deafen"),
                        sc.deafen.clone(),
                    ))
                    .when_some(modal.shortcut_error.clone(), |d, e| {
                        d.child(
                            div()
                                .text_size(px(14.5 * scale))
                                .text_color(ink(CRT_DANGER_TEXT))
                                .child(e),
                        )
                    })
                    .when_some(modal.shortcut_status.clone(), |d, s| {
                        d.child(
                            div()
                                .text_size(px(14.5 * scale))
                                .text_color(ink(CRT_GREEN))
                                .child(s),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("ms-sc-apply")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(rgb(accent))
                                    .bg(Hsla::from(rgb(accent)).opacity(0.22))
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        if let Some(m) = &mut s.community.settings.settings_modal {
                                            m.applying_shortcuts = true;
                                            m.shortcut_error = None;
                                        }
                                        s.apply_matrix_shortcuts_background(cx);
                                        cx.notify();
                                    }))
                                    .child(if modal.applying_shortcuts {
                                        t_sc("applying")
                                    } else {
                                        t_sc("apply_shortcuts")
                                    }),
                            )
                            .child(
                                div()
                                    .id("ms-sc-reset")
                                    .cursor_pointer()
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(6.0))
                                    .border_1()
                                    .border_color(ink_a(0xb4ffcd33))
                                    .text_size(px(15.5 * scale))
                                    .text_color(ink(CRT_MUTED))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        let mut next = s.preferences.clone();
                                        next.matrix.shortcuts = ShortcutPreferences::default();
                                        let _ = s.services.save_preferences(&next);
                                        s.preferences = next;
                                        s.services.matrix_stop_shortcuts();
                                        if let Some(m) = &mut s.community.settings.settings_modal {
                                            m.shortcut_status = Some(
                                                s.i18n.section(
                                                    "ui-matrix-shortcut-settings",
                                                    "shortcuts_removed",
                                                ),
                                            );
                                        }
                                        cx.notify();
                                    }))
                                    .child(t_sc("restore_defaults_no_shortcuts")),
                            ),
                    );
            }
            SettingsTab::Blocked => {
                if self.community.session.ignored.is_empty() {
                    content = content.child(
                        div()
                            .text_size(px(15.5 * scale))
                            .text_color(ink(CRT_MUTED))
                            .child(t_set("nobody_blocked")),
                    );
                } else {
                    for (idx, uid) in self
                        .community
                        .session
                        .ignored
                        .clone()
                        .into_iter()
                        .enumerate()
                    {
                        let name = self.community.display_name(&uid);
                        let u_btn = uid.clone();
                        content = content.child(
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
                                        .text_size(px(16.0 * scale))
                                        .text_color(ink(CRT_TEXT))
                                        .child(format!("{name} ({uid})")),
                                )
                                .child(
                                    div()
                                        .id(("ms-unblock", idx))
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .border_1()
                                        .border_color(ink_a(0xb4ffcd44))
                                        .text_size(px(14.5 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            s.set_matrix_user_blocked(u_btn.clone(), false, cx);
                                        }))
                                        .child(t_set("unblock")),
                                ),
                        );
                    }
                }
            }
            SettingsTab::Account => {
                content = content
                    .child(
                        div()
                            .text_size(px(17.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(t_set("matrix_account")),
                    )
                    .child(
                        div()
                            .text_size(px(15.5 * scale))
                            .text_color(ink(CRT_MUTED))
                            .child(t_set("disconnecting_ends_this_launcher_session_on_matrix_your_rooms_and_messages_stay_in_the_a")),
                    )
                    .child(
                        div().flex().child(
                            div()
                                .id("ms-disconnect")
                                .cursor_pointer()
                                .px(px(14.0))
                                .py(px(7.0))
                                .rounded(px(6.0))
                                .bg(ink(CRT_RED_LEAVE))
                                .text_size(px(16.0 * scale))
                                .text_color(ink(0xffffff))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.close_matrix_settings(cx);
                                    s.connection_operation(
                                        Service::Matrix,
                                        ConnAction::Disconnect,
                                        cx,
                                    );
                                }))
                                .child(t_set("disconnect")),
                        ),
                    );
            }
        }

        let scroll_handle = modal.scroll.scroll.clone();
        let scrollbar = crate::widgets::scrollbar::vertical_scrollbar(
            "matrix-settings-scroll",
            &modal.scroll,
            3.,
            |s, hover, _| {
                if let Some(m) = s.community.settings.settings_modal.as_mut() {
                    m.scroll.hover = hover;
                }
            },
            |s, y, _| {
                if let Some(m) = s.community.settings.settings_modal.as_mut() {
                    m.scroll.start_thumb_drag(y);
                }
            },
            self.preferences.reduce_motion,
            cx,
        );
        let recording = modal.recording_shortcut;

        Some(
            div()
                .id("matrix-settings-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(ink_a(0x00000090)).backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .p(px(24.0))
                .when_some(recording, |d, target| {
                    d.on_key_down(cx.listener(move |s, ev: &KeyDownEvent, _, cx| {
                        let key = ev.keystroke.key.as_str();
                        if key == "escape" {
                            if let Some(m) = &mut s.community.settings.settings_modal {
                                m.recording_shortcut = None;
                            }
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                        if matches!(
                            key,
                            "control" | "shift" | "alt" | "super" | "meta" | "capslock"
                        ) {
                            return;
                        }
                        let mut parts = Vec::new();
                        if ev.keystroke.modifiers.control {
                            parts.push("CTRL".to_string());
                        }
                        if ev.keystroke.modifiers.alt {
                            parts.push("ALT".to_string());
                        }
                        if ev.keystroke.modifiers.shift {
                            parts.push("SHIFT".to_string());
                        }
                        if ev.keystroke.modifiers.platform {
                            parts.push("LOGO".to_string());
                        }
                        parts.push(key.to_uppercase());
                        let combo = parts.join("+");
                        if let Err(err) = peligames_desktop::matrix::validate_shortcut(&combo) {
                            if let Some(m) = &mut s.community.settings.settings_modal {
                                m.shortcut_error = Some(err);
                            }
                        } else {
                            let mut next = s.preferences.clone();
                            if target == "microphone" {
                                next.matrix.shortcuts.microphone = combo;
                            } else {
                                next.matrix.shortcuts.deafen = combo;
                            }
                            let _ = s.services.save_preferences(&next);
                            s.preferences = next;
                            if let Some(m) = &mut s.community.settings.settings_modal {
                                m.recording_shortcut = None;
                                m.shortcut_error = None;
                            }
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                })
                .child(
                    div()
                        .id("matrix-settings-dialog")
                        .track_focus(&self.community.overlay_focus)
                        .debug_selector(|| "matrix-settings-dialog".into())
                        .w(px(760.0))
                        .max_w_full()
                        .h(px(540.0))
                        .max_h_full()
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
                                        .text_size(px(21.0 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .child(t_set("settings_2")),
                                )
                                .child(
                                    div()
                                        .id("matrix-settings-close")
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(2.0))
                                        .rounded(px(2.0))
                                        .text_color(ink(CRT_DANGER_TEXT))
                                        .hover(|h| h.bg(ink_a(0xff8f9c20)))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.close_matrix_settings(cx);
                                        }))
                                        .child(words("[x]".into())),
                                ),
                        )
                        .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                            if let Some(m) = s.community.settings.settings_modal.as_mut() {
                                if m.scroll.is_dragging() {
                                    m.scroll.drag_to(f32::from(e.position.y));
                                    cx.notify();
                                }
                            }
                        }))
                        .on_mouse_up(
                            MouseButton::Left,
                            cx.listener(|s, _, _, cx| {
                                if let Some(m) = s.community.settings.settings_modal.as_mut() {
                                    m.scroll.end_thumb_drag();
                                    cx.notify();
                                }
                            }),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .relative()
                                .flex()
                                .flex_col()
                                .child(tabs_nav)
                                .children(scrollbar)
                                .child(
                                    div()
                                        .id("matrix-settings-body")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .track_scroll(&scroll_handle)
                                        .p(px(14.0))
                                        .child(content),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
