//! The options of the mode, a layer over the current screen.
use super::{
    FullScreen,
    metrics::{CONTROL, Metrics, TITLE},
    parts::{Button, RADIUS},
};
use crate::widgets::{focus_nav::Target, palette};
use gpui::{prelude::*, *};

pub(super) const TO_WINDOW: &str = "full-screen-to-window";
pub(super) const SOUNDS: &str = "full-screen-sounds";
const WIDTH: f32 = 520.;
const PADDING: f32 = 32.;
const HEADING: f32 = 60.;
const GAP: f32 = 14.;

impl FullScreen {
    pub(super) fn options_layer(
        &mut self,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let nav = self.options.as_mut()?;
        let area = |row: f32| {
            Bounds::new(
                point(metrics.px(PADDING), metrics.px(PADDING + HEADING + row * (CONTROL + GAP))),
                size(metrics.px(WIDTH - 2. * PADDING), metrics.px(CONTROL)),
            )
        };
        let rows = [(TO_WINDOW, area(0.)), (SOUNDS, area(1.))];
        let target = |(id, area): (&'static str, _)| Target { id: id.into(), group: "options", area };
        nav.sync(rows.map(target).to_vec());
        let [window_focused, sounds_focused] = rows.map(|(id, _)| nav.is(id));
        let window = Button {
            id: TO_WINDOW,
            label: self.text("to_window", cx),
            icon: Some("maximize"),
            area: rows[0].1,
            focused: window_focused,
        };
        let window = self.button(window, metrics, cx);
        let sounds = self.switch_row("sounds", self.sounds, metrics, cx);
        let sounds =
            self.target(SOUNDS.into(), rows[1].1, sounds_focused, RADIUS, sounds, metrics, cx);
        let colors = palette(cx);
        let panel = div()
            .debug_selector(|| "full-screen-options".into())
            .relative()
            .w(metrics.px(WIDTH))
            .h(rows[1].1.bottom() + metrics.px(PADDING))
            .rounded(metrics.px(24.))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.background))
            .child(
                div()
                    .absolute()
                    .top(metrics.px(PADDING - 8.))
                    .left(metrics.px(PADDING))
                    .text_size(metrics.px(TITLE))
                    .font_weight(FontWeight::BOLD)
                    .child(self.text("options", cx)),
            )
            .child(window)
            .child(sounds);
        Some(
            div()
                .id("full-screen-options-veil")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .bottom(metrics.px(super::metrics::HINTS))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000a6))
                .child(panel)
                .into_any_element(),
        )
    }

    /// An option that is on or off, said in words and drawn.
    fn switch_row(&self, label: &str, on: bool, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let state = if on { "on" } else { "off" };
        let track = if on { rgb(colors.accent) } else { rgb(colors.border) };
        div()
            .size_full()
            .px(metrics.px(20.))
            .flex()
            .items_center()
            .gap(metrics.px(14.))
            .rounded(metrics.px(RADIUS))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().flex_1().min_w_0().truncate().child(self.text(label, cx)))
            .child(
                div()
                    .debug_selector(move || format!("full-screen-switch-{state}"))
                    .text_color(rgb(colors.muted))
                    .child(self.text(state, cx)),
            )
            .child(
                div()
                    .w(metrics.px(48.))
                    .h(metrics.px(28.))
                    .p(metrics.px(4.))
                    .flex()
                    .when(on, |d| d.justify_end())
                    .rounded_full()
                    .bg(track)
                    .child(div().size(metrics.px(20.)).rounded_full().bg(white())),
            )
    }
}
