//! The options of the mode, a layer over the current screen.
use super::{
    FullScreen,
    metrics::{CONTROL, Metrics, TITLE},
    parts::Button,
};
use crate::widgets::{focus_nav::Target, palette};
use gpui::{prelude::*, *};

pub(super) const TO_WINDOW: &str = "full-screen-to-window";
const WIDTH: f32 = 460.;
const PADDING: f32 = 32.;
const HEADING: f32 = 60.;

impl FullScreen {
    pub(super) fn options_layer(
        &mut self,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let nav = self.options.as_mut()?;
        let area = Bounds::new(
            point(metrics.px(PADDING), metrics.px(PADDING + HEADING)),
            size(metrics.px(WIDTH - 2. * PADDING), metrics.px(CONTROL)),
        );
        nav.sync(vec![Target {
            id: TO_WINDOW.into(),
            group: "options",
            area,
        }]);
        let button = Button {
            id: TO_WINDOW,
            label: self.text("to_window", cx),
            icon: Some("maximize"),
            area,
            focused: true,
        };
        let colors = palette(cx);
        let panel = div()
            .debug_selector(|| "full-screen-options".into())
            .relative()
            .w(metrics.px(WIDTH))
            .h(area.bottom() + metrics.px(PADDING))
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
            .child(self.button(button, metrics, cx));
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
}
