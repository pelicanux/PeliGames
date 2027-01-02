//! Matrix screen sharing domain: state, stage video slot, share options popover,
//! fullscreen CRT overlay, and floating draggable StreamDock layer.
mod dock_drag;
pub mod state;
pub use dock_drag::DockDrag;
pub use state::*;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;

use super::crt::*;
use super::media::user_of_identity;
use crate::{state::Shell, widgets::icons::icon_colored};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::{ShareAudio, ShareQuality};

impl Shell {
    pub(super) fn matrix_stage_video_slot(
        &self,
        focused: &str,
        focused_name: &str,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let t_stage = |k| self.matrix_text("ui-matrix-call-stage", k);
        let is_local = focused == "local";

        let video_bounds_cell = self.community.sharing.video_viewport_bounds.clone();
        let video_box = div()
            .id("matrix-stage-video-viewport")
            .debug_selector(|| "matrix-stage-video-viewport".into())
            .relative()
            .flex_1()
            .min_h(px(200.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(ink_a(0xb4ffcd44))
            .bg(rgb(0x040709))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|s, ev: &ClickEvent, _, cx| {
                if ev.click_count() >= 2 {
                    s.community.sharing.call_fullscreen = true;
                    s.community.sharing.call_controls_last_wake = std::time::Instant::now();
                    cx.notify();
                }
            }))
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |bounds, _, _| {
                            video_bounds_cell.set(Some(bounds));
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(
                if let Some(frame_img) = &self.community.sharing.stage_image {
                    img(frame_img.clone())
                        .size_full()
                        .object_fit(if self.preferences.matrix.screen_fit == "fill" {
                            ObjectFit::Cover
                        } else {
                            ObjectFit::Contain
                        })
                        .into_any_element()
                } else {
                    div()
                        .font_family(code_lettering())
                        .text_size(px(14.0 * scale))
                        .text_color(rgb(CRT_MUTED))
                        .child(t_stage("loading_stream"))
                        .into_any_element()
                },
            );

        let bar = div()
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(6.0))
            .bg(ink(CRT_STATUS_BG))
            .border_1()
            .border_color(ink_a(0xb4ffcd33))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(1.0))
                            .rounded(px(4.0))
                            .bg(ink(CRT_RED_LIVE))
                            .text_color(ink(0xffffff))
                            .text_size(px(13.0 * scale))
                            .font_weight(FontWeight::BOLD)
                            .child(t_stage("live")),
                    )
                    .child(
                        div()
                            .text_size(px(16.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .child(focused_name.to_string()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .id("matrix-stage-fullscreen-btn")
                            .cursor_pointer()
                            .text_size(px(15.5 * scale))
                            .text_color(ink(CRT_MINT))
                            .hover(|h| h.text_color(ink(0xffffff)))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.community.sharing.call_fullscreen = true;
                                s.community.sharing.call_controls_last_wake =
                                    std::time::Instant::now();
                                cx.notify();
                            }))
                            .child(t_stage("full_screen")),
                    )
                    .child(
                        div()
                            .id("matrix-stage-minimize-btn")
                            .cursor_pointer()
                            .text_size(px(15.5 * scale))
                            .text_color(ink(CRT_MUTED))
                            .hover(|h| h.text_color(ink(CRT_MINT)))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.community.call.call_chat = true;
                                cx.notify();
                            }))
                            .child(t_stage("minimize")),
                    )
                    .child(
                        div()
                            .id("matrix-stage-stop-watch-btn")
                            .cursor_pointer()
                            .text_size(px(15.5 * scale))
                            .text_color(ink(CRT_DANGER_TEXT))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.watch_matrix_screen(None, cx);
                            }))
                            .child(if is_local {
                                t_stage("close_preview")
                            } else {
                                t_stage("stop_watching")
                            }),
                    ),
            );

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(bar)
            .child(video_box)
            .into_any_element()
    }

    pub(super) fn matrix_share_popover(
        &mut self,
        anchor_key: &'static str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale * letters();
        let t_share = |k| self.matrix_text("ui-matrix-share-button", k);
        let audio = self.community.sharing.share_audio.clone();
        let q = self.community.sharing.share_quality;

        let radio_row = |id: ElementId, chosen: bool, title: String, subtitle: Option<String>| {
            div()
                .id(id)
                .cursor_pointer()
                .w_full()
                .px(px(7.0))
                .py(px(3.5))
                .border_1()
                .border_color(if chosen {
                    ink(0x62d694)
                } else {
                    rgba(0x00000000)
                })
                .bg(if chosen {
                    ink(0x102a1f)
                } else {
                    rgba(0x00000000)
                })
                .hover(|h| h.bg(ink(0x123024)))
                .flex()
                .items_start()
                .gap(px(9.0))
                .child(
                    div()
                        .mt(px(4.0))
                        .size(px(14.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if chosen {
                            ink(0x62d694)
                        } else {
                            ink_a(0xb4ffcd44)
                        })
                        .bg(if chosen {
                            ink(0x62d694)
                        } else {
                            rgba(0x00000000)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .when(chosen, |d| {
                            d.relative().child(
                                div()
                                    .absolute()
                                    .left(px(3.5))
                                    .top(px(3.5))
                                    .size(px(5.0))
                                    .rounded_full()
                                    .bg(ink(0x0b1410)),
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
                                .text_size(px(17.0 * scale))
                                .text_color(ink(0xd6e8de))
                                .truncate()
                                .child(title),
                        )
                        .when_some(subtitle, |d, sub| {
                            d.child(
                                div()
                                    .text_size(px(14.5 * scale))
                                    .text_color(ink(0xa4b9ae))
                                    .child(sub),
                            )
                        }),
                )
        };

        let seg_btn = |id: &'static str, active: bool, label: String| {
            div()
                .id(id)
                .cursor_pointer()
                .flex_1()
                .py(px(4.0))
                .px(px(6.0))
                .border_1()
                .border_color(if active { ink(0x62d694) } else { ink(0x2d4a3c) })
                .bg(if active {
                    ink(0x62d694)
                } else {
                    rgba(0x00000000)
                })
                .hover(|h| {
                    if active {
                        h.bg(ink(0x86e8ae))
                    } else {
                        h.bg(ink(0x123024))
                    }
                })
                .text_center()
                .text_size(px(16.0 * scale))
                .font_weight(if active {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active { ink(0x071009) } else { ink(0xd6e8de) })
                .child(label)
        };

        let mut app_list = div()
            .id("matrix-share-apps-scroll")
            .max_h(px(136.0))
            .overflow_y_scroll()
            .ml(px(6.0))
            .pl(px(10.0))
            .pr(px(4.0))
            .border_l_1()
            .border_color(ink(0x2d4a3c))
            .flex()
            .flex_col()
            .gap(px(2.0));
        if self.community.sharing.audio_apps.is_empty() {
            app_list = app_list.child(
                div()
                    .py(px(3.0))
                    .text_size(px(14.5 * scale))
                    .text_color(ink(0xa4b9ae))
                    .child(t_share(
                        "no_application_playing_sound_now_open_the_game_and_press_refresh",
                    )),
            );
        } else {
            for (idx, app) in self
                .community
                .sharing
                .audio_apps
                .clone()
                .into_iter()
                .enumerate()
            {
                let active = matches!(&audio, ShareAudio::App { key: k } if k == &app.key);
                let key = app.key.clone();
                app_list = app_list.child(
                    radio_row(("matrix-share-app", idx).into(), active, app.name, None).on_click(
                        cx.listener(move |s, _, _, cx| {
                            s.community.sharing.share_audio = ShareAudio::App { key: key.clone() };
                            cx.notify();
                        }),
                    ),
                );
            }
        }

        let bitrate = match (q.height, q.fps) {
            (1080, 60) => "6",
            (1080, _) => "4,5",
            (720, 60) => "4",
            _ => "2,5",
        };
        let quality_hint = if q.auto {
            t_share(
                "sends_1080p_720p_and_360p_each_viewer_gets_what_their_connection_carries_adjusted_on_the",
            )
        } else {
            t_share("fixed_quality")
                .replace("{{height}}", &q.height.to_string())
                .replace("{{fps}}", &q.fps.to_string())
                .replace("{{bitrate}}", bitrate)
        };

        div()
            .id("matrix-share-popover")
            .occlude()
            .w(px(360.0))
            .p(px(10.0))
            .bg(ink(0x0b1410))
            .border_1()
            .border_color(ink(0x38644f))
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down_out(cx.listener(move |s, e: &MouseDownEvent, _, cx| {
                if !s.anchor_contains(anchor_key, e.position) {
                    s.community.sharing.close_share_popovers();
                    cx.notify();
                }
            }))
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(
                div()
                    .text_size(px(18.5 * scale))
                    .text_color(ink(0xd6e562))
                    .child(t_share("stream_sound")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        radio_row(
                            "matrix-share-audio-all".into(),
                            matches!(audio, ShareAudio::All),
                            t_share("all_pc_sound"),
                            Some(t_share("except_the_call_itself")),
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.community.sharing.share_audio = ShareAudio::All;
                            cx.notify();
                        })),
                    )
                    .child(
                        radio_row(
                            "matrix-share-audio-none".into(),
                            matches!(audio, ShareAudio::None),
                            t_share("no_sound"),
                            None,
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.community.sharing.share_audio = ShareAudio::None;
                            cx.notify();
                        })),
                    ),
            )
            .child(
                div()
                    .mt(px(2.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.0 * scale))
                            .text_color(ink(0x62d694))
                            .child(t_share("one_application_only")),
                    )
                    .child(
                        div()
                            .id("matrix-share-refresh-apps")
                            .cursor_pointer()
                            .px(px(7.0))
                            .py(px(2.0))
                            .border_1()
                            .border_color(ink(0x38644f))
                            .hover(|h| h.bg(ink(0x123024)))
                            .text_size(px(14.5 * scale))
                            .text_color(ink(0xd6e8de))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.refresh_matrix_audio_apps(cx);
                            }))
                            .child(if self.community.sharing.audio_apps_loading {
                                t_share("looking")
                            } else {
                                t_share("refresh")
                            }),
                    ),
            )
            .child(app_list)
            .child(
                div()
                    .mt(px(3.0))
                    .text_size(px(18.5 * scale))
                    .text_color(ink(0xd6e562))
                    .child(t_share("quality")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .child(
                        seg_btn("matrix-q-auto", q.auto, t_share("automatic")).on_click(
                            cx.listener(|s, _, _, cx| {
                                s.community.sharing.share_quality = ShareQuality {
                                    auto: true,
                                    height: 1080,
                                    fps: 30,
                                };
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        seg_btn("matrix-q-720", !q.auto && q.height == 720, "720p".into())
                            .on_click(cx.listener(|s, _, _, cx| {
                                let fps = s.community.sharing.share_quality.fps;
                                s.community.sharing.share_quality = ShareQuality {
                                    auto: false,
                                    height: 720,
                                    fps,
                                };
                                cx.notify();
                            })),
                    )
                    .child(
                        seg_btn("matrix-q-1080", !q.auto && q.height == 1080, "1080p".into())
                            .on_click(cx.listener(|s, _, _, cx| {
                                let fps = s.community.sharing.share_quality.fps;
                                s.community.sharing.share_quality = ShareQuality {
                                    auto: false,
                                    height: 1080,
                                    fps,
                                };
                                cx.notify();
                            })),
                    ),
            )
            .when(!q.auto, |d| {
                d.child(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(
                            seg_btn("matrix-q-fps-30", q.fps == 30, "30 fps".into()).on_click(
                                cx.listener(|s, _, _, cx| {
                                    s.community.sharing.share_quality.fps = 30;
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            seg_btn("matrix-q-fps-60", q.fps == 60, "60 fps".into()).on_click(
                                cx.listener(|s, _, _, cx| {
                                    s.community.sharing.share_quality.fps = 60;
                                    cx.notify();
                                }),
                            ),
                        ),
                )
            })
            .child(
                div()
                    .text_size(px(14.5 * scale))
                    .text_color(ink(0xa4b9ae))
                    .child(quality_hint),
            )
            .child(
                div()
                    .id("matrix-share-start-now")
                    .cursor_pointer()
                    .mt(px(3.0))
                    .w_full()
                    .py(px(3.0))
                    .border_1()
                    .border_color(ink(0x62d694))
                    .bg(ink(0x62d694))
                    .hover(|h| h.bg(ink(0x86e8ae)))
                    .text_center()
                    .text_size(px(17.5 * scale))
                    .font_weight(FontWeight::BOLD)
                    .text_color(ink(0x071009))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.start_or_stop_matrix_screen_share(cx);
                    }))
                    .child(t_share("choose_screen_and_share")),
            )
            .child(
                div()
                    .text_center()
                    .text_size(px(14.0 * scale))
                    .text_color(ink(0xa4b9ae))
                    .child(t_share(
                        "the_system_then_asks_which_screen_or_window_to_show",
                    )),
            )
            .into_any_element()
    }

    /// Fullscreen CRT overlay rendered over the Matrix terminal frame while `call_fullscreen` is true.
    pub(super) fn matrix_call_fullscreen_overlay(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale * letters();
        let t_stage = |k| self.matrix_text("ui-matrix-call-stage", k);
        let focused = self.community.sharing.watching.clone().unwrap_or_default();
        let fit = self.preferences.matrix.screen_fit.clone();
        let controls_visible = self.community.sharing.call_controls_hover
            || self
                .community
                .sharing
                .call_controls_last_wake
                .elapsed()
                .as_secs_f32()
                < 3.0;

        div()
            .id("matrix-call-fullscreen-overlay")
            .track_focus(&self.community.overlay_focus)
            .debug_selector(|| "matrix-call-fullscreen-overlay".into())
            .font_family(lettering())
            .occlude()
            .absolute()
            .inset_0()
            .bg(ink(0x030507))
            .flex()
            .flex_col()
            .on_mouse_move(cx.listener(|s, _, _, cx| {
                s.community.sharing.call_controls_last_wake = std::time::Instant::now();
                cx.notify();
            }))
            .child(
                div()
                    .id("matrix-fullscreen-video")
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(|s, ev: &ClickEvent, _, cx| {
                        if ev.click_count() >= 2 {
                            s.community.sharing.call_fullscreen = false;
                            cx.notify();
                        }
                    }))
                    .child(
                        if let Some(frame_img) = &self.community.sharing.stage_image {
                            img(frame_img.clone())
                                .size_full()
                                .object_fit(if fit == "fill" {
                                    ObjectFit::Cover
                                } else {
                                    ObjectFit::Contain
                                })
                                .into_any_element()
                        } else {
                            div()
                                .font_family(code_lettering())
                                .text_size(px(15.0 * scale))
                                .text_color(ink(CRT_MUTED))
                                .child(t_stage("loading_stream"))
                                .into_any_element()
                        },
                    ),
            )
            .when(controls_visible, |d| {
                d.child(
                    div()
                        .id("matrix-fullscreen-controls")
                        .absolute()
                        .bottom(px(22.0))
                        .left(px(28.0))
                        .right(px(28.0))
                        .px(px(14.0))
                        .py(px(8.0))
                        .rounded(px(8.0))
                        .bg(ink_a(0x080d11eb))
                        .border_1()
                        .border_color(ink_a(0xb4ffcd55))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .on_hover(cx.listener(|s, over, _, cx| {
                            s.community.sharing.call_controls_hover = *over;
                            s.community.sharing.call_controls_last_wake = std::time::Instant::now();
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .px(px(6.0))
                                        .py(px(2.0))
                                        .rounded(px(4.0))
                                        .bg(ink(CRT_RED_LIVE))
                                        .text_color(ink(0xffffff))
                                        .text_size(px(13.5 * scale))
                                        .font_weight(FontWeight::BOLD)
                                        .child(t_stage("live")),
                                )
                                .child(
                                    div()
                                        .text_size(px(17.0 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .child(if focused == "local" {
                                            t_stage("your_screen")
                                        } else {
                                            focused.clone()
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .id("matrix-full-fit-toggle")
                                        .cursor_pointer()
                                        .px(px(10.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .bg(ink(0x0e1d17))
                                        .border_1()
                                        .border_color(ink_a(0xb4ffcd55))
                                        .hover(|h| h.bg(ink(0x162d24)).border_color(ink(CRT_MINT)))
                                        .text_size(px(16.0 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            let mut next = s.preferences.clone();
                                            next.matrix.screen_fit =
                                                if next.matrix.screen_fit == "fill" {
                                                    "contain".into()
                                                } else {
                                                    "fill".into()
                                                };
                                            let _ = s.services.save_preferences(&next);
                                            s.preferences = next;
                                            cx.notify();
                                        }))
                                        .child(if fit == "fill" {
                                            t_stage("fill_the_frame")
                                        } else {
                                            t_stage("fit_the_entire_picture")
                                        }),
                                )
                                .child(
                                    div()
                                        .id("matrix-full-exit")
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .hover(|h| h.bg(ink_a(0xb4ffcd18)))
                                        .text_size(px(16.0 * scale))
                                        .text_color(ink(CRT_MINT))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.community.sharing.call_fullscreen = false;
                                            cx.notify();
                                        }))
                                        .child(t_stage("exit_full_screen_esc")),
                                )
                                .child(
                                    div()
                                        .id("matrix-full-stop-watch")
                                        .cursor_pointer()
                                        .px(px(8.0))
                                        .py(px(4.0))
                                        .rounded(px(5.0))
                                        .hover(|h| h.bg(ink_a(0xe05d6722)))
                                        .text_size(px(16.0 * scale))
                                        .text_color(ink(CRT_DANGER_TEXT))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.watch_matrix_screen(None, cx);
                                        }))
                                        .child(if focused == "local" {
                                            t_stage("close_preview")
                                        } else {
                                            t_stage("stop_watching")
                                        }),
                                ),
                        ),
                )
            })
            .into_any_element()
    }

    pub fn matrix_stream_dock_layer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.community.dock_visible(self.route) {
            return None;
        }
        self.poll_matrix_stage_frame(true, cx);

        let scale = self.preferences.scale * letters();
        let t_dock = |k| self.matrix_text("ui-matrix-stream-dock", k);
        let watched = self.community.sharing.watching.clone()?;
        let sharer_label = if watched == "local" {
            t_dock("your_screen")
        } else {
            let who = self.community.display_name(user_of_identity(&watched));
            t_dock("s_stream").replace("{{name}}", &who)
        };
        let voice_room = self.community.call.voice_room.clone();
        let dock_right = self.preferences.matrix.dock_right.max(dock_drag::MARGIN);
        let dock_bottom = self.preferences.matrix.dock_bottom.max(dock_drag::MARGIN);
        let bounds_cell = self.community.sharing.dock_bounds.clone();
        let stage_img = self.community.sharing.stage_image.clone();

        let dock = div()
            .id("matrix-stream-dock")
            .debug_selector(|| "matrix-stream-dock".into())
            .occlude()
            .cursor_grab()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, _, cx| s.hold_stream_dock(e.position, cx)),
            )
            .absolute()
            .right(px(dock_right))
            .bottom(px(dock_bottom))
            .w(px(320.0))
            .rounded(px(10.0))
            .overflow_hidden()
            .bg(ink(CRT_STAGE_BG))
            .border_1()
            .border_color(ink_a(0x62d69466))
            .shadow_lg()
            .font_family(lettering())
            .flex()
            .flex_col()
            .child(
                // Measure outer bounds silently for smooth clamping/drag feedback.
                div().absolute().inset_0().child(canvas(
                    move |bounds, _, _| {
                        bounds_cell.set(bounds);
                    },
                    |_, _, _, _| {},
                )),
            )
            .children(self.stream_dock_drag_listener(cx))
            .child(
                // Draggable header bar
                div()
                    .id("matrix-dock-drag-header")
                    .debug_selector(|| "matrix-dock-drag-header".into())
                    .h(px(30.0))
                    .px(px(8.0))
                    .bg(ink(0x0b1217))
                    .border_b_1()
                    .border_color(ink_a(0x24473b88))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.0))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .w(px(7.0))
                                    .h(px(7.0))
                                    .rounded_full()
                                    .bg(ink(CRT_RED_LIVE)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_size(px(13.0 * scale))
                                    .text_color(ink(CRT_MINT))
                                    .child(sharer_label),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .id("matrix-dock-stage")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(ink_a(0xb4ffcd14))
                                    .hover(|s| s.bg(ink_a(0xb4ffcd24)))
                                    .on_click(cx.listener({
                                        let vr = voice_room.clone();
                                        move |s, _, _, cx| {
                                            if let Some(r) = vr.as_deref() {
                                                s.community.select_room(r);
                                            }
                                            s.community.call.call_chat = false;
                                            s.open_matrix_chat(cx);
                                        }
                                    }))
                                    .child(
                                        icon_colored("matrix-dock-pop", ink(CRT_MINT))
                                            .size(px(12.0)),
                                    ),
                            )
                            .child(
                                div()
                                    .id("matrix-dock-fullscreen")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(ink_a(0xb4ffcd14))
                                    .hover(|s| s.bg(ink_a(0xb4ffcd24)))
                                    .on_click(cx.listener({
                                        let vr = voice_room.clone();
                                        move |s, _, _, cx| {
                                            if let Some(r) = vr.as_deref() {
                                                s.community.select_room(r);
                                            }
                                            s.community.call.call_chat = false;
                                            s.community.sharing.call_fullscreen = true;
                                            s.open_matrix_chat(cx);
                                        }
                                    }))
                                    .child(
                                        div()
                                            .text_size(px(11.0 * scale))
                                            .text_color(ink(CRT_MINT))
                                            .child("⛶"),
                                    ),
                            )
                            .child(
                                div()
                                    .id("matrix-dock-close")
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                    .cursor_pointer()
                                    .px(px(6.0))
                                    .py(px(2.0))
                                    .rounded(px(4.0))
                                    .bg(ink_a(0xb3343a44))
                                    .hover(|s| s.bg(ink_a(0xb3343a77)))
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        s.watch_matrix_screen(None, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_size(px(11.0 * scale))
                                            .text_color(ink(CRT_DANGER_TEXT))
                                            .child("✕"),
                                    ),
                            ),
                    ),
            )
            .child(
                div()
                    .id("matrix-dock-video")
                    .debug_selector(|| "matrix-dock-video".into())
                    .w_full()
                    .h(px(180.0))
                    .bg(rgb(0x040709))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if s.community.sharing.dock_moved {
                            return;
                        }
                        if let Some(r) = voice_room.as_deref() {
                            s.community.select_room(r);
                        }
                        s.community.call.call_chat = false;
                        s.open_matrix_chat(cx);
                    }))
                    .child(match stage_img {
                        Some(rendered) => img(rendered)
                            .size_full()
                            .object_fit(ObjectFit::Contain)
                            .into_any_element(),
                        None => div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(4.0))
                            .child(icon_colored("matrix-screen", rgb(CRT_SUBTLE)).size(px(22.0)))
                            .child(
                                div()
                                    .text_size(px(12.5 * scale))
                                    .text_color(ink(CRT_SUBTLE))
                                    .child(t_dock("live")),
                            )
                            .into_any_element(),
                    })
                    .child(
                        div()
                            .absolute()
                            .top(px(6.0))
                            .left(px(8.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(ink_a(0xd83c3ecc))
                            .font_family(code_lettering())
                            .text_size(px(9.5 * scale))
                            .font_weight(FontWeight::BOLD)
                            .text_color(ink(0xffffff))
                            .child(t_dock("live")),
                    ),
            )
            .into_any_element();

        Some(dock)
    }
}
