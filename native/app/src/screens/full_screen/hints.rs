//! What the keys, or the buttons of the controller, do where the focus is.
use super::{
    FullScreen, game,
    metrics::{BODY, HINTS, MARGIN, Metrics, SMALL},
    pad::Glyph,
};
use crate::widgets::palette;
use gpui::{prelude::*, *};

/// A key and its action, as keys of the texts of the mode.
pub(super) type Hint = (&'static str, &'static str);

pub(super) const MENU: &[Hint] =
    &[("key_arrows", "move"), ("key_enter", "choose"), ("key_escape", "back")];

/// While the controller moves the pointer.
pub(super) const POINTER: &[Hint] = &[
    ("left_stick", "point"),
    ("key_enter", "click"),
    ("right_stick", "scroll"),
    ("key_escape", "back"),
    ("key_f10", "menu"),
];

impl FullScreen {
    /// The bar at the bottom of the screens of the mode.
    pub(super) fn hints(&self, metrics: &Metrics, cx: &App) -> Div {
        let hints = self.current_hints(cx);
        self.hint_row(&hints, metrics, cx)
            .debug_selector(|| "full-screen-hints".into())
            .absolute()
            .bottom_0()
            .left_0()
            .w_full()
            .h(metrics.px(HINTS))
            .px(metrics.px(MARGIN))
            .border_t_1()
            .border_color(palette(cx).line)
    }

    fn current_hints(&self, cx: &App) -> Vec<Hint> {
        if self.launching {
            return vec![("key_escape", "cancel")];
        }
        if self.menu.is_some() {
            return MENU.to_vec();
        }
        if self.search.letters.is_some() {
            return vec![
                ("key_arrows", "move"),
                ("key_enter", "choose"),
                ("key_f", "erase"),
                ("key_escape", "close"),
            ];
        }
        if self.search.typing {
            return vec![("key_enter", self.search.purpose.end()), ("key_escape", "back")];
        }
        let post = self.chosen_post().is_some();
        if self.side.is_some() && post {
            return vec![("key_enter", "choose"), ("key_f", "like"), ("key_escape", "close")];
        }
        if self.options.is_some() || self.side.is_some() {
            return vec![("key_enter", "choose"), ("key_escape", "close")];
        }
        let turned = self.card().map(|card| &card.nav);
        if let Some(nav) = self.game.as_ref().map(|game| &game.nav).or(turned) {
            let playing = nav.is(game::PLAY);
            let enter = if playing { self.play_hint(cx) } else { Some("choose") };
            return enter
                .map(|action| ("key_enter", action))
                .into_iter()
                .chain([
                    ("key_f", "favorite"),
                    ("key_escape", "back"),
                    ("key_f10", "menu"),
                    ("key_f11", "window"),
                ])
                .collect();
        }
        let rest = [("key_escape", "options"), ("key_f10", "menu"), ("key_f11", "window")];
        let mut hints = if self.library.focused_game().is_some() {
            vec![
                ("key_arrows", "move"),
                ("key_enter", "turn"),
                ("key_enter", "hold_to_play"),
                ("key_f", "favorite"),
            ]
        } else if post {
            vec![("key_arrows", "move"), ("key_enter", "open"), ("key_f", "like")]
        } else if self.on_person_to_add() {
            vec![("key_arrows", "move"), ("key_enter", "add_friend")]
        } else {
            vec![("key_enter", "choose")]
        };
        hints.extend(rest);
        hints
    }

    pub(super) fn hint_row(&self, hints: &[Hint], metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        let hints =
            hints.iter().filter_map(|(key, action)| Some((self.mark(key, metrics, cx)?, action)));
        div()
            .flex()
            .items_center()
            .gap(metrics.px(28.))
            .children(hints.map(|(mark, action)| {
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(metrics.px(10.))
                    .child(mark)
                    .child(
                        div()
                            .text_size(metrics.px(BODY))
                            .text_color(rgb(colors.muted))
                            .child(self.text(action, cx)),
                    )
            }))
    }

    /// The key, or the button of the controller when it is what is being used.
    pub(super) fn mark(&self, key: &str, metrics: &Metrics, cx: &App) -> Option<Div> {
        if !self.pad.in_use {
            return Some(self.key_cap(key, metrics, cx));
        }
        let ink = rgb(palette(cx).text);
        Some(Glyph::of_key(key)?.element(self.pad.style, ink, metrics))
    }

    fn key_cap(&self, key: &str, metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        div()
            .min_w(metrics.px(32.))
            .px(metrics.px(9.))
            .py(metrics.px(3.))
            .rounded(metrics.px(7.))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(colors.card2)
            .text_center()
            .text_size(metrics.px(SMALL))
            .font_weight(FontWeight::SEMIBOLD)
            .child(self.text(key, cx))
    }
}
