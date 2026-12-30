//! A choice that shows what it is with a picture of it, two in a row in the panel.
use super::{
    FullScreen,
    metrics::{Metrics, SMALL},
    parts::RADIUS,
    side::LINE,
};
use crate::widgets::{icons::icon_colored, palette};
use gpui::{prelude::*, *};

/// How high a row of them is, in the measures of the panel.
pub(super) const HEIGHT: f32 = 124.;
const NAME: f32 = 34.;
const SPACE: f32 = 8.;

/// The room for a picture in a row of two.
pub(super) fn picture_size(metrics: &Metrics) -> Size<Pixels> {
    size(metrics.px((LINE - SPACE) / 2.), metrics.px(HEIGHT - NAME))
}

pub(super) struct Tile {
    pub id: SharedString,
    /// Fills its parent, which cuts it.
    pub picture: AnyElement,
    pub label: String,
    pub chosen: bool,
    pub locked: bool,
}

/// The place of each of `count` tiles in a line. One alone takes it all.
pub(super) fn areas(line: Bounds<Pixels>, count: usize) -> impl Iterator<Item = Bounds<Pixels>> {
    let space = line.size.height * (SPACE / HEIGHT);
    let width = (line.size.width - space * (count as f32 - 1.)) / count.max(1) as f32;
    (0..count).map(move |index| {
        let left = line.left() + (width + space) * index as f32;
        Bounds::new(point(left, line.top()), size(width, line.size.height))
    })
}

impl FullScreen {
    pub(super) fn tile(
        &self,
        tile: Tile,
        area: Bounds<Pixels>,
        focused: bool,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Tile { id, picture, label, chosen, locked } = tile;
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let badge = |ground: Hsla, icon: Svg| {
            div()
                .absolute()
                .top(metrics.px(8.))
                .right(metrics.px(8.))
                .size(metrics.px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(ground)
                .child(icon.size(metrics.px(15.)))
        };
        let badge = if chosen {
            Some(badge(accent, icon_colored("interface-check", rgb(colors.background))))
        } else {
            locked.then(|| badge(rgba(0x000000a0).into(), icon_colored("interface-lock", white())))
        };
        let face = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .rounded(metrics.px(RADIUS))
            .clip_corners()
            .border(metrics.px(if chosen { 2. } else { 1. }))
            .border_color(if chosen { accent } else { rgb(colors.border).into() })
            .bg(rgb(colors.surface))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(picture)
                    .when(locked, |d| d.child(div().absolute().inset_0().bg(rgba(0x00000066)))),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .h(metrics.px(NAME))
                    .px(metrics.px(12.))
                    .flex()
                    .items_center()
                    .when(chosen, |d| d.bg(accent.opacity(0.16)))
                    .text_size(metrics.px(SMALL + 1.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().w_full().truncate().child(label)),
            )
            .children(badge);
        self.target(id, area, focused, RADIUS, face, metrics, cx)
    }
}
