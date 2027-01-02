// Adapted from GPUI 0.2.2 examples/input.rs. Copyright Zed Industries contributors.
// SPDX-License-Identifier: Apache-2.0. See LICENSE-GPUI-INPUT.
mod area;
mod drag;
mod menu;

pub use menu::name_menu;

use peligames_desktop::library::local_artwork_path;
use std::{ops::Range, path::PathBuf, sync::Arc};

use gpui::{
    App, Bounds, ClipboardEntry, ClipboardItem, ContentMask, Context, CursorStyle, ElementId, ElementInputHandler, Entity,
    EntityInputHandler, FocusHandle, Focusable, Global, GlobalElementId, Image, KeyBinding, LayoutId, MouseButton,
    MouseDownEvent, MouseUpEvent, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Style, TextRun, TextStyle, UTF16Selection, UnderlineStyle, WeakEntity, Window, actions, div, fill,
    point, prelude::*, px, relative, rgb, size,
};
use unicode_segmentation::*;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        ShowCharacterPalette,
        Paste,
        Cut,
        Copy,
        Quit,
        Up,
        Down,
        NewLine,
    ]
);

pub(crate) struct InputBlur;
impl gpui::EventEmitter<InputBlur> for TextInput {}

/// Files of the clipboard, for a field that `takes_files`.
pub(crate) enum Pasted {
    Files(Vec<PathBuf>),
    Picture(Arc<Image>),
}
impl gpui::EventEmitter<Pasted> for TextInput {}

impl Pasted {
    /// A file manager copies the addresses of the files as text.
    fn of(item: &ClipboardItem) -> Option<Self> {
        if let Some(text) = item.text() {
            let file = |line: &str| {
                let address = line.starts_with('/') || line.starts_with("file://");
                address.then(|| local_artwork_path(line)).flatten()
            };
            let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
            let files: Option<Vec<_>> = lines.map(file).collect();
            return files.filter(|files| !files.is_empty()).map(Self::Files);
        }
        item.entries().iter().find_map(|entry| match entry {
            ClipboardEntry::Image(picture) => Some(Self::Picture(Arc::new(picture.clone()))),
            _ => None,
        })
    }
}

/// The end of the name of a picture that the community takes.
pub(crate) fn picture_extension(format: gpui::ImageFormat) -> Option<&'static str> {
    match format {
        gpui::ImageFormat::Png => Some("png"),
        gpui::ImageFormat::Jpeg => Some("jpg"),
        gpui::ImageFormat::Webp => Some("webp"),
        gpui::ImageFormat::Gif => Some("gif"),
        _ => None,
    }
}

/// The field that had the focus last.
struct LastFocused(WeakEntity<TextInput>);
impl Global for LastFocused {}

/// The field that is being written, for who writes in it from elsewhere.
pub(crate) fn focused(window: &Window, cx: &App) -> Option<Entity<TextInput>> {
    let field = cx.try_global::<LastFocused>()?.0.upgrade()?;
    field.read(cx).focus_handle.is_focused(window).then_some(field)
}

pub struct TextInput {
    focus_handle: FocusHandle,
    pub content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    scroll_x: Pixels,
    drag: drag::Drag,
    menu: Option<menu::Menu>,
    pub compact_chrome: bool,
    pub compact_font_size: f32,
    pub compact_font_family: SharedString,
    pub compact_line_height: Option<f32>,
    pub masked: bool,
    /// Files that are pasted go to who has the field, as `Pasted`.
    pub(crate) takes_files: bool,
    pub max_len: Option<usize>,
    /// How many lines are seen in an empty field. With none, there is only one line.
    pub rows: usize,
    /// Enter is left for who has the field, and a new line needs Shift.
    pub enter_sends: bool,
    /// How many lines are seen at most, with the others reached by scrolling. With none, all.
    pub most_rows: usize,
    pub roll: super::scrollbar::ScrollbarState,
    /// The caret and the length of the text when they were last brought to view.
    followed: Option<(usize, usize)>,
    /// The lines as they were drawn, when there may be many.
    lines: Option<area::Lines>,
    /// Like `<input readonly>`: the text can be selected and copied, never changed.
    /// Focusing the field selects all of it.
    pub(crate) read_only: bool,
    was_focused: bool,
    pub(crate) emit_blur: bool,
    blur_subscription: Option<gpui::Subscription>,
    caret_visible: bool,
    caret_task: Option<gpui::Task<()>>,
    caret_state: Option<(SharedString, Range<usize>)>,
}

