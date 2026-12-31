//! Shared drop positions for moving dock entries and pinning launcher shortcuts.
use super::*;
use std::{ops::Range, time::Instant};

#[derive(Clone, Copy)]
pub(super) enum Handle {
    Pinned {
        index: usize,
        icon: Option<&'static str>,
    },
    Launcher(DockApp, &'static str),
}

impl Render for Handle {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match *self {
            Self::Pinned { .. } => div().size(px(0.)),
            Self::Launcher(_, icon) => {
                crate::widgets::icons::nav_icon(cx, icon, rgb(palette(cx).text).into(), 1., 0.)
            },
        }
    }
}

enum Source {
    Pinned {
        range: Range<usize>,
        icon: Option<&'static str>,
        grab_offset: Pixels,
        cross: Pixels,
    },
    Launcher(DockApp),
}

pub(super) struct Reorder {
    source: Source,
    before: usize,
    pointer: Point<Pixels>,
    inside: bool,
    horizontal: bool,
    targets: Vec<(Pixels, usize)>,
    len: usize,
    last_scroll: Instant,
}

fn axis(point: Point<Pixels>, horizontal: bool) -> Pixels {
    if horizontal { point.x } else { point.y }
}

fn move_range<T>(entries: &mut Vec<T>, source: Range<usize>, before: usize) {
    if (source.start..=source.end).contains(&before) {
        return;
    }
    let destination = if before > source.end {
        before - source.len()
    } else {
        before
    };
    let moved: Vec<_> = entries.drain(source).collect();
    entries.splice(destination..destination, moved);
}

fn category_end(entries: &[Entry], mut end: usize) -> usize {
    while matches!(entries.get(end), Some(Entry::App(_))) {
        end += 1;
    }
    end
}

impl Reorder {
    fn start(
        entries: &[Entry],
        handle: Handle,
        scroll: &ScrollHandle,
        horizontal: bool,
        offset: Point<Pixels>,
        mouse: Point<Pixels>,
    ) -> Option<Self> {
        let source = match handle {
            Handle::Pinned { index, icon } => {
                let item = scroll.bounds_for_item(index)?;
                let center = if horizontal {
                    item.center()
                } else {
                    point(item.left() + px(SIDE_ICON_INSET + 16.), item.center().y)
                };
                let end = if icon.is_none() {
                    category_end(entries, index + 1)
                } else {
                    index + 1
                };
                Source::Pinned {
                    range: index..end,
                    icon,
                    grab_offset: axis(item.origin + offset - center, horizontal),
                    cross: axis(center, !horizontal),
                }
            }
            Handle::Launcher(app, _) => Source::Launcher(app),
        };
        let moving_group = matches!(&source, Source::Pinned { icon: None, .. });
        let mut targets = Vec::new();
        let mut start = 0;
        while start < entries.len() {
            if let Source::Pinned { range, .. } = &source
                && range.contains(&start)
            {
                start = range.end;
                continue;
            }
            let end = if moving_group {
                category_end(entries, start + 1)
            } else {
                start + 1
            };
            if let (Some(first), Some(last)) = (
                scroll.bounds_for_item(start),
                scroll.bounds_for_item(end - 1),
            ) {
                let leading = axis(first.origin, horizontal);
                let trailing = axis(last.bottom_right(), horizontal);
                // Anywhere on a separator belongs to the category it introduces.
                let threshold = if !moving_group && !matches!(entries[start], Entry::App(_)) {
                    leading
                } else {
                    (leading + trailing) / 2.
                };
                targets.push((threshold, start));
            }
            start = end;
        }
        let before = match &source {
            Source::Pinned { range, .. } => range.start,
            Source::Launcher(_) => entries.len(),
        };
        Some(Self {
            source,
            before,
            pointer: mouse,
            inside: false,
            horizontal,
            targets,
            len: entries.len(),
            last_scroll: Instant::now(),
        })
    }

    fn update(&mut self, mouse: Point<Pixels>, scroll: &ScrollHandle) {
        self.pointer = mouse;
        let track = scroll.bounds();
        self.inside = track.contains(&mouse);
        let position = axis(mouse, self.horizontal).clamp(
            axis(track.origin, self.horizontal),
            axis(track.bottom_right(), self.horizontal),
        ) - axis(scroll.offset(), self.horizontal);
        self.before = self
            .targets
            .iter()
            .find(|(threshold, _)| position < *threshold)
            .map_or(self.len, |(_, index)| *index);
    }

    fn scroll(&mut self, scroll: &ScrollHandle, window: &Window) {
        let now = Instant::now();
        let step = (now.duration_since(self.last_scroll).as_secs_f32().min(0.05) * 380.).max(0.);
        self.last_scroll = now;
        let track = scroll.bounds();
        let mouse = window.mouse_position();
        if !track.contains(&mouse) {
            return;
        }
        let position = axis(mouse, self.horizontal);
        let start = axis(track.origin, self.horizontal);
        let end = axis(track.bottom_right(), self.horizontal);
        let edge = px(28.).min((end - start) / 2.);
        if edge == px(0.) {
            return;
        }
        let toward_start = f32::from((start + edge - position).max(px(0.))) / f32::from(edge);
        let toward_end = f32::from((position - end + edge).max(px(0.))) / f32::from(edge);
        let offset = scroll.offset();
        let max_offset = scroll.max_offset();
        let next = if self.horizontal {
            point(
                (offset.x + px(step * (toward_start - toward_end)))
                    .clamp(-max_offset.width, px(0.)),
                offset.y,
            )
        } else {
            point(
                offset.x,
                (offset.y + px(step * (toward_start - toward_end)))
                    .clamp(-max_offset.height, px(0.)),
            )
        };
        if next != offset {
            scroll.set_offset(next);
            window.request_animation_frame();
        }
        self.update(mouse, scroll);
    }

