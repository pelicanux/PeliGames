//! The button that starts the game, what takes its place when the game cannot start and what is
//! said under it.
use super::{
    FullScreen,
    game::{PLAY, Page},
    metrics::{BODY, Metrics, SECTION, TITLE},
    parts::RADIUS,
};
use crate::{
    screens::library::play_state::{Obstacle, PLAY_FILLS, PlayState},
    widgets::{
        icons::{icon_colored, loading_ring_colored},
        palette,
    },
};
use gpui::{prelude::*, *};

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
        let waiting = state.preparing() || state.stopping;
        let [play, loading, stop] = PLAY_FILLS;
        let ((top, bottom), ink) = if state.preparing() {
            (loading, rgb(0x251900))
        } else if state.active || state.stopping {
            (stop, rgb(0xffffff))
        } else {
            (play, rgb(0xffffff))
        };
        let face = div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(metrics.px(14.))
            .rounded(metrics.px(RADIUS))
            .bg(linear_gradient(
                120.,
                linear_color_stop(rgb(top), 0.),
                linear_color_stop(rgb(bottom), 1.),
            ))
            .when(!state.actionable() && !state.stopping, |d| d.opacity(0.45))
            .text_size(metrics.px(TITLE - 4.))
            .text_color(ink)
            .font_weight(FontWeight::EXTRA_BOLD)
            .child(if waiting {
                loading_ring_colored(ink, metrics.px(28.), page.reduced)
            } else {
                icon_colored(state.icon(), ink).size(metrics.px(28.)).into_any_element()
            })
            .child(
                div()
                    .debug_selector({
                        let selector = format!("full-screen-play-{}", state_name(&state));
                        move || selector
                    })
                    .child(page.label.clone()),
            )
            .children(page.elapsed.clone().map(|elapsed| {
                div()
                    .text_size(metrics.px(BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(elapsed)
            }));
        self.target(PLAY.into(), area, focused, RADIUS, face, metrics, cx)
            .into_any_element()
    }

    /// Takes the place of the play button: why the game does not start from here.
    pub(super) fn obstacle(
        &self,
        obstacle: Obstacle,
        origin: Point<Pixels>,
        width: Pixels,
        metrics: &Metrics,
        cx: &App,
    ) -> AnyElement {
        div()
            .debug_selector(|| "full-screen-obstacle".into())
            .absolute()
            .left(origin.x)
            .top(origin.y)
            .w(width)
            .h(metrics.px(super::game::PLAY_SIZE.1))
            .flex()
            .items_center()
            .text_size(metrics.px(SECTION))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().line_clamp(2).child(self.obstacle_text(obstacle, cx)))
            .into_any_element()
    }

    fn obstacle_text(&self, obstacle: Obstacle, cx: &App) -> String {
        let key = match obstacle {
            Obstacle::Reserved => "reserved",
            Obstacle::NotLaunchable => "not_launchable",
            Obstacle::SteamSetup => "steam_setup",
            Obstacle::Busy => "busy",
        };
        self.text(key, cx)
    }

    /// Under the buttons: why the last start failed or what the button is waiting for.
    pub(super) fn message(
        &self,
        page: &Page,
        left: Pixels,
        top: Pixels,
        width: Pixels,
        metrics: &Metrics,
        cx: &App,
    ) -> Option<Div> {
        let failure = page.failure.as_ref().filter(|_| !page.state.active);
        let busy = page.state.obstacle().filter(|obstacle| *obstacle == Obstacle::Busy);
        let (title, detail) = match failure {
            Some(failure) => (self.text("failed", cx), Some(failure.clone())),
            None => (self.obstacle_text(busy?, cx), None),
        };
        let light = palette(cx).light;
        let failed = detail.is_some();
        Some(
            div()
                .debug_selector(move || {
                    let kind = if failed { "failure" } else { "waiting" };
                    format!("full-screen-{kind}")
                })
                .absolute()
                .left(left)
                .top(top)
                .w(width)
                .text_size(metrics.px(BODY))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(failed, |d| {
                            d.text_color(rgb(if light { 0xb42318 } else { 0xf87171 }))
                        })
                        .child(title),
                )
                .children(detail.map(|detail| div().line_clamp(3).child(detail))),
        )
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
