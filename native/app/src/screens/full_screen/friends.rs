//! What is under the title of the friends. The list is not made yet, and this says so.
use super::{
    FullScreen,
    metrics::{CONTROL, HEADER, Metrics},
    parts::Button,
};
use crate::widgets::{focus_nav::Target, palette};
use gpui::{prelude::*, *};

pub(super) const MATRIX: &str = "full-screen-friends-matrix";
const WIDTH: f32 = 300.;

pub(super) fn target(metrics: &Metrics) -> Target {
    let area = Bounds::new(
        point(px((metrics.width - metrics.of(WIDTH)) / 2.), px(metrics.height / 2. - metrics.of(HEADER))),
        size(metrics.px(WIDTH), metrics.px(CONTROL)),
    );
    Target { id: MATRIX.into(), group: "friends", area }
}

impl FullScreen {
    pub(super) fn friends(&self, metrics: &Metrics, cx: &mut Context<Self>) -> Div {
        let area = target(metrics).area;
        let button = Button {
            id: MATRIX,
            label: self.text("open_matrix", cx),
            icon: Some("matrix"),
            area,
            focused: !self.covered() && self.library.nav.is(MATRIX),
        };
        div()
            .debug_selector(|| "full-screen-friends".into())
            .absolute()
            .size_full()
            .child(
                div()
                    .absolute()
                    .w_full()
                    .top(area.top() - metrics.px(60.))
                    .text_center()
                    .text_color(rgb(palette(cx).muted))
                    .child(self.text("friends_soon", cx)),
            )
            .child(self.button(button, metrics, cx))
    }
}
