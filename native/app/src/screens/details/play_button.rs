//! App.tsx modernActions, GameRunTimer and modern-launch-glow.
use super::*;
use std::time::Instant;

const HOVER_SWEEP_SECONDS: f32 = 0.52;
const FILL_TRANSITION_SECONDS: f64 = 0.42;
const PLAY_EDGE: u32 = 0x29d5ad;
const LOADING_EDGE: u32 = 0xffdf6b;
const STOP_EDGE: u32 = 0xff5c5c;
const PLAY_FILLS: [(u32, u32); 3] = [
    (0x159b79, 0x087b67),
    (0xf7d04e, 0xd99f23),
    (0xe8475a, 0xa92438),
];

impl Shell {
    pub(super) fn details_play_button(
        &self,
        game: &LibraryGame,
        reserved: bool,
        launchable: bool,
        blocked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = self.library_execution.is_active(game.id());
        let running = self.library_execution.is_running(game.id());
        let stopping = self.library_execution.is_stopping(game.id());
        let timer = self.library_execution.formatted_elapsed(game.id());
        let blocked = blocked
            || self
                .details_runtime
                .addon_panel
                .as_ref()
                .is_some_and(|p| p.panel.read(cx).busy());
        let actionable = !stopping && (active || (!blocked && launchable));
        let play_hint_id = "details-play";
        let unavailable_hint = if reserved {
            Some("Base reservada: execute uma cópia overlay.")
        } else if !launchable {
            Some("Adicione ao PeliGames para iniciar por aqui.")
        } else {
            None
        };
        let play_hint =
            unavailable_hint.map(|label| self.hints.register(play_hint_id.into(), label.into()));
        let preparing = active && !running && !stopping;
        let play_label = if reserved {
            "Base reservada".into()
        } else if stopping {
            self.i18n.section("gameExecution", "stopping")
        } else if preparing {
            self.i18n.section("gameExecution", "loading")
        } else if active {
            self.i18n.section("gameExecution", "cancel")
        } else {
            self.i18n.modern("play")
        };
        let reduced = self.preferences.reduce_motion;
        let hover_sweep = if actionable && !active && !reduced {
            self.details_runtime
                .motion
                .play_hover_since
                .filter(|started| started.elapsed().as_secs_f32() < HOVER_SWEEP_SECONDS)
                .map(|started| play_hover_sweep(started))
        } else {
            None
        };
        let hover_amount = self.detail_selection_amount(
            "details-play-hover",
            actionable && !active && self.details_runtime.motion.play_hover_since.is_some(),
            0.18,
        );
        let zoom = if reduced { 0. } else { hover_amount };
        let stop_state = running || stopping;
        let loading_amount = self.detail_selection_amount(
            &format!("details-play-loading-{}", game.id()),
            preparing,
            FILL_TRANSITION_SECONDS,
        );
        let stop_amount = self.detail_selection_amount(
            &format!("details-play-running-{}", game.id()),
            stop_state,
            FILL_TRANSITION_SECONDS,
        );
        // Keep the red sweep independent from loading so stopping returns straight to green.
        let loading_amount = if !stop_state && stop_amount > 0. && !preparing {
            0.
        } else {
            loading_amount
        };
        let loading_weight = (loading_amount / (1. - stop_amount).max(f32::EPSILON)).min(1.);
        let [play_fill_colors, loading_fill_colors, stop_fill_colors] =
            PLAY_FILLS.map(|(top, bottom)| [rgb(top), rgb(bottom)]);
        let (left_fill, right_fill, left_fraction) = if stop_amount > 0. {
            let base = mix_fill(play_fill_colors, loading_fill_colors, loading_weight);
            (base, stop_fill_colors, 1. - stop_amount)
        } else {
            (loading_fill_colors, play_fill_colors, loading_amount)
        };
        let blend_state = |play, loading, stop| {
            let base = super::motion::mix(play, loading, loading_weight);
            super::motion::mix(base, stop, stop_amount)
        };
        let button_color = |play, loading, stop| blend_state(rgb(play), rgb(loading), rgb(stop));
        let edge = Hsla::from(button_color(PLAY_EDGE, LOADING_EDGE, STOP_EDGE));
        let arcade = self.details_runtime.motion.play_arcade.layer(
            preparing,
            running && !stopping,
            reduced,
            edge,
        );
        let ink = if loading_amount >= 0.45 {
            Hsla::from(rgb(0x251900))
        } else {
            white()
        };
        div()
            .id("details-play")
            .debug_selector(|| "details-play".into())
            .track_focus(&self.detail_control("details-play", cx))
            .tab_index(0)
            .relative()
            .w(px((210. * self.preferences.scale).min(230.)))
            .max_w_full()
            .h(px(56.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .left(px(-3.5 * zoom))
                    .right(px(-3.5 * zoom))
                    .top(px(-1. * zoom))
                    .bottom(px(-1. * zoom))
                    .rounded(px(16.))
                    .border_1()
                    .border_color(edge.blend(white().opacity(0.2 * hover_amount)))
                    .child(play_fill(left_fill, right_fill, left_fraction))
                    .shadow(vec![
                        BoxShadow {
                            color: blend_state(
                                rgba(0x0d997b35),
                                rgba(0xffdf6b57),
                                rgba(0xff5c5c59),
                            )
                            .into(),
                            offset: point(px(0.), px(8.)),
                            blur_radius: px(24.),
                            spread_radius: px(0.),
                        },
                        BoxShadow {
                            color: edge.opacity(0.46 * hover_amount),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(15.),
                            spread_radius: px(1.),
                        },
                    ]),
            )
            .text_color(ink)
            .text_size(px(18. * self.preferences.scale))
            .line_height(relative(1.5))
            .font_weight(FontWeight::EXTRA_BOLD)
            .when(!actionable && !stopping, |d| d.opacity(0.45))
            .when(actionable, |d| d.cursor_pointer())
            .children(hover_sweep)
            .children(arcade)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(10.))
                    .child(
                        icon(
                            cx,
                            if running || stopping {
                                "library-stop"
                            } else if reserved {
                                "folder"
                            } else if preparing {
                                "close"
                            } else {
                                "details-play"
                            },
                        )
                        .size(px(20.))
                        .text_color(ink),
                    )
                    .child(
                        div()
                            .id("details-play-label")
                            .debug_selector(|| "details-play-label".into())
                            .child(play_label),
                    )
                    .when_some(timer, |d, elapsed| {
                        d.child(
                            div()
                                .id("details-run-timer")
                                .debug_selector(|| "details-run-timer".into())
                                .font(timer_font())
                                .relative()
                                .top(timer_baseline_shift(cx, self.preferences.scale))
                                .text_size(px(13. * self.preferences.scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(elapsed),
                        )
                    }),
            )
            .children(play_hint.map(crate::widgets::hint::anchor))
            .on_hover(cx.listener(move |s, over, _, cx| {
                s.details_runtime.motion.play_hover_since =
                    (*over && actionable && !active).then(Instant::now);
                if *over && unavailable_hint.is_some() {
                    s.begin_hint(play_hint_id, false, cx);
                } else {
                    s.hints.leave(play_hint_id);
                }
                cx.notify();
            }))
            .on_click(cx.listener(move |s, _, w, cx| {
                if actionable {
                    s.details_runtime.motion.play_hover_since = None;
                    s.details_action("play", w, cx);
                }
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                if actionable && ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.details_runtime.motion.play_hover_since = None;
                    s.details_action("play", w, cx);
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }
}

fn timer_font() -> Font {
    Font {
        features: FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])),
        weight: FontWeight::SEMIBOLD,
        ..font(crate::widgets::typography::BODY)
    }
}
// Centered line boxes of different font sizes do not share a text baseline.
// Resolve the actual font metrics instead of applying a fixed pixel nudge.
fn timer_baseline_shift(cx: &App, scale: f32) -> Pixels {
    let mut label = font(crate::widgets::typography::BODY);
    label.weight = FontWeight::EXTRA_BOLD;
    let text = cx.text_system();
    let label_size = px(18. * scale);
    let timer_size = px(13. * scale);
    let label_height = label_size * 1.5;
    let timer_height = timer_size * 1.5;
    let label_baseline = text.baseline_offset(text.resolve_font(&label), label_size, label_height);
    let timer_baseline =
        text.baseline_offset(text.resolve_font(&timer_font()), timer_size, timer_height);
    (label_baseline - label_height * 0.5) - (timer_baseline - timer_height * 0.5)
}

fn mix_fill(left: [Rgba; 2], right: [Rgba; 2], amount: f32) -> [Rgba; 2] {
    [
        super::motion::mix(left[0], right[0], amount),
        super::motion::mix(left[1], right[1], amount),
    ]
}

fn play_fill(
    left_color: [Rgba; 2],
    right_color: [Rgba; 2],
    left_fraction: f32,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let draw = |window: &mut Window, amount| {
                let [top, bottom] = mix_fill(left_color, right_color, amount);
                window.paint_quad(
                    fill(
                        bounds,
                        linear_gradient(
                            120.,
                            linear_color_stop(top, 0.),
                            linear_color_stop(bottom, 1.),
                        ),
                    )
                    .corner_radii(px(15.)),
                );
            };
            if left_fraction == 0. || left_fraction == 1. {
                draw(window, 1. - left_fraction);
                return;
            }

            let feather = px(12.);
            let front =
                bounds.left() - feather + (bounds.size.width + feather * 2.) * left_fraction;
            let band = |start: Pixels, end: Pixels| {
                Bounds::from_corners(
                    point(start.max(bounds.left()).min(bounds.right()), bounds.top()),
                    point(end.max(bounds.left()).min(bounds.right()), bounds.bottom()),
                )
            };
            let mut draw_band = |bounds: Bounds<Pixels>, t| {
                if bounds.size.width > px(0.) {
                    window.with_content_mask(Some(ContentMask { bounds }), |window| {
                        draw(window, t);
                    });
                }
            };
            draw_band(band(bounds.left(), front - feather), 0.);
            let steps = 6;
            let step_width = feather * 2. / steps as f32;
            for step in 0..steps {
                let left = front - feather + step_width * step as f32;
                let amount = (step as f32 + 0.5) / steps as f32;
                let eased = amount * amount * (3. - 2. * amount);
                draw_band(band(left, left + step_width), eased);
            }
            draw_band(band(front + feather, bounds.right()), 1.);
        },
    )
    .absolute()
    .inset_0()
}

