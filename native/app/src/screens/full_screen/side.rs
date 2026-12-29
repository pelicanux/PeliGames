//! A panel that comes in from the right with a few choices: the titles of the top, the filter
//! or the appearance.
//! Each one says its lines; this draws them and gives them the focus.
use super::{
    FullScreen, appearance, arrange, filter,
    metrics::{BODY, CONTROL, HEADER, HINTS, Metrics, SECTION, SMALL},
    motion::Glide,
    parts::RADIUS,
    roll::Roll,
};
use crate::widgets::{
    focus_nav::{FocusNav, Target},
    icons::icon_colored,
    palette,
};
use gpui::{prelude::*, *};
use peligames_desktop::navigation_sound::Tone;
use std::time::Duration;

const WIDTH: f32 = 400.;
const PADDING: f32 = 24.;
const GAP: f32 = 8.;
const SLIDE: Duration = Duration::from_millis(180);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Arrange,
    Filter,
    Appearance,
}

pub(super) struct Side {
    kind: Kind,
    pub nav: FocusNav,
    slide: Glide,
    roll: Roll,
}

pub(super) enum Line {
    Heading(String),
    /// Something to choose, which may say that it is chosen.
    Choice { id: SharedString, icon: AnyElement, label: String, note: String, chosen: bool },
    /// A name and what can be done with it: the ids and the icons of its buttons.
    Entry { label: String, buttons: Vec<(SharedString, &'static str)> },
    /// Colors in a row, and whether each one is chosen.
    Colors(Vec<(SharedString, u32, bool)>),
}

impl Line {
    fn height(&self) -> f32 {
        if matches!(self, Self::Heading(_)) { 34. } else { CONTROL }
    }

    /// What can be in focus, with its place in the line.
    fn places(&self, line: Bounds<Pixels>) -> Vec<(SharedString, Bounds<Pixels>)> {
        match self {
            Self::Heading(_) => vec![],
            Self::Choice { id, .. } => vec![(id.clone(), line)],
            Self::Colors(colors) => {
                let step = line.size.width / colors.len() as f32;
                let side = step * 0.8;
                let top = line.top() + (line.size.height - side) / 2.;
                let place = |index: usize| {
                    let left = line.left() + step * index as f32 + (step - side) / 2.;
                    Bounds::new(point(left, top), size(side, side))
                };
                colors.iter().enumerate().map(|(i, (id, ..))| (id.clone(), place(i))).collect()
            }
            Self::Entry { buttons, .. } => {
                let side = line.size.height * 0.75;
                let inset = (line.size.height - side) / 2.;
                let count = buttons.len();
                let place = |index: usize| {
                    let from_right = (side + inset) * (count - index) as f32;
                    let origin = point(line.right() - from_right, line.top() + inset);
                    Bounds::new(origin, size(side, side))
                };
                buttons.iter().enumerate().map(|(i, (id, _))| (id.clone(), place(i))).collect()
            }
        }
    }
}

impl FullScreen {
    pub(super) fn open_side(&mut self, kind: Kind, cx: &App) {
        let start = if self.reduced { 1. } else { 0. };
        self.side = Some(Side {
            kind,
            nav: FocusNav::default(),
            slide: Glide::between(start, 1., SLIDE, cx.background_executor().now()),
            roll: Roll::default(),
        });
    }

    pub(super) fn confirm_in_side(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        match self.side.as_ref().map(|side| side.kind) {
            Some(Kind::Arrange) => self.arrange(id, cx),
            Some(Kind::Filter) => self.filter(id),
            Some(Kind::Appearance) => self.dress(id, cx),
            None => false,
        }
    }

    pub(super) fn side_layer(
        &mut self,
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shell = self.shell.upgrade()?;
        let kind = self.side.as_ref()?.kind;
        let (title, lines) = match kind {
            Kind::Appearance => {
                let picture = self.picture.is_some();
                ("appearance", appearance::lines(shell.read(cx), picture, metrics, cx))
            }
            Kind::Arrange => ("arrange", arrange::lines(shell.read(cx), cx)),
            Kind::Filter => ("filter", filter::lines(shell.read(cx), &self.library.filter, metrics, cx)),
        };
        let side = self.side.as_mut()?;
        let now = cx.background_executor().now();
        if side.slide.moving(now) {
            window.request_animation_frame();
        }
        let shown = side.slide.value(now);

        let width = metrics.px(WIDTH - 2. * PADDING);
        let mut cursor = metrics.of(GAP);
        let areas: Vec<_> = lines
            .iter()
            .map(|line| {
                let height = metrics.of(line.height());
                let area =
                    Bounds::new(point(metrics.px(PADDING), px(cursor)), size(width, px(height)));
                cursor += height + metrics.of(GAP);
                area
            })
            .collect();
        let targets = lines.iter().zip(&areas).flat_map(|(line, &area)| line.places(area));
        let targets = targets.map(|(id, area)| Target { id, group: "side", area }).collect();
        side.nav.sync(targets);
        let top = metrics.px(HEADER);
        let view = px(metrics.height) - top - metrics.px(HINTS);
        side.roll.follow(side.nav.current(), view.into());
        let focused = side.nav.current().map(|target| target.id.clone());
        let scroll = side.roll.scroll.clone();
        let content: Vec<_> = lines
            .into_iter()
            .zip(areas)
            .flat_map(|(line, area)| self.side_line(line, area, focused.as_ref(), metrics, cx))
            .collect();
        let colors = palette(cx);
        let panel = div()
            .id("full-screen-side")
            .debug_selector(move || format!("full-screen-side-{title}"))
            .occlude()
            .absolute()
            .top_0()
            .bottom_0()
            .right(metrics.px(WIDTH) * (shown - 1.))
            .w(metrics.px(WIDTH))
            .border_l_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.background))
            .child(
                div()
                    .h(top)
                    .px(metrics.px(PADDING))
                    .flex()
                    .items_center()
                    .text_size(metrics.px(SECTION + 2.))
                    .font_weight(FontWeight::BOLD)
                    .child(self.text(title, cx)),
            )
            .child(
                div()
                    .id("full-screen-side-list")
                    .w_full()
                    .h(view)
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(div().relative().w_full().h(px(cursor + metrics.of(GAP))).children(content)),
            );
        Some(
            div()
                .id("full-screen-side-veil")
                .occlude()
                .absolute()
                .top_0()
                .bottom(metrics.px(HINTS))
                .left_0()
                .w_full()
                .bg(Hsla::from(rgba(0x00000080)).opacity(shown))
                .on_click(cx.listener(|s, _, _, cx| {
                    if s.side.take().is_some() {
                        s.sound(Tone::Back, cx);
                        cx.notify();
                    }
                }))
                .child(panel)
                .into_any_element(),
        )
    }