impl TextInput {
    pub(crate) fn enable_tab_stop(&mut self) {
        self.focus_handle = self.focus_handle.clone().tab_stop(true);
    }

    /// What the field shows, and whether it is only what it says while empty.
    pub(crate) fn seen(&self) -> (SharedString, bool) {
        if self.content.is_empty() {
            (self.placeholder.clone(), true)
        } else if self.masked {
            ("•".repeat(self.content.chars().count()).into(), false)
        } else {
            (self.content.clone(), false)
        }
    }

    pub(crate) fn is_near(&self, place: Point<Pixels>, edge: Pixels) -> bool {
        self.last_bounds.is_some_and(|bounds| bounds.dilate(edge).contains(&place))
    }

    pub fn set_placeholder(&mut self, placeholder: String, cx: &mut Context<Self>) {
        if self.placeholder.as_ref()!=placeholder {
            self.placeholder = placeholder.into();
            cx.notify();
        }
    }
    pub fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        if self.masked != masked {
            self.masked = masked;
            cx.notify();
        }
    }
    pub fn set_max_len(&mut self, max_len: Option<usize>) {
        self.max_len = max_len;
    }
    pub fn set_content(&mut self, value: String, cx: &mut Context<Self>) {
        let clamped = match self.max_len {
            Some(max) => value.chars().take(max).collect(),
            None => value,
        };
        self.content = clamped.into();
        self.selected_range = self.content.len()..self.content.len();
        self.marked_range = None;
        cx.notify();
    }
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.content = "".into();
        self.selected_range = 0..0;
        self.marked_range = None;
        cx.notify();
    }
    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx)
        }
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.selected_range.end), cx);
        } else {
            self.move_to(self.selected_range.end, cx)
        }
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx)
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }

    fn backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx)
        }
        self.replace_text_in_range(None, "", window, cx)
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only && !self.focus_handle.is_focused(window) {
            // The next render selects the text.
            self.focus_handle.focus(window);
            return;
        }
        self.focus_handle.focus(window);
        self.caret_visible = true;
        self.caret_task = None;
        if event.click_count > 1 {
            // The hand that trembles does not change what is selected.
            self.drag = Default::default();
            let place = self.index_for_mouse_position(event.position);
            return self.select_around(place, event.click_count > 2, cx);
        }
        self.drag.active = true;

        if event.modifiers.shift {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        } else {
            self.move_to(self.index_for_mouse_position(event.position), cx)
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _window: &mut Window, _: &mut Context<Self>) {
        self.drag = Default::default();
    }

    /// Puts `text` where the caret is, when all of it fits, and goes on writing from there.
    pub fn insert(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let room = self.max_len.map(|most| {
            let chosen = self.content[self.selected_range.clone()].chars().count();
            (most + chosen).saturating_sub(self.content.chars().count())
        });
        if room.is_none_or(|room| text.chars().count() <= room) {
            self.replace_text_in_range(None, text, window, cx);
        }
        window.focus(&self.focus_handle);
    }

    fn show_character_palette(
        &mut self,
        _: &ShowCharacterPalette,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        window.show_character_palette();
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        if let Some(pasted) = self.takes_files.then(|| Pasted::of(&item)).flatten() {
            cx.emit(pasted);
            return;
        }
        if let Some(text) = item.text() {
            let text = if self.rows > 0 { text.replace('\r', "") } else { text.replace("\n", " ") };
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.masked && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }
    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if self.read_only {
            return;
        }
        if !self.masked && !self.selected_range.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx)
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        cx.notify()
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn display_offset(&self, raw_offset: usize) -> usize {
        if !self.masked {
            return raw_offset;
        }
        let clamped = raw_offset.min(self.content.len());
        self.content[..clamped].chars().count() * '•'.len_utf8()
    }

    fn raw_offset_from_display(&self, display_offset: usize) -> usize {
        if !self.masked {
            return display_offset;
        }
        let char_idx = display_offset / '•'.len_utf8();
        self.content
            .char_indices()
            .nth(char_idx)
            .map(|(byte, _)| byte)
            .unwrap_or(self.content.len())
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        if let Some((lines, bounds)) = self.lines.as_ref().zip(self.last_bounds) {
            return lines.index(position - bounds.origin).min(self.content.len());
        }

        let (Some(bounds), Some(line)) = (self.last_bounds.as_ref(), self.last_layout.as_ref())
        else {
            return 0;
        };
        self.raw_offset_from_display(line.closest_index_for_x(position.x - bounds.left() + self.scroll_x))
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset
        } else {
            self.selected_range.end = offset
        };
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify()
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;

        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }

        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;

        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }

        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range_utf16: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range_utf16.start)..self.offset_from_utf16(range_utf16.end)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    /// The text that is seen and how each part of it is drawn.
    fn drawn(&self, style: &TextStyle, cx: &App) -> (SharedString, Vec<TextRun>) {
        let content = self.content.clone();
        let marked_range = self
            .marked_range
            .as_ref()
            .map(|r| self.display_offset(r.start)..self.display_offset(r.end));

        let (display_text, text_color) = if content.is_empty() {
            (self.placeholder.clone(), rgb(if super::pixel::active(cx) { super::pixel::NOTE } else { 0x858da5 }).into())
        } else if self.masked {
            (
                SharedString::from("•".repeat(content.chars().count())),
                style.color,
            )
        } else {
            (content, style.color)
        };

        let run = TextRun {
            len: display_text.len(),
            font: style.font(),
            color: text_color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked_range) = marked_range {
            vec![
                TextRun {
                    len: marked_range.start,
                    ..run.clone()
                },
                TextRun {
                    len: marked_range.end - marked_range.start,
                    underline: Some(UnderlineStyle {
                        color: Some(run.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..run.clone()
                },
                TextRun {
                    len: display_text.len() - marked_range.end,
                    ..run
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![run]
        };
        (display_text, runs)
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        let mut inserted = new_text.to_string();
        if let Some(max) = self.max_len {
            let kept_chars = self.content[0..range.start].chars().count()
                + self.content[range.end..].chars().count();
            let room = max.saturating_sub(kept_chars);
            inserted = inserted.chars().take(room).collect();
        }
        self.content =
            (self.content[0..range.start].to_owned() + &inserted + &self.content[range.end..])
                .into();
        self.selected_range = range.start + inserted.len()..range.start + inserted.len();
        self.marked_range.take();
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only {
            return;
        }
        let range = range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .or(self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());

        self.content =
            (self.content[0..range.start].to_owned() + new_text + &self.content[range.end..])
                .into();
        if !new_text.is_empty() {
            self.marked_range = Some(range.start..range.start + new_text.len());
        } else {
            self.marked_range = None;
        }
        self.selected_range = new_selected_range_utf16
            .as_ref()
            .map(|range_utf16| self.range_from_utf16(range_utf16))
            .map(|new_range| new_range.start + range.start..new_range.end + range.end)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());

        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        if let Some(lines) = &self.lines {
            let start = lines.place(self.range_from_utf16(&range_utf16).start);
            return Some(Bounds::new(bounds.origin + start, size(px(2.), window.line_height())));
        }
        let last_layout = self.last_layout.as_ref()?;
        let range = self.range_from_utf16(&range_utf16);
        Some(Bounds::from_corners(
            point(
                bounds.left() - self.scroll_x + last_layout.x_for_index(self.display_offset(range.start)),
                bounds.top(),
            ),
            point(
                bounds.left() - self.scroll_x + last_layout.x_for_index(self.display_offset(range.end)),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        if let Some((lines, bounds)) = self.lines.as_ref().zip(self.last_bounds) {
            return Some(self.offset_to_utf16(lines.index(point - bounds.origin)));
        }
        let line_point = self.last_bounds?.localize(&point)?;
        let last_layout = self.last_layout.as_ref()?;

        let utf8_index = last_layout.index_for_x(line_point.x + self.scroll_x)?;
        Some(self.offset_to_utf16(self.raw_offset_from_display(utf8_index)))
    }
}

struct TextElement {
    input: Entity<TextInput>,
}

struct PrepaintState {
    line: Option<ShapedLine>,
    scroll_x: Pixels,
    cursor: Option<PaintQuad>,
    selection: Option<PaintQuad>,
}

impl IntoElement for TextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let input = self.input.read(cx);
        let selected_range = input.display_offset(input.selected_range.start)
            ..input.display_offset(input.selected_range.end);
        let cursor = input.display_offset(input.cursor_offset());
        let style = window.text_style();
        let (display_text, runs) = input.drawn(&style, cx);

        let font_size = style.font_size.to_pixels(window.rem_size());
        let line = window
            .text_system()
            .shape_line(display_text, font_size, &runs, None);

        let cursor_pos = line.x_for_index(cursor);
        let viewport = (bounds.size.width - px(2.)).max(px(0.));
        let scroll_x = if input.content.is_empty() || !input.focus_handle.is_focused(window) {
            px(0.)
        } else {
            input.scroll_x.clamp(px(0.), (line.width - viewport).max(px(0.)))
                .clamp((cursor_pos - viewport).max(px(0.)), cursor_pos)
        };
        let left = bounds.left() - scroll_x;
        let (selection, cursor) = if selected_range.is_empty() {
            (
                None,
                Some(fill(
                    Bounds::new(
                        point(left + cursor_pos, bounds.top()),
                        size(px(2.), bounds.bottom() - bounds.top()),
                    ),
                    super::palette(cx).caret.map_or(style.color, Into::into),
                )),
            )
        } else {
            (
                Some(fill(
                    Bounds::from_corners(
                        point(
                            left + line.x_for_index(selected_range.start),
                            bounds.top(),
                        ),
                        point(
                            left + line.x_for_index(selected_range.end),
                            bounds.bottom(),
                        ),
                    ),
                    gpui::Hsla::from(rgb(super::palette(cx).accent)).opacity(0.25),
                )),
                None,
            )
        };
        PrepaintState {
            line: Some(line),
            scroll_x,
            cursor,
            selection,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let line = prepaint.line.take().unwrap();
        let scroll_x = prepaint.scroll_x;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = prepaint.selection.take() {
                window.paint_quad(selection);
            }
            line.paint(
                point(bounds.left() - scroll_x, bounds.top()),
                window.line_height(),
                window,
                cx,
            ).unwrap();
            if focus_handle.is_focused(window)
                && self.input.read(cx).caret_visible
                && let Some(cursor) = prepaint.cursor.take()
            {
                window.paint_quad(cursor);
            }
        });

        self.input.update(cx, |input, _cx| {
            input.scroll_x = scroll_x;
            input.last_layout = Some(line);
            input.last_bounds = Some(bounds);
        });
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.emit_blur && self.blur_subscription.is_none() {
            self.blur_subscription = Some(cx.on_blur(&self.focus_handle, window, |_, _, cx| {
                cx.emit(InputBlur);
            }));
        }
        let focused = window.is_window_active() && self.focus_handle.is_focused(window);
        if !self.focus_handle.is_focused(window) {
            self.menu = None;
        } else if !self.read_only
            && cx.try_global::<LastFocused>().is_none_or(|last| last.0 != cx.entity())
        {
            cx.set_global(LastFocused(cx.weak_entity()));
        }
        if self.read_only {
            let gained = !self.was_focused;
            self.was_focused = self.focus_handle.is_focused(window);
            if gained && self.was_focused {
                self.selection_reversed = false;
                self.selected_range = 0..self.content.len();
            }
        }
        let state = (self.content.clone(), self.selected_range.clone());
        if !focused || !self.selected_range.is_empty() {
            self.caret_task = None;
            self.caret_state = None;
            self.caret_visible = false;
        } else {
            if self.caret_state.as_ref() != Some(&state) {
                self.caret_task = None;
                self.caret_visible = true;
                self.caret_state = Some(state);
            }
            if self.caret_task.is_none() {
                self.caret_task = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(500))
                            .await;
                        if this
                            .update(cx, |input, cx| {
                                input.caret_visible = !input.caret_visible;
                                cx.notify();
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                }));
            }
        }
        div()
            .flex()
            .w_full()
            .min_w_0()
            .key_context(match (self.rows > 0, self.enter_sends) {
                (false, _) => "TextInput",
                (true, false) => "TextInput TextArea",
                (true, true) => "TextInput TextArea Sender",
            })
            .track_focus(&self.focus_handle(cx))
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::show_character_palette))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .when(self.rows > 0, |b| {
                b.on_action(cx.listener(Self::up))
                    .on_action(cx.listener(Self::down))
                    .on_action(cx.listener(Self::new_line))
            })
            .when(self.menu.is_some(), |b| {
                b.capture_key_down(cx.listener(|field, event: &gpui::KeyDownEvent, _, cx| {
                    field.menu = None;
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                    }
                    cx.notify();
                }))
            })
            .on_mouse_down(MouseButton::Right, cx.listener(Self::open_menu))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .when(self.compact_chrome, |b| {
                b.font_family(self.compact_font_family.clone())
            })
            .when(!self.compact_chrome, |b| {
                b.bg(rgb(super::palette(cx).surface))
            })
            .line_height(px(if self.compact_chrome {
                self.compact_line_height.unwrap_or(20.)
            } else {
                30.
            }))
            .text_size(px(if self.compact_chrome {
                self.compact_font_size
            } else {
                13.
            }))
            .child(if self.rows > 0 {
                self.area(cx)
            } else {
                div()
                    // The box grows with the line, for the text to stay in its middle.
                    .h(px(if self.compact_chrome {
                        self.compact_line_height.unwrap_or(20.)
                    } else {
                        38.
                    }))
                    .w_full()
                    .when(!self.compact_chrome, |b| {
                        b.p(px(4.)).bg(rgb(super::palette(cx).surface))
                    })
                    .child(TextElement { input: cx.entity() })
            })
            .children(self.drag_listener(cx))
            .children(self.menu(cx))
    }
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: "".into(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            scroll_x: px(0.),
            drag: Default::default(),
            menu: None,
            compact_chrome: false,
            compact_font_size: 14.,
            compact_font_family: super::typography::BODY.into(),
            compact_line_height: None,
            masked: false,
            takes_files: false,
            max_len: None,
            rows: 0,
            most_rows: 0,
            enter_sends: false,
            roll: Default::default(),
            followed: None,
            lines: None,
            read_only: false,
            was_focused: false,
            emit_blur: false,
            blur_subscription: None,
            caret_visible: true,
            caret_task: None,
            caret_state: None,
        }
    }
}
pub fn init(cx: &mut App) {
    for modifier in ["ctrl", "cmd"] {
        cx.bind_keys([
            KeyBinding::new(&format!("{modifier}-a"), SelectAll, Some("TextInput")),
            KeyBinding::new(&format!("{modifier}-v"), Paste, Some("TextInput")),
            KeyBinding::new(&format!("{modifier}-c"), Copy, Some("TextInput")),
            KeyBinding::new(&format!("{modifier}-x"), Cut, Some("TextInput")),
        ]);
    }
    cx.bind_keys([
        KeyBinding::new("backspace", Backspace, Some("TextInput")),
        KeyBinding::new("delete", Delete, Some("TextInput")),
        KeyBinding::new("left", Left, Some("TextInput")),
        KeyBinding::new("right", Right, Some("TextInput")),
        KeyBinding::new("shift-left", SelectLeft, Some("TextInput")),
        KeyBinding::new("shift-right", SelectRight, Some("TextInput")),
        KeyBinding::new("home", Home, Some("TextInput")),
        KeyBinding::new("end", End, Some("TextInput")),
        KeyBinding::new("up", Up, Some("TextArea")),
        KeyBinding::new("down", Down, Some("TextArea")),
        KeyBinding::new("enter", NewLine, Some("TextArea")),
        KeyBinding::new("shift-enter", NewLine, Some("TextArea")),
        KeyBinding::new("enter", gpui::NoAction, Some("Sender")),
    ]);
}
