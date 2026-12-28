//! The passing notices of the launcher, readable from a distance.
use super::metrics::{BODY, HEADER, MARGIN, Metrics};
use crate::{screens::chrome::StandingNotice, widgets::palette};
use gpui::{prelude::*, *};

pub(super) struct Notice(StandingNotice);

impl From<StandingNotice> for Notice {
    fn from(notice: StandingNotice) -> Self {
        Self(notice)
    }
}

impl Notice {
    pub fn element(&self, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let edge = if self.0.error {
            rgb(0xef4444)
        } else {
            rgb(colors.accent)
        };
        div()
            .debug_selector(|| "full-screen-notice".into())
            .absolute()
            .top(metrics.px(HEADER))
            .right(metrics.px(MARGIN))
            .w(metrics.px(460.))
            .p(metrics.px(20.))
            .rounded(metrics.px(16.))
            .border_1()
            .border_color(edge)
            .bg(rgb(colors.surface))
            .child(
                div()
                    .text_size(metrics.px(BODY + 1.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.0.title.clone()),
            )
            .child(
                div()
                    .mt(metrics.px(4.))
                    .text_size(metrics.px(BODY))
                    .line_clamp(6)
                    .child(self.0.message.clone()),
            )
    }
}
