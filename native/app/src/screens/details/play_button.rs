//! App.tsx modernActions, GameRunTimer and modern-launch-glow.
use super::*;
use crate::screens::library::play_state::PlayState;

impl Shell {
    pub(super) fn details_play_width(&self) -> f32 {
        (210. * self.preferences.scale).min(230.) * self.details_runtime.head_scale
    }
    pub(super) fn details_play_button(
        &self,
        game: &LibraryGame,
        mut state: PlayState,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let timer = self.game_elapsed(game.id());
        state.busy |= self
            .details_runtime
            .addon_panel
            .as_ref()
            .is_some_and(|p| p.panel.read(cx).busy());
        let PlayState { active, running, stopping, reserved, launchable, .. } = state;
        let actionable = state.actionable();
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
        let play_label = if reserved {
            "Base reservada".into()
        } else {
            state.label(&self.i18n)
        };
        let reduced = self.preferences.reduce_motion;
        let (scale, head) = (self.details_scale(), self.details_runtime.head_scale);
        let motion = &self.details_runtime.motion.play;
        let face = motion.face(game.id(), &state, 16. * head, self.motion_time(), reduced);
        let ink = face.ink;
        div()
            .id("details-play")
            .debug_selector(|| "details-play".into())
            .track_focus(&self.detail_control("details-play", cx))
            .tab_index(0)
            .relative()
            .w(px(self.details_play_width()))
            .max_w_full()
            .h(px(56. * head))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .child(face.frame)
            .text_color(ink)
            .text_size(px(18. * scale))
            .line_height(relative(1.5))
            .font_weight(FontWeight::EXTRA_BOLD)
            .when(!actionable && !stopping, |d| d.opacity(0.45))
            .when(actionable, |d| d.cursor_pointer())
            .children(face.light)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(10. * head))
                    .child(
                        icon(
                            cx,
                            if reserved && !running && !stopping {
                                "folder"
                            } else {
                                state.icon()
                            },
                        )
                        .size(px(20. * head))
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
                                .top(timer_baseline_shift(cx, scale))
                                .text_size(px(13. * scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(elapsed),
                        )
                    }),
            )
            .children(play_hint.map(crate::widgets::hint::anchor))
            .on_hover(cx.listener(move |s, over, _, cx| {
                s.details_runtime.motion.play.point(*over && actionable && !active);
                if *over && unavailable_hint.is_some() {
                    s.begin_hint(play_hint_id, false, cx);
                } else {
                    s.hints.leave(play_hint_id);
                }
                cx.notify();
            }))
            .on_click(cx.listener(move |s, _, w, cx| {
                if actionable {
                    s.details_runtime.motion.play.point(false);
                    s.details_action("play", w, cx);
                }
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                if actionable && ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.details_runtime.motion.play.point(false);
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
