//! The letters on the screen: a block of keys without loose ends, as wide in every row, where
//! the buttons of the controller that do the same as a key are drawn on it.
use super::{
    FullScreen,
    metrics::{CONTROL, HINTS, Metrics, SECTION, SMALL},
    search::Purpose,
};
use crate::{
    i18n::Translations,
    widgets::{focus_nav::Target, icons::icon_colored, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::navigation_sound::Tone;

const PREFIX: &str = "full-screen-letter-";
const FIRST: &str = "full-screen-letter-g";
const SPACE: &str = "full-screen-letter-space";
const ERASE: &str = "full-screen-letter-erase";
const CASE: &str = "full-screen-letter-case";
const DONE: &str = "full-screen-letter-done";
const SIGNS: &str = "full-screen-letter-signs";
const ACCENTS: &str = "full-screen-letter-accents";

/// Keys in each row, counted by the width of a letter.
const COLUMNS: f32 = 12.;
const ROWS: f32 = 5.;
const WIDTH: f32 = 62.;
const HEIGHT: f32 = 50.;
const GAP: f32 = 6.;
const PADDING: f32 = 16.;
/// In every sheet, beside the space.
const LAST: &str = "@:/";

/// What the keys have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Sheet {
    #[default]
    Letters,
    Signs,
    Accents,
}

impl Sheet {
    /// With 10, 12, 10 and 10 keys, which the wide ones complete. Each language has its letters
    /// among its texts, in the order that its keyboards have.
    fn rows(self, i18n: &Translations) -> [String; 4] {
        let signs = match self {
            Self::Letters => {
                let row = |key: &str| i18n.section("full-screen", key);
                return [
                    "1234567890".into(),
                    row("letters_top"),
                    row("letters_middle"),
                    row("letters_bottom"),
                ];
            }
            Self::Signs => ["1234567890", "#$%&*()+=[]|", "!\"';<>\\{}~", "^`°´¨€£,.?"],
            Self::Accents => ["1234567890", "áàâãéêíóôõúü", "èìòùëïöñºª", "«»¿¡§·…,.?"],
        };
        signs.map(Into::into)
    }

    /// The same key goes to a sheet and comes back.
    fn turn(&mut self, other: Self) {
        *self = if *self == other { Self::Letters } else { other };
    }
}

/// How the letters are written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Case {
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

/// What is drawn on a key.
enum Face {
    Letter(String),
    Word(String),
    Drawing(&'static str),
}

struct Key {
    id: String,
    face: Face,
    row: f32,
    column: f32,
    width: f32,
    /// The key of the hints that does the same.
    same: Option<&'static str>,
}

impl Key {
    fn area(&self, metrics: &Metrics) -> Bounds<Pixels> {
        let across = WIDTH + GAP;
        Bounds::new(
            point(metrics.px(self.column * across), metrics.px(self.row * (HEIGHT + GAP))),
            size(metrics.px(self.width * across - GAP), metrics.px(HEIGHT)),
        )
    }
}

impl FullScreen {
    /// Presses a key of the screen.
    pub(super) fn press_letter(&mut self, id: &str, cx: &mut Context<Self>) {
        let text = match id {
            DONE => return self.end_writing(cx),
            CASE => return self.search.case = self.search.case.next(),
            SIGNS => return self.search.sheet.turn(Sheet::Signs),
            ACCENTS => return self.search.sheet.turn(Sheet::Accents),
            ERASE => None,
            SPACE => Some(" ".to_owned()),
            id => {
                let letter = id.strip_prefix(PREFIX).unwrap_or_default();
                let text = self.search.case.write(letter);
                if self.search.case == Case::Once {
                    self.search.case = Case::Small;
                }
                Some(text)
            }
        };
        if self.search.purpose == Purpose::Page {
            self.type_on_page(text, cx);
            return;
        }
        let mut query = self.search.query(cx);
        match text {
            Some(text) => query.push_str(&text),
            None => {
                query.pop();
                self.search.begin_case(query.is_empty());
            }
        }
        self.search.set_text(query, cx);
    }

    /// Between small letters, one capital and all capitals.
    pub(super) fn turn_case(&mut self, cx: &mut Context<Self>) {
        self.press_letter(CASE, cx);
        self.sound(Tone::Move, cx);
    }

    pub(super) fn write_space(&mut self, cx: &mut Context<Self>) {
        self.press_letter(SPACE, cx);
        self.sound(Tone::Confirm, cx);
    }

    pub(super) fn erase_letter(&mut self, cx: &mut Context<Self>) {
        self.press_letter(ERASE, cx);
        self.sound(Tone::Back, cx);
    }

    fn keys(&self, i18n: &Translations) -> Vec<Key> {
        let (case, sheet) = (self.search.case, self.search.sheet);
        let text = |key: &str| i18n.section("full-screen", key);
        let letter = |letter: char, row: f32, column: f32| Key {
            id: format!("{PREFIX}{letter}"),
            face: Face::Letter(case.write(&letter.to_string())),
            row,
            column,
            width: 1.,
            same: None,
        };
        let wide = |id: &str, face, row, column, width, same| Key {
            id: id.to_owned(),
            face,
            row,
            column,
            width,
            same,
        };
        let mut keys = vec![];
        for (row, letters) in sheet.rows(i18n).iter().enumerate() {
            // The last row begins with the key of the capitals.
            let first = if row == 3 { 2. } else { 0. };
            let letters = letters.chars().enumerate();
            keys.extend(letters.map(|(at, it)| letter(it, row as f32, first + at as f32)));
        }
        keys.extend(LAST.chars().enumerate().map(|(at, it)| letter(it, 4., 9. + at as f32)));
        let shift = if case == Case::Capitals { "letters-shift-on" } else { "letters-shift" };
        let back = || Face::Word("ABC".into());
        let signs = if sheet == Sheet::Signs { back() } else { Face::Word("#+=".into()) };
        let accents = if sheet == Sheet::Accents { back() } else { Face::Word(text("letters_accents")) };
        let done = Face::Word(text(self.search.purpose.end()));
        keys.extend([
            wide(ERASE, Face::Drawing("letters-erase"), 0., 10., 2., Some("key_f")),
            wide(DONE, done, 2., 10., 2., None),
            wide(CASE, Face::Drawing(shift), 3., 0., 2., Some("key_q")),
            wide(SIGNS, signs, 4., 0., 2., None),
            wide(ACCENTS, accents, 4., 2., 2., None),
            wide(SPACE, Face::Drawing("letters-space"), 4., 4., 5., Some("key_e")),
        ]);
        keys
    }

    fn key_face(&self, key: &Key, lit: bool, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let held = key.id == CASE && self.search.case != Case::Small;
        let plain = matches!(key.face, Face::Letter(_));
        let ink = if lit {
            rgb(colors.background)
        } else if held || key.id == DONE {
            rgb(colors.accent)
        } else {
            rgb(colors.text)
        };
        let ground = if lit {
            accent
        } else if held || key.id == DONE {
            accent.opacity(0.18)
        } else if plain {
            Hsla::from(rgb(colors.text)).opacity(0.1)
        } else {
            Hsla::from(rgb(colors.text)).opacity(0.04)
        };
        // A glyph is only for who has the controller in the hands.
        let button = key.same.filter(|_| self.pad.in_use).and_then(super::pad::Glyph::of_key);
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(metrics.px(8.))
            .rounded(metrics.px(9.))
            .bg(ground)
            .text_color(ink)
            .font_weight(if plain { FontWeight::MEDIUM } else { FontWeight::SEMIBOLD })
            .text_size(metrics.px(if plain { SECTION + 1. } else { SMALL + 2. }))
            .map(|d| match &key.face {
                Face::Letter(text) | Face::Word(text) => d.child(text.clone()),
                Face::Drawing(name) => d.child(icon_colored(name, ink).size(metrics.px(24.))),
            })
            .children(button.map(|it| {
                let name = it.drawing(self.pad.style);
                icon_colored(name, Hsla::from(ink).opacity(0.7)).size(metrics.px(22.))
            }))
    }

    /// The keys, under what is being found or with the text that they write.
    pub(super) fn letters_layer(
        &mut self,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.search.letters.as_ref()?;
        let shell = self.shell.upgrade()?;
        let keys: Vec<_> = self
            .keys(&shell.read(cx).i18n)
            .into_iter()
            .map(|key| {
                let (id, area) = (key.id.clone().into(), key.area(metrics));
                (Target { id, group: "letters", area }, key)
            })
            .collect();
        let nav = self.search.letters.as_mut()?;
        let fresh = nav.current().is_none();
        nav.sync(keys.iter().map(|(target, _)| target.clone()).collect());
        if fresh {
            nav.focus(FIRST);
        }
        let focused = nav.current().map(|target| target.id.clone());
        let covered = self.menu.is_some();
        let keys: Vec<_> = keys
            .into_iter()
            .map(|(Target { id, area, .. }, key)| {
                let lit = !covered && focused.as_ref() == Some(&id);
                let face = self.key_face(&key, lit, metrics, cx);
                self.target(id, area, lit, 9., face, metrics, cx)
            })
            .collect();
        let text = (!self.search.purpose.searches()).then(|| {
            let field = self
                .page_mirror(metrics, cx)
                .unwrap_or_else(|| self.search_field(true, metrics, cx));
            div().h(metrics.px(CONTROL)).pb(metrics.px(GAP * 2.)).child(field)
        });
        let colors = palette(cx);
        let block = div()
            .w(metrics.px(COLUMNS * (WIDTH + GAP) - GAP))
            .children(text)
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(metrics.px(ROWS * (HEIGHT + GAP) - GAP))
                    .children(keys),
            );
        Some(
            div()
                .id("full-screen-letters")
                .debug_selector(|| "full-screen-letters".into())
                .occlude()
                .absolute()
                // A page has its hints at the top.
                .bottom(metrics.px(if self.visiting { 0. } else { HINTS }))
                .left_0()
                .w_full()
                .flex()
                .justify_center()
                .py(metrics.px(PADDING))
                .border_t_1()
                .border_color(rgb(colors.border))
                .bg(rgb(colors.background))
                .child(block)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{LAST, Sheet};
    use crate::i18n::Translations;
    use std::collections::BTreeSet;

    #[test]
    fn every_sheet_fills_the_block_and_has_each_key_once() {
        for language in ["pt-BR", "en"] {
            let i18n = Translations::new(language);
            for sheet in [Sheet::Letters, Sheet::Signs, Sheet::Accents] {
                let rows = sheet.rows(&i18n);
                let keys: Vec<_> =
                    rows.iter().flat_map(|row| row.chars()).chain(LAST.chars()).collect();
                let counts = rows.each_ref().map(|row| row.chars().count());
                assert_eq!(counts, [10, 12, 10, 10], "{language} {sheet:?}");
                let once: BTreeSet<_> = keys.iter().collect();
                assert_eq!(once.len(), keys.len(), "{language} {sheet:?}");
            }
        }
    }

    #[test]
    fn the_letters_follow_the_language() {
        let middle = |language| Sheet::Letters.rows(&Translations::new(language))[2].clone();
        assert!(middle("pt-BR").ends_with('ç'));
        assert!(!middle("en").contains('ç'));
    }
}
