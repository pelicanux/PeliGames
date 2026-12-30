//! The lines of the panel: how high each one is, what can be in focus in it, and how it is drawn.
use super::{
    FullScreen,
    community::styled_name,
    metrics::{BODY, CONTROL, Metrics, SMALL},
    parts::RADIUS,
    search::Purpose,
    tile::{self, Tile},
    tools::plate,
};
use crate::widgets::{
    icons::icon_colored,
    palette,
    progress_outline::{Progress, progress_outline},
};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::chat::MemberCard;
use std::{sync::Arc, time::Instant};

/// Something to choose, which may say that it is chosen or that it is still being done.
pub(super) struct Choice {
    pub id: SharedString,
    pub icon: AnyElement,
    pub label: String,
    pub note: String,
    pub chosen: bool,
    pub busy: Option<Instant>,
    /// How much is done, when it is known.
    pub line: Option<Progress>,
}

pub(super) enum Line {
    Heading(String),
    Choice(Choice),
    /// A name and what can be done with it: the ids and the icons of its buttons.
    Entry {
        label: String,
        buttons: Vec<(SharedString, &'static str)>,
    },
    /// Colors in a row, and whether each one is chosen.
    Colors(Vec<(SharedString, u32, bool)>),
    /// Choices that are pictures, in a row.
    Tiles(Vec<Tile>),
    /// Something to read.
    Text(String),
    /// What someone said. It can be in focus, for the list to follow.
    Said {
        id: SharedString,
        who: String,
        card: Option<MemberCard>,
        when: String,
        text: String,
    },
    /// A text that the person writes, with what is already written.
    Field {
        id: SharedString,
        purpose: Purpose,
        text: String,
        busy: Option<Instant>,
    },
    /// A picture, once it is read.
    Picture(Option<Arc<RenderImage>>),
}

/// How many letters fit in a line of the panel, counting on wide ones.
const LETTERS: usize = 38;
const TEXT: f32 = 22.;

/// How high a text is, up to a limit of lines.
fn text_height(text: &str) -> f32 {
    let lines: usize = text.lines().map(|line| line.chars().count().div_ceil(LETTERS).max(1)).sum();
    lines.clamp(1, MOST) as f32 * TEXT
}
const MOST: usize = 30;

/// A choice with only an icon and a name. The rest is said over it.
pub(super) fn choice(id: impl Into<SharedString>, icon: &str, label: String, cx: &App) -> Choice {
    Choice {
        id: id.into(),
        icon: icon_colored(icon, rgb(palette(cx).text)).size(px(20.)).into_any_element(),
        label,
        note: String::new(),
        chosen: false,
        busy: None,
        line: None,
    }
}

impl Line {
    pub fn height(&self) -> f32 {
        match self {
            Self::Heading(_) => 34.,
            Self::Text(text) => text_height(text) + 8.,
            Self::Said { text, .. } => text_height(text) + 44.,
            Self::Field { purpose: Purpose::Post, text, .. } => {
                (text_height(text) + 24.).max(CONTROL)
            }
            Self::Picture(_) => 198.,
            Self::Tiles(_) => tile::HEIGHT,
            _ => CONTROL,
        }
    }

