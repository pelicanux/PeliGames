//! The search of the games: a field for the keyboard and, for the controller, letters on the
//! screen. What is found changes with each letter.
use super::{
    FullScreen, input::Command,
    metrics::{HINTS, Metrics, SECTION, SMALL},
    tools,
};
use crate::widgets::{
    focus_nav::{Direction, FocusNav, Target},
    icons::icon_colored,
    input::TextInput,
    palette,
};
use gpui::{prelude::*, *};
use peligames_desktop::navigation_sound::Tone;

const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];
const PREFIX: &str = "full-screen-letter-";
const SPACE: &str = "full-screen-letter-space";
const ERASE: &str = "full-screen-letter-erase";
const DONE: &str = "full-screen-letter-done";
const KEY: f32 = 52.;
const GAP: f32 = 8.;
const PADDING: f32 = 18.;

pub(super) struct Search {
    field: Entity<TextInput>,
    /// The keyboard belongs to the field.
    pub typing: bool,
    /// The letters on the screen, while they are open.
    pub letters: Option<FocusNav>,
    cleared: bool,
}

impl Search {
    pub fn new(cx: &mut Context<FullScreen>) -> Self {
        let field = cx.new(|cx| {
            let mut field = TextInput::new("", cx);
            field.compact_chrome = true;
            field.set_max_len(Some(80));
            field
        });
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        Self { field, typing: false, letters: None, cleared: false }
    }

    pub fn query(&self, cx: &App) -> String {
        if self.cleared { String::new() } else { self.field.read(cx).content.to_string() }
    }

    /// Forgets what was searched. The field follows when it is drawn.
    pub fn clear(&mut self) {
        self.cleared = true;
        self.typing = false;
        self.letters = None;
    }

    pub fn settle(&mut self, metrics: &Metrics, placeholder: String, cx: &mut App) {
        let clear = std::mem::take(&mut self.cleared);
        let size = metrics.of(SMALL + 1.);
        self.field.update(cx, |field, cx| {
            if clear {
                field.clear(cx);
            }
            field.compact_font_size = size;
            field.compact_line_height = Some(size * 1.4);
            field.set_placeholder(placeholder, cx);
        });
    }

    pub fn focus(&self, cx: &App) -> FocusHandle {
        self.field.focus_handle(cx)
    }
}

impl FullScreen {
    /// Starts a search from what was used to ask for it.
    pub(super) fn begin_search(&mut self) {
        if self.pad.in_use {
            self.search.letters = Some(FocusNav::default());
        } else {
            self.search.typing = true;
        }
    }

    /// A key while the field has the keyboard. Returns whether it was for the mode.
    pub(super) fn key_while_typing(&mut self, command: Option<Command>, cx: &mut Context<Self>) -> bool {
        let query = !self.search.query(cx).is_empty();
        match command {
            Some(Command::Back) if query => self.search.clear(),
            Some(Command::Back) => self.search.typing = false,
            Some(Command::Confirm | Command::Move(Direction::Down)) => {
                self.search.typing = false;
                self.library.focus_first();
            }
            Some(Command::Menu | Command::Leave) => {
                self.search.typing = false;
                return false;
            }
            _ => return true,
        }
        cx.stop_propagation();
        self.sound(if command == Some(Command::Back) { Tone::Back } else { Tone::Move }, cx);
        cx.notify();
        true
    }

    pub(super) fn search_field(&self, focused: bool, metrics: &Metrics, cx: &App) -> Div {
        let muted = rgb(palette(cx).muted);
        tools::plate(focused || self.search.typing, metrics, cx)
            .child(icon_colored("search", muted).flex_shrink_0().size(metrics.px(18.)))
            .child(div().flex_1().min_w_0().child(self.search.field.clone()))
    }

    /// Presses a letter of the screen.
    pub(super) fn press_letter(&mut self, id: &str, cx: &mut Context<Self>) {
        let mut query = self.search.query(cx);
        match id {
            DONE => {
                self.search.letters = None;
                self.library.focus_first();
                return;
            }
            ERASE => drop(query.pop()),
            SPACE => query.push(' '),
            id => query.push_str(id.strip_prefix(PREFIX).unwrap_or_default()),
        }
        self.search.field.update(cx, |field, cx| field.set_content(query, cx));
    }

    pub(super) fn erase_letter(&mut self, cx: &mut Context<Self>) {
        self.press_letter(ERASE, cx);
        self.sound(Tone::Back, cx);
    }

    /// The letters, under the games that are being found.
    pub(super) fn letters_layer(
        &mut self,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.search.letters.as_ref()?;
        let width = 10. * KEY + 9. * GAP;
        let mut keys = vec![];
        for (row, letters) in LETTERS.iter().enumerate() {
            let left = (width - letters.len() as f32 * (KEY + GAP) + GAP) / 2.;
            keys.extend(letters.chars().enumerate().map(|(column, letter)| {
                let left = left + column as f32 * (KEY + GAP);
                (format!("{PREFIX}{letter}"), letter.to_uppercase().to_string(), (row, left, KEY))
            }));
        }
        let third = (width - 2. * GAP) / 3.;
        let words = [(ERASE, "erase"), (SPACE, "space"), (DONE, "see_games")];
        keys.extend(words.into_iter().enumerate().map(|(index, (id, label))| {
            let left = index as f32 * (third + GAP);
            (id.to_owned(), self.text(label, cx), (LETTERS.len(), left, third))
        }));
        let keys: Vec<_> = keys
            .into_iter()
            .map(|(id, label, (row, left, width))| {
                let area = Bounds::new(
                    point(metrics.px(left), metrics.px(row as f32 * (KEY + GAP))),
                    size(metrics.px(width), metrics.px(KEY)),
                );
                (Target { id: id.into(), group: "letters", area }, label)
            })
            .collect();
        let nav = self.search.letters.as_mut()?;
        let fresh = nav.current().is_none();
        nav.sync(keys.iter().map(|(target, _)| target.clone()).collect());
        if fresh {
            nav.focus("full-screen-letter-g");
        }
        let focused = nav.current().map(|target| target.id.clone());
        let covered = self.menu.is_some();
        let colors = palette(cx);
        let keys: Vec<_> = keys
            .into_iter()
            .map(|(Target { id, area, .. }, label)| {
                let lit = !covered && focused.as_ref() == Some(&id);
                let face = div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(metrics.px(10.))
                    .border_1()
                    .border_color(rgb(colors.border))
                    .bg(rgb(colors.surface))
                    .text_size(metrics.px(if label.len() > 1 { SMALL + 1. } else { SECTION }))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label);
                self.target(id, area, lit, 10., face, metrics, cx)
            })
            .collect();
        let rows = LETTERS.len() as f32 + 1.;
        Some(
            div()
                .absolute()
                .bottom(metrics.px(HINTS))
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("full-screen-letters")
                        .debug_selector(|| "full-screen-letters".into())
                        .occlude()
                        .p(metrics.px(PADDING))
                        .rounded_t(metrics.px(24.))
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.background))
                        .child(
                            div()
                                .relative()
                                .w(metrics.px(width))
                                .h(metrics.px(rows * (KEY + GAP) - GAP))
                                .children(keys),
                        ),
                )
                .into_any_element(),
        )
    }
}