fn play_hover_sweep(started: Instant) -> AnyElement {
    let light = white().blend(Hsla::from(rgb(PLAY_EDGE)).opacity(0.28));
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let progress = (started.elapsed().as_secs_f32() / HOVER_SWEEP_SECONDS).min(1.);
            if progress < 1. {
                paint_play_sweep(window, bounds, light, progress, -0.18, 0.34);
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

fn paint_play_sweep(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    color: Hsla,
    progress: f32,
    start: f32,
    strength: f32,
) {
    let position = start + (1.18 - start) * progress;
    let center = bounds.left() + bounds.size.width * position;
    let top = bounds.top() + px(3.);
    let bottom = bounds.bottom() - px(3.);
    let slope = px(20.);
    let half_width = px(27.);
    let clear = color.opacity(0.);
    let light = color.opacity(strength * (progress * std::f32::consts::PI).sin());
    let clip = Bounds::from_corners(
        point(bounds.left() + px(9.), top),
        point(bounds.right() - px(9.), bottom),
    );

    window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
        for (left, right, from, to) in [
            (center - half_width, center, clear, light),
            (center, center + half_width, light, clear),
        ] {
            let mut strip = PathBuilder::fill();
            strip.move_to(point(left + slope, top));
            strip.line_to(point(right + slope, top));
            strip.line_to(point(right - slope, bottom));
            strip.line_to(point(left - slope, bottom));
            strip.close();
            if let Ok(strip) = strip.build() {
                window.paint_path(
                    strip,
                    linear_gradient(
                        128.,
                        linear_color_stop(from, 0.19),
                        linear_color_stop(to, 0.81),
                    ),
                );
            }
        }
    });
}

