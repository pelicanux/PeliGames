//! The first row under the top: what is being shown, the search and, over all the games, the
//! filter. It scrolls with the games.
use super::{
    FullScreen, filter,
    metrics::{MARGIN, Metrics, SMALL, TITLE},
    parts::RADIUS,
};
use crate::widgets::{focus_nav::Target, icons::icon_colored, palette};
use gpui::{prelude::*, *};
use peligames_desktop::full_screen::Title;

pub(super) const SEARCH: &str = "full-screen-search";
pub(super) const FILTER: &str = "full-screen-filter";
const HEIGHT: f32 = 44.;
/// Room for the ring, which the scroll would cut.
pub(super) const TOP: f32 = 8.;

fn areas(filter: bool, metrics: &Metrics) -> (Bounds<Pixels>, Option<Bounds<Pixels>>) {
    let place = |right: f32, width: f32| {
        Bounds::new(
            point(px(metrics.width - metrics.of(MARGIN + right + width)), metrics.px(TOP)),
            size(metrics.px(width), metrics.px(HEIGHT)),
        )
    };
    let button = filter.then(|| place(0., 190.));
    (place(if filter { 204. } else { 0. }, 300.), button)
}

pub(super) fn targets(title: &Title, metrics: &Metrics) -> Vec<Target> {
    let (search, button) = areas(*title == Title::Games, metrics);
    let target = |id: &'static str, area| Target { id: id.into(), group: "tools", area };
    std::iter::once(target(SEARCH, search))
        .chain(button.map(|area| target(FILTER, area)))
        .collect()
}

impl FullScreen {
    pub(super) fn tools(
        &self,
        name: String,
        count: usize,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Div {
        let colors = palette(cx);
        let title = div()
            .absolute()
            .left(metrics.px(MARGIN))
            .top(metrics.px(TOP))
            .h(metrics.px(HEIGHT))
            .flex()
            .items_center()
            .gap(metrics.px(12.))
            .text_size(metrics.px(TITLE))
            .font_weight(FontWeight::BOLD)
            .child(name)
            .child(
                div()
                    .debug_selector(|| "full-screen-count".into())
                    .text_color(rgb(colors.muted))
                    .child(count.to_string()),
            );
        let row = div().absolute().top_0().left_0().w_full().child(title);
        let (search, button) = areas(self.library.title == Title::Games, metrics);
        let focused = |id| !self.covered() && self.library.nav.is(id);
        let field = self.search_field(focused(SEARCH), metrics, cx);
        let field =
            self.target(SEARCH.into(), search, focused(SEARCH), RADIUS, field, metrics, cx);
        let button = button.map(|area| {
            let on = self.library.filter != filter::ALL;
            let ink = if on { rgb(colors.accent) } else { rgb(colors.text) };
            let face = plate(on, metrics, cx)
                .justify_center()
                .child(icon_colored("toolbar-filter", ink).size(metrics.px(18.)))
                .child(div().min_w_0().truncate().child(self.filter_label(cx)));
            self.target(FILTER.into(), area, focused(FILTER), RADIUS, face, metrics, cx)
        });
        row.child(field).children(button)
    }
}

/// The face of a control of the row.
pub(super) fn plate(on: bool, metrics: &Metrics, cx: &App) -> Div {
    let colors = palette(cx);
    div()
        .size_full()
        .px(metrics.px(16.))
        .flex()
        .items_center()
        .gap(metrics.px(10.))
        .rounded(metrics.px(RADIUS))
        .border_1()
        .border_color(rgb(if on { colors.accent } else { colors.border }))
        .bg(rgb(colors.surface))
        .text_size(metrics.px(SMALL + 1.))
        .font_weight(FontWeight::SEMIBOLD)
}
