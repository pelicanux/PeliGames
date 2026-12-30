//! The button that starts the game.
use super::{
    FullScreen,
    card_back::RADIUS,
    game::{PLAY, Page},
    metrics::{BODY, Metrics},
};
use crate::{
    screens::library::play_state::PlayState,
    widgets::icons::icon_colored,
};
use gpui::{prelude::*, *};

const TEXT: f32 = BODY + 2.;

impl FullScreen {
    pub(super) fn play_button(
        &self,
        page: &Page,
        area: Bounds<Pixels>,
        focused: bool,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = page.state;
        let corner = metrics.of(RADIUS);
        let motion = self.play.face(page.game.id(), &state, corner, page.clock, page.reduced);
        let ink = motion.ink;
        let face = div()
            .relative()
            .size_full()
            .when(!state.actionable() && !state.stopping, |d| d.opacity(0.45))
            .child(motion.frame)
            .children(motion.light)
            .child(
                div()
                    .relative()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(metrics.px(TEXT * 0.55))
                    .text_size(metrics.px(TEXT))
                    .text_color(ink)
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .child(icon_colored(state.icon(), ink).size(metrics.px(TEXT * 1.1)))
                    .child(
                        div()
                            .debug_selector({
                                let selector = format!("full-screen-play-{}", state_name(&state));
                                move || selector
                            })
                            .child(page.label.clone()),
                    ),
            );
        self.target(PLAY.into(), area, focused, RADIUS, face, metrics, cx).into_any_element()
    }
}

fn state_name(state: &PlayState) -> &'static str {
    if state.stopping {
        "stopping"
    } else if state.preparing() {
        "loading"
    } else if state.active {
        "running"
    } else {
        "ready"
    }
}