    /// What can be in focus, with its place in the line.
    pub fn places(&self, line: Bounds<Pixels>) -> Vec<(SharedString, Bounds<Pixels>)> {
        match self {
            Self::Heading(_) | Self::Text(_) | Self::Picture(_) => vec![],
            Self::Choice(Choice { id, .. }) | Self::Said { id, .. } | Self::Field { id, .. } => {
                vec![(id.clone(), line)]
            }
            Self::Tiles(tiles) => {
                let ids = tiles.iter().map(|tile| tile.id.clone());
                ids.zip(tile::areas(line, tiles.len())).collect()
            }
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
    pub(super) fn line(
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
        let since = |busy: Option<Instant>| busy.map(|since| Progress::Unknown { since });
        let working = |busy: Option<Progress>| {
            Some(progress_outline(busy?, metrics.px(RADIUS), accent, self.reduced))
        };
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
            Line::Choice(Choice { id, icon, label, note, chosen, busy, line }) => {
                let face = div()
                    .relative()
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
                    })
                    .children(working(line.or(since(busy))));
                let lit = focused == Some(&id);
                vec![self.target(id, area, lit, RADIUS, face, metrics, cx).into_any_element()]
            }
            Line::Text(text) => {
                let text = block()
                    .items_start()
                    .text_size(metrics.px(SMALL + 1.))
                    .line_height(metrics.px(TEXT))
                    .child(div().w_full().line_clamp(MOST).child(text));
                vec![text.into_any_element()]
            }
            Line::Said { id, who, card, when, text } => {
                let name = self.shell.upgrade().map(|shell| {
                    let s = shell.read(cx);
                    div()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(metrics.px(8.))
                        .children(s.member_badge(card, &id, metrics.of(SMALL + 5.)))
                        .child(styled_name(s, who, card, SMALL, metrics, cx))
                });
                let face = div()
                    .size_full()
                    .px(metrics.px(14.))
                    .py(metrics.px(10.))
                    .rounded(metrics.px(RADIUS))
                    .bg(rgb(colors.surface))
                    .text_size(metrics.px(SMALL + 1.))
                    .line_height(metrics.px(TEXT))
                    .child(
                        div().flex().items_center().gap(metrics.px(8.)).children(name).child(
                            div()
                                .flex_shrink_0()
                                .text_size(metrics.px(SMALL))
                                .text_color(rgb(colors.muted))
                                .child(when),
                        ),
                    )
                    .child(div().line_clamp(MOST).child(text));
                let lit = focused == Some(&id);
                vec![self.target(id, area, lit, RADIUS, face, metrics, cx).into_any_element()]
            }
            Line::Field { id, purpose, text, busy } => {
                // With the letters on the screen, the field is over them.
                let face = if self.search.typing && self.search.writes(purpose) {
                    self.search_field(true, metrics, cx)
                } else {
                    let empty = text.is_empty();
                    let icon = if purpose.has_capitals() { "library-edit" } else { "search" };
                    let shown = if empty { self.text(purpose.placeholder(), cx) } else { text };
                    let ink = rgb(if empty { colors.muted } else { colors.text });
                    plate(false, metrics, cx)
                        .relative()
                        .child(icon_colored(icon, ink).size(metrics.px(18.)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_color(ink)
                                .map(|d| {
                                    if purpose == Purpose::Post {
                                        d.line_height(metrics.px(TEXT)).line_clamp(MOST)
                                    } else {
                                        d.truncate()
                                    }
                                })
                                .child(shown),
                        )
                        .children(working(since(busy)))
                };
                let lit = focused == Some(&id);
                vec![self.target(id, area, lit, RADIUS, face, metrics, cx).into_any_element()]
            }
            Line::Picture(picture) => {
                let frame = block()
                    .justify_center()
                    .rounded(metrics.px(RADIUS))
                    .overflow_hidden()
                    .bg(colors.card2)
                    .children(picture.map(|picture| {
                        img(picture)
                            .size_full()
                            .rounded(metrics.px(RADIUS))
                            .object_fit(ObjectFit::Cover)
                    }));
                vec![frame.into_any_element()]
            }
            Line::Tiles(tiles) => {
                let tiles = tiles.into_iter().zip(places).map(|(tile, (id, area))| {
                    let lit = focused == Some(&id);
                    self.tile(tile, area, lit, metrics, cx).into_any_element()
                });
                tiles.collect()
            }
            Line::Colors(colors) => {
                let buttons =
                    colors.into_iter().zip(places).map(|((id, color, chosen), (_, area))| {
                        let face = div()
                            .size_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .bg(rgb(color))
                            .when(chosen, |d| {
                                d.child(
                                    icon_colored("interface-check", white()).size(metrics.px(20.)),
                                )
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
