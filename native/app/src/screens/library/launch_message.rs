//! What is said under a cover that arrived in the middle of the window: the game that starts, the
//! time left and the button to give up.
use super::{cover_launch::LaunchTeleport, launch_effect::rgba_with_alpha};
use crate::{
    state::Shell,
    widgets::{palette, theme::mix_rgb},
};
use gpui::{prelude::*, *};

/// The space the flight has in the window and how big everything is in it.
#[derive(Clone, Copy)]
pub(crate) struct Stage {
    /// What is left uncovered at each end.
    pub top: f32,
    pub bottom: f32,
    pub zoom: f32,
    /// The scale of the texts.
    pub text: f32,
}

impl Stage {
    /// The window, under its title bar.
    pub fn window(text: f32) -> Self {
        Self { top: 50., bottom: 0., zoom: 1., text }
    }
}

impl Shell {
    pub(super) fn launch_message(
        &self,
        tp: &LaunchTeleport,
        stage: &Stage,
        [message_top, cancel_top]: [f32; 2],
        cx: &mut Context<Self>,
    ) -> [AnyElement; 2] {
        let accent = palette(cx).accent;
        let accent_light = mix_rgb(accent, 0xffffff, 0.48);
        let reduced = self.preferences.reduce_motion;
        let (zoom, scale) = (stage.zoom, stage.text);
        let unit = move |size: f32| px(size * zoom);
        let elapsed = tp.started_at.elapsed().as_secs_f32();
        let countdown_progress = (elapsed / tp.delay.as_secs_f32().max(0.001)).clamp(0.0, 1.0);
        let starting_text = self.i18n.section("ui-cover-launch-teleport", "starting_game");
        let cancel_text = self.i18n.section("ui-cover-launch-teleport", "cancel");
        let game_name = tp.game.info.name.clone();
        let message = div()
            .id("cover-launch-message")
            .debug_selector(|| "cover-launch-message".into())
            .absolute()
            .top(px((message_top - stage.top).max(8.0)))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(14.))
                    .max_w(unit(440.))
                    .min_w(unit(280.))
                    .pl(unit(12.))
                    .pr(unit(18.))
                    .py(unit(12.))
                    .rounded(unit(18.))
                    .border_1()
                    .border_color(rgba(0xffffff1a))
                    .bg(rgba(0x12131cd1))
                    .shadow(vec![BoxShadow {
                        color: rgba(0x00000073).into(),
                        offset: point(unit(0.), unit(14.)),
                        blur_radius: unit(24.),
                        spread_radius: unit(0.),
                    }])
                    .child({
                        let pulse = if reduced {
                            1.0
                        } else {
                            0.5 - 0.5 * (elapsed * std::f32::consts::TAU / 1.8).cos()
                        };
                        let logo_opacity = 0.75 + 0.25 * pulse;
                        let orbit_start = if reduced {
                            -std::f32::consts::FRAC_PI_2
                        } else {
                            -std::f32::consts::FRAC_PI_2 + (elapsed / 1.4) * std::f32::consts::TAU
                        };
                        div()
                            .size(unit(46.))
                            .flex_shrink_0()
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded_full()
                                    .border_2()
                                    .border_color(Hsla::from(rgb(accent)).opacity(0.14)),
                            )
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, _, window, _| {
                                        let c = bounds.center();
                                        let cx = f32::from(c.x);
                                        let cy = f32::from(c.y);
                                        let r = (f32::from(bounds.size.width)
                                            .min(f32::from(bounds.size.height))
                                            * 0.5
                                            - 1.0)
                                            .max(4.0);
                                        const DOTS: usize = 36;
                                        let dot_r = 1.1;
                                        for i in 0..DOTS {
                                            let frac = i as f32 / (DOTS - 1) as f32;
                                            let a = orbit_start + frac * std::f32::consts::PI;
                                            let px_c = cx + a.cos() * r;
                                            let py_c = cy + a.sin() * r;
                                            let tail = 0.22 + 0.78 * frac;
                                            window.paint_quad(
                                                fill(
                                                    Bounds {
                                                        origin: point(
                                                            px(px_c - dot_r),
                                                            px(py_c - dot_r),
                                                        ),
                                                        size: size(
                                                            px(dot_r * 2.0),
                                                            px(dot_r * 2.0),
                                                        ),
                                                    },
                                                    rgba_with_alpha(accent, tail),
                                                )
                                                .corner_radii(px(dot_r)),
                                            );
                                        }
                                    },
                                )
                                .absolute()
                                .inset_0(),
                            )
                            .child(
                                div()
                                    .opacity(logo_opacity)
                                    .child(crate::widgets::brand::logo(30. * zoom)),
                            )
                    })
                    .child(
                        div()
                            .min_w(unit(200.))
                            .flex()
                            .flex_col()
                            .gap(unit(3.))
                            .child(
                                div()
                                    .text_size(px(16. * scale))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xedf0fd))
                                    .child(starting_text),
                            )
                            .child(
                                div()
                                    .text_ellipsis()
                                    .text_size(px(13. * scale))
                                    .text_color(rgb(accent_light))
                                    .child(game_name),
                            )
                            .child(
                                div()
                                    .mt(unit(5.))
                                    .w_full()
                                    .h(unit(4.))
                                    .rounded_full()
                                    .bg(rgba(0xffffff1a))
                                    .overflow_hidden()
                                    .child(
                                        div()
                                            .h_full()
                                            .w(relative(countdown_progress))
                                            .rounded_full()
                                            .bg(linear_gradient(
                                                90.0,
                                                linear_color_stop(
                                                    rgba_with_alpha(accent, 0.72),
                                                    0.0,
                                                ),
                                                linear_color_stop(
                                                    rgb(mix_rgb(accent, 0xffffff, 0.35)),
                                                    1.0,
                                                ),
                                            )),
                                    ),
                            ),
                    ),
            );
        let cancel = div()
            .absolute()
            .top(px((cancel_top - stage.top).max(80.0)))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id("cover-launch-cancel")
                    .debug_selector(|| "cover-launch-cancel".into())
                    .track_focus(&tp.cancel_focus)
                    .focusable()
                    .px(unit(26.))
                    .py(unit(9.))
                    .rounded_full()
                    .border_1()
                    .border_color(rgba(0xffffff24))
                    .bg(rgba(0xffffff0f))
                    .text_size(px(13. * scale))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(0xedf0fd))
                    .cursor_pointer()
                    .hover(|s| s.bg(rgba(0xef444429)).border_color(rgba(0xef44448c)))
                    .child(cancel_text)
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.cancel_launch_teleport(cx);
                        cx.stop_propagation();
                    }))
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                        if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                            s.cancel_launch_teleport(cx);
                            cx.stop_propagation();
                        }
                    })),
            );
        [message.into_any_element(), cancel.into_any_element()]
    }
}