    fn side_line(
        &self,
        line: Line,
        area: Bounds<Pixels>,
        focused: Option<&SharedString>,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let places = line.places(area);
        let block = || {
            div()
                .absolute()
                .left(area.left())
                .top(area.top())
                .w(area.size.width)
                .h(area.size.height)
                .flex()
                .items_center()
        };
        match line {
            Line::Heading(name) => {
                let heading = block()
                    .items_end()
                    .text_size(metrics.px(SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(colors.muted))
                    .child(name);
                vec![heading.into_any_element()]
            }
            Line::Choice { id, icon, label, note, chosen } => {
                let face = div()
                    .size_full()
                    .px(metrics.px(16.))
                    .flex()
                    .items_center()
                    .gap(metrics.px(12.))
                    .rounded(metrics.px(RADIUS))
                    .border_1()
                    .border_color(if chosen { accent } else { rgb(colors.border).into() })
                    .bg(if chosen { accent.opacity(0.16) } else { rgb(colors.surface).into() })
                    .text_size(metrics.px(BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(icon)
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(
                        div()
                            .text_size(metrics.px(SMALL))
                            .text_color(rgb(colors.muted))
                            .child(note),
                    )
                    .when(chosen, |d| {
                        d.child(icon_colored("interface-check", accent).size(metrics.px(18.)))
                    });
                let lit = focused == Some(&id);
                vec![self.target(id, area, lit, RADIUS, face, metrics, cx).into_any_element()]
            }
            Line::Colors(colors) => {
                let buttons = colors.into_iter().zip(places).map(|((id, color, chosen), (_, area))| {
                    let face = div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(rgb(color))
                        .when(chosen, |d| {
                            d.child(icon_colored("interface-check", white()).size(metrics.px(20.)))
                        });
                    let lit = focused == Some(&id);
                    let radius = f32::from(area.size.width) / 2. / metrics.scale;
                    self.target(id, area, lit, radius, face, metrics, cx).into_any_element()
                });
                buttons.collect()
            }
            Line::Entry { label, buttons } => {
                let name = block()
                    .px(metrics.px(16.))
                    .rounded(metrics.px(RADIUS))
                    .bg(rgb(colors.surface))
                    .text_size(metrics.px(BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label);
                let buttons = buttons.into_iter().zip(places).map(|((id, icon), (_, area))| {
                    let face = div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(metrics.px(10.))
                        .bg(colors.card2)
                        .child(icon_colored(icon, rgb(colors.text)).size(metrics.px(18.)));
                    let lit = focused == Some(&id);
                    self.target(id, area, lit, 10., face, metrics, cx).into_any_element()
                });
                std::iter::once(name.into_any_element()).chain(buttons).collect()
            }
        }
    }
}