    pub(super) fn preview(&self, indices: &mut Vec<usize>) {
        if let Source::Pinned { range, .. } = &self.source {
            move_range(indices, range.clone(), self.before);
        }
    }

    pub(super) fn starts_at(&self, index: usize) -> bool {
        matches!(&self.source, Source::Pinned { range, .. } if range.start == index)
    }

    pub(super) fn shows_icon_at(&self, index: usize) -> bool {
        self.starts_at(index) && matches!(self.source, Source::Pinned { icon: Some(_), .. })
    }
}

impl Shell {
    pub(super) fn dock_reorder_handle(
        &self,
        node: Stateful<Div>,
        handle: Handle,
        horizontal: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let shell = cx.entity().downgrade();
        node.on_drag(handle, move |handle, offset, window, cx| {
            let _ = shell.update(cx, |s, cx| {
                if s.can_drag_dock() {
                    s.dock.reorder = Reorder::start(
                        &s.preferences.dock.entries,
                        *handle,
                        &s.dock.scrollbar.scroll,
                        horizontal,
                        offset,
                        window.mouse_position(),
                    );
                    s.hints.close();
                    cx.notify();
                }
            });
            cx.new(|_| *handle)
        })
    }

    pub(super) fn move_dock_reorder(&mut self, mouse: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(reorder) = &mut self.dock.reorder {
            reorder.update(mouse, &self.dock.scrollbar.scroll);
            cx.notify();
        }
    }

    pub(crate) fn tick_dock_reorder(&mut self, window: &Window) {
        if let Some(reorder) = &mut self.dock.reorder {
            reorder.scroll(&self.dock.scrollbar.scroll, window);
        }
    }

    pub(crate) fn dock_reorder_active(&self) -> bool {
        self.dock.reorder.is_some()
    }

    pub(crate) fn cancel_dock_reorder(&mut self, cx: &mut Context<Self>) -> bool {
        if self.dock.reorder.take().is_some() {
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn finish_dock_reorder(&mut self, mouse: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(mut reorder) = self.dock.reorder.take() else {
            return;
        };
        reorder.update(mouse, &self.dock.scrollbar.scroll);
        if reorder.inside && reorder.len == self.preferences.dock.entries.len() {
            let before = reorder.before;
            match reorder.source {
                Source::Pinned { range, .. } if !(range.start..=range.end).contains(&before) => {
                    self.update_dock(cx, |dock| move_range(&mut dock.entries, range, before));
                }
                Source::Launcher(app) => {
                    self.update_dock(cx, |dock| dock.place(app, before));
                    self.close_dock_layer();
                }
                _ => {}
            }
        }
        cx.notify();
    }

    pub(super) fn dock_pin_marker(&self, cx: &App) -> Option<Div> {
        let reorder = self.dock.reorder.as_ref()?;
        if !matches!(reorder.source, Source::Launcher(_)) || !reorder.inside {
            return None;
        }
        let scroll = &self.dock.scrollbar.scroll;
        let track = scroll.bounds();
        let horizontal = reorder.horizontal;
        let next = scroll.bounds_for_item(reorder.before)?;
        let next_start = axis(next.origin, horizontal);
        let boundary = reorder
            .before
            .checked_sub(1)
            .and_then(|index| scroll.bounds_for_item(index))
            .map_or(next_start, |prev| {
                (axis(prev.bottom_right(), horizontal) + next_start) / 2.
            });
        let track_start = axis(track.origin, horizontal);
        let line = (boundary + axis(scroll.offset(), horizontal) - track_start).clamp(
            px(2.),
            (axis(track.bottom_right(), horizontal) - track_start - px(2.)).max(px(2.)),
        );
        let accent = Hsla::from(rgb(palette(cx).accent));
        Some(
            div()
                .absolute()
                .rounded_full()
                .bg(accent)
                .shadow(vec![glass::shadow(accent.opacity(0.38), 0., 0., 4.)])
                .when(horizontal, |d| {
                    d.left(line).top(px(6.)).bottom(px(6.)).w(px(2.))
                })
                .when(!horizontal, |d| {
                    d.top(line)
                        .left(px(super::layout::ARROW_ROOM + 4.))
                        .right(px(super::layout::ARROW_ROOM + 4.))
                        .h(px(2.))
                }),
        )
    }

    pub(super) fn dock_reorder_icon(&self, horizontal: bool, cx: &App) -> Option<Div> {
        let reorder = self.dock.reorder.as_ref()?;
        let Source::Pinned {
            icon: Some(name),
            grab_offset,
            cross,
            ..
        } = reorder.source
        else {
            return None;
        };
        let track = self.dock.scrollbar.scroll.bounds();
        let start = axis(track.origin, horizontal);
        let end = axis(track.bottom_right(), horizontal);
        let inset = px(24.).min((end - start) / 2.);
        let cursor =
            (axis(reorder.pointer, horizontal) - grab_offset).clamp(start + inset, end - inset);
        let center = if horizontal {
            point(cursor, cross)
        } else {
            point(cross, cursor)
        } - track.origin;
        Some(
            div()
                .absolute()
                .left(center.x - px(16.))
                .top(center.y - px(16.))
                .child(self.dock_shortcut_icon(
                    name,
                    rgb(palette(cx).text).into(),
                    horizontal,
                    1.,
                    cx,
                )),
        )
    }
}
