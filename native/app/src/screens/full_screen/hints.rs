//! What the keys do where the focus is.
use super::{
    FullScreen, game,
    metrics::{BODY, HINTS, MARGIN, Metrics, SMALL},
};
use crate::widgets::palette;
use gpui::{prelude::*, *};

/// A key and its action, as keys of the texts of the mode.
pub(super) type Hint = (&'static str, &'static str);

pub(super) const MENU: &[Hint] =
    &[("key_arrows", "move"), ("key_enter", "choose"), ("key_escape", "back")];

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
        if self.menu.is_some() {
            return MENU.to_vec();
        }
        if self.options.is_some() {
            return vec![("key_enter", "choose"), ("key_escape", "close")];
        }
        if let Some(game) = &self.game {
            let playing = game.nav.is(game::PLAY);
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
            vec![("key_arrows", "move"), ("key_enter", "open"), ("key_f", "favorite")]
        } else {
            vec![("key_enter", "choose")]
        };
        hints.extend(rest);
        hints
    }

    pub(super) fn hint_row(&self, hints: &[Hint], metrics: &Metrics, cx: &App) -> Div {
        let colors = palette(cx);
        div()
            .flex()
            .items_center()
            .gap(metrics.px(28.))
            .children(hints.iter().map(|(key, action)| {
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(metrics.px(10.))
                    .child(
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
                            .child(self.text(key, cx)),
                    )
                    .child(
                        div()
                            .text_size(metrics.px(BODY))
                            .text_color(rgb(colors.muted))
                            .child(self.text(action, cx)),
                    )
            }))
    }
}
