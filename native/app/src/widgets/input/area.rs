//! The field with more than one line: the text goes to the next line at the edge and with Enter,
//! and the field grows with it, up to where it scrolls.
use super::{Down, NewLine, TextInput, Up};
use crate::widgets::{palette, scrollbar::vertical_scrollbar};
use gpui::{prelude::*, *};
use std::ops::Range;

/// The text as it was drawn.
pub(super) struct Lines {
    lines: Vec<WrappedLine>,
    /// The height of each line.
    step: Pixels,
}

impl Lines {
    fn height(&self) -> Pixels {
        self.lines.iter().fold(px(0.), |height, line| height + line.size(self.step).height)
    }

    /// Where the letter at `index` begins.
    pub fn place(&self, index: usize) -> Point<Pixels> {
        let (mut start, mut top) = (0, px(0.));
        for line in &self.lines {
            if index <= start + line.len() {
                let place = line.position_for_index(index.saturating_sub(start), self.step);
                return place.unwrap_or_default() + point(px(0.), top);
            }
            start += line.len() + 1;
            top += line.size(self.step).height;
        }
        point(px(0.), top)
    }

    pub fn index(&self, place: Point<Pixels>) -> usize {
        let (mut start, mut top) = (0, px(0.));
        if place.y < top {
            return 0;
        }
        for line in &self.lines {
            let height = line.size(self.step).height;
            if place.y < top + height {
                let inside = point(place.x.max(px(0.)), place.y - top);
                let index = line.closest_index_for_position(inside, self.step);
                return start + index.unwrap_or_else(|edge| edge);
            }
            start += line.len() + 1;
            top += height;
        }
        start.saturating_sub(1)
    }

    /// The letter above or below the one at `index`, or the edge of the text.
    fn beside(&self, index: usize, lines: f32) -> usize {
        let place = self.place(index);
        self.index(place + point(px(0.), self.step * (lines + 0.5)))
    }

    /// What is chosen, one piece for each line.
    fn chosen(&self, range: Range<usize>, width: Pixels) -> Vec<Bounds<Pixels>> {
        let (from, to) = (self.place(range.start), self.place(range.end));
        let count = ((to.y - from.y) / self.step).round() as usize;
        let piece = |line: usize| {
            let left = if line == 0 { from.x } else { px(0.) };
            let right = if line == count { to.x } else { width };
            let top = from.y + self.step * line as f32;
            Bounds::new(point(left, top), size((right - left).max(px(0.)), self.step))
        };
        (0..=count).map(piece).collect()
    }
}

impl TextInput {
    pub(super) fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(-1., cx);
    }

    pub(super) fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.go_beside(1., cx);
    }

    fn go_beside(&mut self, lines: f32, cx: &mut Context<Self>) {
        if let Some(drawn) = &self.lines {
            let index = drawn.beside(self.cursor_offset(), lines).min(self.content.len());
            self.move_to(index, cx);
        }
    }

    /// The lines and, when there are more than the field shows, the scrollbar.
    pub(super) fn area(&self, cx: &mut Context<Self>) -> Div {
        let lines = div().w_full().child(TextArea { input: cx.entity() });
        if self.most_rows == 0 {
            return lines;
        }
        let most = self.compact_line_height.unwrap_or(20.) * self.most_rows as f32;
        let bar = vertical_scrollbar(
            "text-area-scroll",
            &self.roll,
            0.,
            |s: &mut Self, hover, _| s.roll.hover = hover,
            |s, y, _| s.roll.start_thumb_drag(y),
            false,
            cx,
        );
        div()
            .relative()
            .w_full()
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                if s.roll.drag.is_some() {
                    s.roll.drag_to(f32::from(event.position.y));
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.roll.drag = None))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.roll.drag = None))
            .child(
                div()
                    .id("text-area")
                    .max_h(px(most))
                    .pr(px(12.))
                    .overflow_y_scroll()
                    .track_scroll(&self.roll.scroll)
                    .child(lines),
            )
            .children(bar)
    }

    /// How much the lines, drawn at `top`, go up or down for the caret to be seen. It only follows
    /// what is written, for the wheel to be free.
    fn follow(&mut self, caret: Pixels, step: Pixels) -> Pixels {
        let now = Some((self.cursor_offset(), self.content.len()));
        if self.most_rows == 0 || self.followed == now {
            return px(0.);
        }
        self.followed = now;
        let scroll = &self.roll.scroll;
        let (view, before) = (scroll.bounds().size.height, scroll.offset());
        let y = before.y.min(view - caret - step).max(-caret).min(px(0.));
        scroll.set_offset(point(before.x, y));
        y - before.y
    }

    pub(super) fn new_line(&mut self, _: &NewLine, window: &mut Window, cx: &mut Context<Self>) {
        gpui::EntityInputHandler::replace_text_in_range(self, None, "\n", window, cx);
    }
}