#[cfg(test)]
mod tests {
    #[gpui::test]
    fn playing_another_game_while_one_is_starting_is_refused_with_a_notice(
        cx: &mut gpui::TestAppContext,
    ) {
        use crate::state::Shell;
        let (root, host) = super::super::tests::fixture("play-busy");
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            s.library_execution.pending_path = Some("fixture/downloading".into());
            let game = s.games[0].clone();
            s.start_or_stop_game(&game, cx);
            assert_eq!(
                s.library_execution.pending_path.as_deref(),
                Some("fixture/downloading"),
                "the first start keeps going"
            );
            assert!(s.library_execution.cancelling_path.is_none());
            let notice = s.chrome_ui.toasts.first().expect("the refusal is visible");
            assert_eq!(notice.target, "error");
            assert_eq!(notice.source.as_deref(), Some(game.info.name.as_str()));
            assert_eq!(notice.message.as_deref(), Some(peligames_desktop::execution::BUSY));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui::test]
    fn play_preparation_and_running_timer_match_original_states(cx: &mut gpui::TestAppContext) {
        use crate::{navigation::Route, state::Shell};
        use gpui::{px, size};
        use std::time::{Duration, Instant};
        let (root, host) = super::super::tests::fixture("play-states");
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
        cx.simulate_resize(size(px(1200.), px(1000.)));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            s.preferences.reduce_motion = true;
            s.route = Route::Game(0);
            cx.notify();
        });
        cx.run_until_parked();
        let idle = cx.debug_bounds("details-play").unwrap();
        assert!(cx.debug_bounds("details-run-timer").is_none());
        assert!(cx.debug_bounds("details-preparation-arcade").is_none());
        view.update(cx, |s, cx| {
            s.library_execution.pending_path = Some(s.games[0].id().into());
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("details-play").unwrap().size, idle.size);
        assert!(
            cx.debug_bounds("details-run-timer").is_none(),
            "preparation must not start the clock"
        );
        assert!(
            cx.debug_bounds("details-preparation-arcade").is_none(),
            "reduced motion disables arcade flight"
        );
        view.update(cx, |s, cx| {
            let game = s.games[0].clone();
            s.start_or_stop_game(&game, cx);
            assert_eq!(
                s.library_execution.cancelling_path.as_deref(),
                Some(game.id()),
                "Stop must be remembered while the start has no runtime id"
            );
            assert!(
                s.library_execution.statuses.is_empty(),
                "no duplicate launch"
            );
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-run-timer").is_none());

        view.update(cx, |s, cx| {
            let path = s.games[0].id().to_owned();
            s.library_execution.pending_path = None;
            s.library_execution.cancelling_path = None;
            s.library_execution.statuses = vec![peligames_desktop::execution::ExecutionStatus {
                id: "play-fixture".into(),
                path: path.clone(),
                state: "running".into(),
                log: String::new(),
                error: None,
            }];
            s.library_execution
                .started_at
                .insert(path, Instant::now() - Duration::from_secs(65));
            cx.notify();
        });
        cx.run_until_parked();
        let timer = cx.debug_bounds("details-run-timer").unwrap();
        assert!(
            timer.size.height <= px(22.),
            "timer is text, not a padded badge: {timer:?}"
        );
        assert_running_text_baselines(cx);
        for scale in [0.8, 1.25] {
            view.update(cx, |s, cx| {
                s.preferences.scale = scale;
                cx.notify();
            });
            cx.run_until_parked();
            assert_running_text_baselines(cx);
        }
        cx.update(|_, cx| {
            let s = view.read(cx);
            assert_eq!(
                s.library_execution
                    .formatted_elapsed(s.games[0].id())
                    .as_deref(),
                Some("01:05")
            );
            assert_eq!(s.i18n.section("gameExecution", "cancel"), "Parar");
        });
        view.update(cx, |s, cx| {
            s.library_execution.statuses[0].state = "stopping".into();
            s.preferences.scale = 1.;
            cx.notify();
        });
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-run-timer").is_none());
        assert!(cx.debug_bounds("details-preparation-arcade").is_none());
        let _ = std::fs::remove_dir_all(root);
    }
    fn assert_running_text_baselines(cx: &mut gpui::VisualTestContext) {
        use gpui::{FontWeight, font, px};
        let timer = cx.debug_bounds("details-run-timer").unwrap();
        let label = cx.debug_bounds("details-play-label").unwrap();
        cx.update(|_, cx| {
            let text = cx.text_system();
            let mut label_font = font(crate::widgets::typography::BODY);
            label_font.weight = FontWeight::EXTRA_BOLD;
            // Each line box has an explicitly inherited 1.5 line height.
            let label_baseline = label.top() + text.baseline_offset(
                text.resolve_font(&label_font), label.size.height / 1.5, label.size.height);
            let timer_baseline = timer.top() + text.baseline_offset(
                text.resolve_font(&super::timer_font()), timer.size.height / 1.5, timer.size.height);
            assert!((label_baseline-timer_baseline).abs() < px(1.),
                "Parar and timer must share a glyph baseline: {label_baseline:?} / {timer_baseline:?}");
        });
    }
}
