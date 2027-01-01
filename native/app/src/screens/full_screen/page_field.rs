//! The letters of the mode for the fields of a screen of the window. What they write arrives there
//! as keys, so that each field keeps its own rules.
use super::{Event, FullScreen, metrics::Metrics, search::Purpose, tools};
use crate::widgets::{
    focus_nav::FocusNav,
    icons::icon_colored,
    input::{self, TextInput},
    palette,
};
use gpui::{prelude::*, *};

/// The mirror shows only the end of a long text.
const SEEN: usize = 48;
/// A field is usually drawn inside a box a little bigger than its text.
const EDGE: f32 = 14.;

pub(super) struct PageField {
    field: WeakEntity<TextInput>,
    /// What the mode was going to write before this.
    before: Purpose,
}

/// What had the focus when the controller pressed something, and where its pointer was.
#[derive(Clone)]
pub(super) struct Pressed {
    focus: Option<FocusHandle>,
    pointer: Option<Point<Pixels>>,
}

impl FullScreen {
    /// Opens the letters for the field of the page that has the focus.
    pub(super) fn write_on_page(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = input::focused(window, cx).filter(|_| self.over_page()) else {
            return false;
        };
        let before = self.search.purpose;
        self.search.begin_page(PageField { field: field.downgrade(), before });
        cx.notify();
        true
    }

    /// The same, unless the person prefers another keyboard.
    pub(super) fn answer_field(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        self.chooses_letters(cx) && self.write_on_page(window, cx)
    }

    pub(super) fn pressed_now(&self, window: &Window, cx: &App) -> Pressed {
        Pressed { focus: window.focused(cx), pointer: self.pad.pointer.place() }
    }

    /// Follows the page: a press of the controller that reached a field opens the letters, and
    /// they leave with the field.
    pub(super) fn settle_page_field(&mut self, window: &Window, cx: &mut Context<Self>) {
        let focused = input::focused(window, cx);
        if let Some(pressed) = self.pad.pressed.take()
            && let Some(field) = &focused
        {
            let arrived = window.focused(cx) != pressed.focus;
            let over = pressed.pointer.is_some_and(|place| field.read(cx).is_near(place, px(EDGE)));
            if arrived || over {
                self.answer_field(window, cx);
            }
        }
        if self.menu.is_none()
            && let Some(page) = &self.search.page
            && focused.is_none_or(|field| field != page.field)
        {
            self.search.leave_page();
        }
    }

    /// Writes `text` or, without it, erases.
    pub(super) fn type_on_page(&self, text: Option<String>, cx: &mut Context<Self>) {
        let key = match text.as_deref() {
            None => "backspace".into(),
            Some(" ") => "space".into(),
            Some(text) => text.to_lowercase(),
        };
        cx.emit(Event::Type(Keystroke { key, key_char: text, ..Default::default() }));
    }

    /// Enter ends a field of one line; in the others it would be one more line.
    pub(super) fn end_page_field(&mut self, cx: &mut Context<Self>) {
        let field = self.search.page.as_ref().and_then(|page| page.field.upgrade());
        self.search.leave_page();
        if field.is_some_and(|field| field.read(cx).rows == 0) {
            cx.emit(Event::Type(Keystroke { key: "enter".into(), ..Default::default() }));
        }
    }

    /// What the field says, over the letters that may be covering it.
    pub(super) fn page_mirror(&self, metrics: &Metrics, cx: &App) -> Option<Div> {
        let field = self.search.page.as_ref()?.field.upgrade()?;
        let colors = palette(cx);
        let (text, empty) = field.read(cx).seen();
        let text = text.replace('\n', " ");
        let count = text.chars().count();
        let end: String = text.chars().skip(count.saturating_sub(SEEN)).collect();
        let text = if count > SEEN { format!("…{end}") } else { end };
        Some(
            tools::plate(true, metrics, cx)
                .debug_selector(|| "full-screen-page-text".into())
                .child(
                    icon_colored("library-edit", rgb(colors.muted))
                        .flex_shrink_0()
                        .size(metrics.px(18.)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(rgb(if empty { colors.muted } else { colors.text }))
                        .child(text),
                ),
        )
    }
}

impl super::search::Search {
    fn begin_page(&mut self, page: PageField) {
        self.page = Some(page);
        self.purpose = Purpose::Page;
        self.letters = Some(FocusNav::default());
        self.small_letters();
    }

    /// Returns whether a field of a page was being written.
    pub(super) fn leave_page(&mut self) -> bool {
        let Some(page) = self.page.take() else {
            return false;
        };
        self.purpose = page.before;
        self.letters = None;
        true
    }
}