pub(super) struct TextArea {
    pub input: Entity<TextInput>,
}

pub(super) struct Drawn {
    lines: Lines,
    marks: Vec<PaintQuad>,
    cursor: Option<PaintQuad>,
    /// Where the lines are, once the caret was brought to view.
    bounds: Bounds<Pixels>,
}

impl TextArea {
    fn shape(
        input: &TextInput,
        style: &TextStyle,
        step: Pixels,
        width: Option<Pixels>,
        window: &Window,
        cx: &App,
    ) -> Lines {
        let (text, runs) = input.drawn(style, cx);
        let size = style.font_size.to_pixels(window.rem_size());
        let lines = window.text_system().shape_text(text, size, &runs, width, None);
        let lines = lines.map(|lines| lines.into_iter().collect()).unwrap_or_default();
        Lines { lines, step }
    }
}

impl IntoElement for TextArea {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for TextArea {
    type RequestLayoutState = ();
    type PrepaintState = Drawn;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let input = self.input.clone();
        // What is around the field is not in the style when it is measured.
        let text = window.text_style();
        let step = window.line_height();
        let layout = window.request_measured_layout(style, move |known, space, window, cx| {
            let width = known.width.or(match space.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let input = input.read(cx);
            let lines = Self::shape(input, &text, step, width, window, cx);
            let height = lines.height().max(step * input.rows as f32);
            size(width.unwrap_or_default(), height)
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Drawn {
        let (style, step) = (window.text_style(), window.line_height());
        let width = Some(bounds.size.width);
        let lines = Self::shape(self.input.read(cx), &style, step, width, window, cx);
        let moved = self.input.update(cx, |input, _| {
            let caret = lines.place(input.cursor_offset()).y;
            input.follow(caret, step)
        });
        let bounds = bounds + point(px(0.), moved);
        let input = self.input.read(cx);
        let chosen = input.selected_range.clone();
        let accent = Hsla::from(rgb(palette(cx).accent)).opacity(0.25);
        let (marks, cursor) = if chosen.is_empty() {
            let place = bounds.origin + lines.place(input.cursor_offset());
            let ink = palette(cx).caret.map_or(style.color, Into::into);
            (vec![], Some(fill(Bounds::new(place, size(px(2.), lines.step)), ink)))
        } else {
            let pieces = lines.chosen(chosen, bounds.size.width).into_iter();
            let quads = pieces
                .map(|piece| fill(Bounds::new(piece.origin + bounds.origin, piece.size), accent));
            (quads.collect(), None)
        };
        Drawn { lines, marks, cursor, bounds }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        drawn: &mut Drawn,
        window: &mut Window,
        cx: &mut App,
    ) {
        let bounds = drawn.bounds;
        let focus = self.input.read(cx).focus_handle.clone();
        let handler = ElementInputHandler::new(bounds, self.input.clone());
        window.handle_input(&focus, handler, cx);
        for mark in drawn.marks.drain(..) {
            window.paint_quad(mark);
        }
        let mut origin = bounds.origin;
        for line in &drawn.lines.lines {
            let _ = line.paint(origin, drawn.lines.step, TextAlign::Left, Some(bounds), window, cx);
            origin.y += line.size(drawn.lines.step).height;
        }
        if focus.is_focused(window)
            && self.input.read(cx).caret_visible
            && let Some(cursor) = drawn.cursor.take()
        {
            window.paint_quad(cursor);
        }
        let lines = Lines { lines: std::mem::take(&mut drawn.lines.lines), step: drawn.lines.step };
        self.input.update(cx, |input, _| {
            input.lines = Some(lines);
            input.last_bounds = Some(bounds);
        });
    }
}
