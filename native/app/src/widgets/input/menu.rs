//! What the right button of the mouse opens over any field, and what two and three clicks select.
use super::{Copy, Cut, Paste, SelectAll, TextInput};
use crate::{
    i18n::Translations,
    widgets::{icons::icon_colored, palette},
};
use gpui::{prelude::*, *};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// Over what a dialog has, which is where some fields are.
const ABOVE: usize = 1600;

/// The names of what the menu does, in the language of the person.
struct Names([SharedString; 4]);
impl Global for Names {}

pub fn name_menu(i18n: &Translations, cx: &mut App) {
    let names = ["cut", "copy", "paste", "select_all"];
    cx.set_global(Names(names.map(|name| i18n.section("text-field", name).into())));
}

pub(super) struct Menu {
    at: Point<Pixels>,
    can_paste: bool,
}

impl TextInput {
    pub(super) fn open_menu(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        self.focus_handle.focus(window);
        let place = self.index_for_mouse_position(event.position);
        let chosen = &self.selected_range;
        // What is selected under the mouse is what the menu is for.
        if !self.read_only && !(chosen.start <= place && place <= chosen.end) {
            self.move_to(place, cx);
        }
        self.drag = Default::default();
        self.menu = Some(Menu {
            at: event.position,
            can_paste: !self.read_only && cx.read_from_clipboard().is_some(),
        });
        cx.notify();
    }

    /// Selects the word at `place` or, with `all`, its line.
    pub(super) fn select_around(&mut self, place: usize, all: bool, cx: &mut Context<Self>) {
        self.selection_reversed = false;
        self.selected_range = if self.masked {
            0..self.content.len()
        } else if all {
            line_at(&self.content, place)
        } else {
            word_at(&self.content, place)
        };
        cx.notify();
    }

    pub(super) fn menu(&self, cx: &Context<Self>) -> Option<Deferred> {
        let Menu { at, can_paste } = *self.menu.as_ref()?;
        let colors = palette(cx);
        let chosen = !self.selected_range.is_empty() && !self.masked;
        let names = cx.try_global::<Names>().map(|names| names.0.clone()).unwrap_or_default();
        let [cut, copy, paste, all] = names;
        let scale = self.compact_font_size.max(13.) / 14.;
        let line = |id: &'static str, icon: &str, name: SharedString, ready: bool| {
            let accent = Hsla::from(rgb(colors.accent));
            let ink = Hsla::from(rgb(colors.text)).opacity(if ready { 1. } else { 0.4 });
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex()
                .items_center()
                .gap(px(10. * scale))
                .h(px(34. * scale))
                .px(px(10. * scale))
                .rounded(px(8.))
                .text_color(ink)
                .when(ready, |d| d.cursor_pointer().hover(move |d| d.bg(accent.opacity(0.24))))
                .child(icon_colored(icon, ink).size(px(15. * scale)))
                .child(name)
        };
        let does =
            |line: Stateful<Div>, ready, act: fn(&mut Self, &mut Window, &mut Context<Self>)| {
                line.when(ready, |d| {
                    d.on_click(cx.listener(move |field, _, window, cx| {
                        cx.stop_propagation();
                        field.menu = None;
                        act(field, window, cx);
                        cx.notify();
                    }))
                })
            };
        let can_cut = chosen && !self.read_only;
        let can_select = !self.content.is_empty();
        let panel = div()
            .id("field-menu")
            .debug_selector(|| "field-menu".into())
            .occlude()
            .cursor_default()
            .w(px(190. * scale))
            .p(px(5.))
            .rounded(px(12.))
            .border_1()
            .border_color(colors.line)
            .bg(rgb(colors.surface))
            .font_family(crate::widgets::typography::BODY)
            .text_size(px(13. * scale))
            .line_height(px(18. * scale))
            .shadow(vec![BoxShadow {
                color: black().opacity(0.5),
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
            }])
            .on_mouse_down_out(cx.listener(|field, _, _, cx| {
                field.menu = None;
                cx.notify();
            }))
            .when(!self.read_only, |d| {
                d.child(does(
                    line("field-cut", "field-cut", cut, can_cut),
                    can_cut,
                    |field, window, cx| {
                        field.cut(&Cut, window, cx);
                    },
                ))
            })
            .child(does(
                line("field-copy", "library-copy", copy, chosen),
                chosen,
                |field, window, cx| {
                    field.copy(&Copy, window, cx);
                },
            ))
            .when(!self.read_only, |d| {
                d.child(does(
                    line("field-paste", "field-paste", paste, can_paste),
                    can_paste,
                    |field, window, cx| {
                        field.paste(&Paste, window, cx);
                    },
                ))
            })
            .child(does(
                line("field-select-all", "field-select-all", all, can_select),
                can_select,
                |field, window, cx| {
                    field.select_all(&SelectAll, window, cx);
                },
            ));
        let floating = anchored().position(at).snap_to_window_with_margin(px(8.));
        Some(deferred(floating.child(panel)).with_priority(ABOVE))
    }
}

/// The word at `place`, or the one that ends there.
fn word_at(text: &str, place: usize) -> Range<usize> {
    let words = || text.split_word_bound_indices().map(|(at, word)| (at..at + word.len(), word));
    let blank = |word: &str| word.chars().all(char::is_whitespace);
    let here = words().find(|(range, word)| range.contains(&place) && !blank(word));
    let before = || words().find(|(range, word)| range.end == place && !blank(word));
    let any = || words().find(|(range, _)| range.contains(&place));
    here.or_else(before).or_else(any).map_or(place..place, |(range, _)| range)
}

fn line_at(text: &str, place: usize) -> Range<usize> {
    let start = text[..place].rfind('\n').map_or(0, |at| at + 1);
    let end = text[place..].find('\n').map_or(text.len(), |at| place + at);
    start..end
}

#[cfg(test)]
mod tests {
    use super::{line_at, word_at};

    #[test]
    fn a_word_and_a_line_are_found_from_any_of_their_letters() {
        let text = "Olá, coração do mar\nfim";
        let word = |place: usize| &text[word_at(text, place)];
        assert_eq!(word(0), "Olá");
        let heart = text.find("coração").unwrap();
        assert_eq!(word(heart), "coração");
        assert_eq!(word(heart + "coração".len()), "coração", "right after its last letter");
        assert_eq!(word(text.len()), "fim");
        assert_eq!(word_at("", 0), 0..0);
        assert_eq!(&text[line_at(text, heart)], "Olá, coração do mar");
        assert_eq!(&text[line_at(text, text.len())], "fim");
    }
}
