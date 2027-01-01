//! What is written in the mode: a field for the keyboard and, for the controller, letters on the
//! screen. A search finds with each letter; the texts of the community wait for the end.
use super::{
    FullScreen,
    input::Command,
    metrics::{CONTROL, HINTS, Metrics, SECTION, SMALL},
    page_field::PageField,
    tools,
};
use crate::widgets::{
    focus_nav::{Direction, FocusNav, Target},
    icons::icon_colored,
    input::TextInput,
    palette,
};
use gpui::{prelude::*, *};
use peligames_desktop::{matrix::chat::POST_LETTERS, navigation_sound::Tone};

const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl", "zxcvbnm"];
const ACCENTS: &str = "áãçéêíóõú";
const SIGNS: &str = "@:._-,!?";
/// Of paths, addresses and launch options.
const MORE_SIGNS: &str = "=%/\\;\"'+&#";
const PREFIX: &str = "full-screen-letter-";
const SPACE: &str = "full-screen-letter-space";
const ERASE: &str = "full-screen-letter-erase";
const CASE: &str = "full-screen-letter-case";
const DONE: &str = "full-screen-letter-done";
const KEY: f32 = 52.;
const GAP: f32 = 8.;
const PADDING: f32 = 18.;

/// What is being written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Purpose {
    #[default]
    Games,
    /// Someone to be a friend.
    People,
    /// What a new post says.
    Post,
    /// The game of a new post.
    Tag,
    Comment,
    /// A comment that was already sent.
    Edit,
    /// A field of a screen of the window; see `page_field`.
    Page,
}

impl Purpose {
    fn searches(self) -> bool {
        matches!(self, Self::Games | Self::People)
    }

    /// How many letters it may have.
    fn longest(self) -> usize {
        match self {
            Self::Games | Self::People | Self::Tag => 80,
            Self::Post => POST_LETTERS,
            Self::Comment | Self::Edit | Self::Page => 500,
        }
    }

    /// A search finds the same with small and capital letters.
    pub fn has_capitals(self) -> bool {
        !self.searches() && self != Self::Tag
    }

    /// The key of the text that the empty field shows.
    pub fn placeholder(self) -> &'static str {
        match self {
            Self::Games | Self::Tag => "search_games",
            Self::People => "search_people",
            Self::Post => "write_post",
            Self::Comment | Self::Edit | Self::Page => "write_comment",
        }
    }

    /// What ending does.
    pub fn end(self) -> &'static str {
        match self {
            Self::Games => "see_games",
            Self::People => "see_people",
            Self::Post | Self::Tag | Self::Page => "done",
            Self::Comment => "send",
            Self::Edit => "save",
        }
    }

    fn rows(self) -> Vec<&'static str> {
        let more: &[&str] = match self {
            Self::Games | Self::Tag => &[],
            Self::People => &[SIGNS],
            Self::Post | Self::Comment | Self::Edit => &[ACCENTS, SIGNS],
            Self::Page => &[ACCENTS, SIGNS, MORE_SIGNS],
        };
        LETTERS.iter().chain(more).copied().collect()
    }
}

/// How the letters on the screen are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Case {
    #[default]
    Small,
    /// Only the next one is a capital.
    Once,
    Capitals,
}

impl Case {
    fn next(self) -> Self {
        match self {
            Self::Small => Self::Once,
            Self::Once => Self::Capitals,
            Self::Capitals => Self::Small,
        }
    }

    fn write(self, letter: &str) -> String {
        if self == Self::Small { letter.to_owned() } else { letter.to_uppercase() }
    }
}

pub(super) struct Search {
    pub purpose: Purpose,
    field: Entity<TextInput>,
    /// The keyboard belongs to the field.
    pub typing: bool,
    /// The letters on the screen, while they are open.
    pub letters: Option<FocusNav>,
    /// The field of a page that the letters write in.
    pub page: Option<PageField>,
    case: Case,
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
        Self {
            purpose: Purpose::Games,
            field,
            typing: false,
            letters: None,
            page: None,
            case: Case::Small,
            cleared: false,
        }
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

    /// Goes back to be the search of the games, empty.
    pub fn reset(&mut self) {
        self.clear();
        self.purpose = Purpose::Games;
    }

    /// Whether `purpose` is being written now.
    pub fn writes(&self, purpose: Purpose) -> bool {
        self.purpose == purpose && (self.typing || self.letters.is_some())
    }

    pub fn small_letters(&mut self) {
        self.case = Case::Small;
    }

    /// A text begins with a capital, as the person would write it.
    fn begin_case(&mut self, empty: bool) {
        if self.purpose.has_capitals() && empty && self.case == Case::Small {
            self.case = Case::Once;
        }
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
    /// Starts to write after `text`, with what was used to ask for it.
    pub(super) fn begin_writing(&mut self, purpose: Purpose, text: String, cx: &mut Context<Self>) {
        let letters = self.chooses_letters(cx);
        let search = &mut self.search;
        search.cleared = false;
        search.purpose = purpose;
        search.case = Case::Small;
        search.begin_case(text.is_empty());
        search.field.update(cx, |field, cx| {
            field.set_max_len(Some(purpose.longest()));
            field.set_content(text, cx);
        });
        if self.pad.in_use && letters {
            search.letters = Some(FocusNav::default());
        } else {
            search.typing = true;
        }
    }

    /// Whether the controller writes with the letters on the screen.
    pub(super) fn chooses_letters(&self, cx: &App) -> bool {
        let shell = self.shell.upgrade();
        shell.is_some_and(|shell| shell.read(cx).preferences.full_screen.letters)
    }

    /// What is written is ready.
    fn end_writing(&mut self, cx: &mut Context<Self>) {
        if self.search.purpose == Purpose::Page {
            return self.end_page_field(cx);
        }
        self.search.typing = false;
        self.search.letters = None;
        match self.search.purpose {
            Purpose::Games => self.library.focus_first(),
            Purpose::People => self.library.nav = FocusNav::default(),
            Purpose::Post | Purpose::Tag => self.keep_text(cx),
            Purpose::Comment => {
                self.keep_text(cx);
                self.send_comment(cx);
            }
            Purpose::Edit => {
                self.keep_text(cx);
                self.send_edit(cx);
            }
            Purpose::Page => {}
        }
    }

    /// Leaves the field for something else. What was being written for the community waits there.
    pub(super) fn keep_text(&mut self, cx: &mut Context<Self>) {
        let purpose = self.search.purpose;
        if !purpose.searches() {
            let text = self.search.query(cx).trim().to_owned();
            self.community.keep(purpose, text);
            self.search.reset();
        }
        self.search.typing = false;
    }

    /// Stops writing. Returns whether it was being done.
    pub(super) fn stop_writing(&mut self) -> bool {
        if self.search.leave_page() {
            return true;
        }
        let writing = self.search.letters.take().is_some() || self.search.typing;
        self.search.typing = false;
        if writing && self.search.purpose == Purpose::Edit {
            self.community.leave_edit();
        }
        if writing && !self.search.purpose.searches() {
            self.search.reset();
        }
        writing
    }

    /// Stops writing because the person went back. What was written about a post waits in its
    /// field, which is in focus to be opened again.
    pub(super) fn close_writing(&mut self, cx: &mut Context<Self>) -> bool {
        let waits = matches!(self.search.purpose, Purpose::Comment | Purpose::Post | Purpose::Tag);
        if waits && self.search.writes(self.search.purpose) {
            self.search.letters = None;
            if self.search.purpose == Purpose::Comment {
                self.focus_comment();
            }
            self.keep_text(cx);
            return true;
        }
        self.stop_writing()
    }

    /// Changes between the letters on the screen and another keyboard, with the same text.
    pub(super) fn turn_letters(&mut self, cx: &mut Context<Self>) {
        let search = &mut self.search;
        if search.letters.take().is_some() {
            search.typing = true;
        } else if std::mem::take(&mut search.typing) {
            search.letters = Some(FocusNav::default());
        } else {
            return;
        }
        self.sound(Tone::Confirm, cx);
        cx.notify();
    }

    /// Something written with another keyboard, which can be the one that Steam shows, while the
    /// letters are open: they leave and it goes on from there.
    pub(super) fn letter_of_keyboard(
        &mut self,
        event: &KeyDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let stroke = &event.keystroke;
        let held = &stroke.modifiers;
        // The space confirms what is in focus.
        let command = held.control || held.alt || held.platform || stroke.key == "space";
        let letter = stroke.key_char.as_ref().filter(|text| !text.chars().any(char::is_control));
        let Some(letter) = letter.filter(|_| !command && self.search.letters.is_some()) else {
            return false;
        };
        let text = self.search.query(cx) + letter;
        self.search.letters = None;
        self.search.typing = true;
        self.search.field.update(cx, |field, cx| field.set_content(text, cx));
        cx.notify();
        true
    }

    /// A key while the field has the keyboard. Returns whether it was for the mode.
    pub(super) fn key_while_typing(
        &mut self,
        command: Option<Command>,
        cx: &mut Context<Self>,
    ) -> bool {
        let searches = self.search.purpose.searches();
        let query = searches && !self.search.query(cx).is_empty();
        match command {
            Some(Command::Back) if query => self.search.clear(),
            Some(Command::Back) => drop(self.close_writing(cx)),
            Some(Command::Letters | Command::Favorite) => {
                self.turn_letters(cx);
                cx.stop_propagation();
                return true;
            }
            Some(Command::Confirm) => self.end_writing(cx),
            Some(Command::Move(Direction::Down)) if searches => self.end_writing(cx),
            Some(Command::Menu | Command::Leave) => {
                self.keep_text(cx);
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
        let icon = if !self.search.purpose.has_capitals() { "search" } else { "library-edit" };
        tools::plate(focused || self.search.typing, metrics, cx)
            .child(icon_colored(icon, muted).flex_shrink_0().size(metrics.px(18.)))
            .child(div().flex_1().min_w_0().child(self.search.field.clone()))
    }

    /// Presses a letter of the screen.
    pub(super) fn press_letter(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.search.purpose == Purpose::Page {
            return self.press_page_letter(id, cx);
        }
        let mut query = self.search.query(cx);
        match id {
            DONE => return self.end_writing(cx),
            CASE => return self.search.case = self.search.case.next(),
            ERASE => {
                query.pop();
                self.search.begin_case(query.is_empty());
            }
            SPACE => query.push(' '),
            id => {
                let letter = id.strip_prefix(PREFIX).unwrap_or_default();
                query.push_str(&self.search.case.write(letter));
                if self.search.case == Case::Once {
                    self.search.case = Case::Small;
                }
            }
        }
        self.search.field.update(cx, |field, cx| field.set_content(query, cx));
    }

    fn press_page_letter(&mut self, id: &str, cx: &mut Context<Self>) {
        match id {
            DONE => self.end_writing(cx),
            CASE => self.search.case = self.search.case.next(),
            ERASE => self.type_on_page("backspace", None, cx),
            SPACE => self.type_on_page("space", Some(" ".into()), cx),
            id => {
                let letter = id.strip_prefix(PREFIX).unwrap_or_default();
                self.type_on_page(letter, Some(self.search.case.write(letter)), cx);
                if self.search.case == Case::Once {
                    self.search.case = Case::Small;
                }
            }
        }
    }

    /// Between small letters, one capital and all capitals.
    pub(super) fn turn_case(&mut self, cx: &mut Context<Self>) {
        if self.search.purpose.has_capitals() {
            self.press_letter(CASE, cx);
            self.sound(Tone::Move, cx);
        }
    }

    pub(super) fn erase_letter(&mut self, cx: &mut Context<Self>) {
        self.press_letter(ERASE, cx);
        self.sound(Tone::Back, cx);
    }

    /// The letters, under what is being found or with the text that they write.
    pub(super) fn letters_layer(
        &mut self,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.search.letters.as_ref()?;
        let width = 10. * KEY + 9. * GAP;
        let mut keys = vec![];
        let (purpose, case) = (self.search.purpose, self.search.case);
        let rows = purpose.rows();
        for (row, letters) in rows.iter().enumerate() {
            let left = (width - letters.chars().count() as f32 * (KEY + GAP) + GAP) / 2.;
            keys.extend(letters.chars().enumerate().map(|(column, letter)| {
                let left = left + column as f32 * (KEY + GAP);
                (format!("{PREFIX}{letter}"), case.write(&letter.to_string()), (row, left, KEY))
            }));
        }
        let words = [(ERASE, "erase"), (SPACE, "space"), (DONE, purpose.end())];
        let words = purpose.has_capitals().then_some((CASE, "capitals")).into_iter().chain(words);
        let words: Vec<_> = words.collect();
        let count = words.len() as f32;
        let wide = (width - (count - 1.) * GAP) / count;
        keys.extend(words.into_iter().enumerate().map(|(index, (id, label))| {
            let left = index as f32 * (wide + GAP);
            (id.to_owned(), self.text(label, cx), (rows.len(), left, wide))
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
        let accent = Hsla::from(rgb(colors.accent));
        let keys: Vec<_> = keys
            .into_iter()
            .map(|(Target { id, area, .. }, label)| {
                let lit = !covered && focused.as_ref() == Some(&id);
                let case = if id == CASE { case } else { Case::Small };
                let face = div()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(metrics.px(10.))
                    .border_1()
                    .border_color(rgb(colors.border))
                    .bg(rgb(colors.surface))
                    .text_size(metrics.px(if label.chars().count() > 1 {
                        SMALL + 1.
                    } else {
                        SECTION
                    }))
                    .font_weight(FontWeight::SEMIBOLD)
                    // Lit for the next letter and full while it stays.
                    .when(case == Case::Once, |d| {
                        d.border_color(accent).text_color(accent).bg(accent.opacity(0.14))
                    })
                    .when(case == Case::Capitals, |d| {
                        d.border_color(accent).text_color(rgb(colors.background)).bg(accent)
                    })
                    .child(label);
                self.target(id, area, lit, 10., face, metrics, cx)
            })
            .collect();
        let rows = rows.len() as f32 + 1.;
        let text = (!purpose.searches()).then(|| {
            let field = self
                .page_mirror(metrics, cx)
                .unwrap_or_else(|| self.search_field(true, metrics, cx));
            div().h(metrics.px(CONTROL)).pb(metrics.px(GAP)).child(field)
        });
        Some(
            div()
                .absolute()
                // A page has its hints at the top.
                .bottom(metrics.px(if self.visiting { 0. } else { HINTS }))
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
                        .children(text)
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
