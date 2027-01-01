//! What the keys, or the buttons of the controller, do where the focus is.
use super::{
    FullScreen, game,
    input::Command,
    metrics::{BODY, HINTS, MARGIN, Metrics, SMALL},
    pad::Glyph,
};
use crate::widgets::{dialog::backdrop_blur, palette};
use gpui::{prelude::*, *};

/// A key and its action, as keys of the texts of the mode.
pub(super) type Hint = (&'static str, &'static str);

pub(super) const MENU: &[Hint] =
    &[("key_arrows", "move"), ("key_enter", "choose"), ("key_escape", "back")];

/// With the letters on the screen.
pub(super) const LETTERS: &[Hint] = &[
    ("key_arrows", "move"),
    ("key_enter", "choose"),
    ("key_f", "erase"),
    ("key_q", "capitals"),
    ("key_escape", "close"),
];

/// While the controller moves the pointer.
pub(super) const POINTER: &[Hint] = &[
    ("left_stick", "point"),
    ("key_enter", "click"),
    ("right_stick", "scroll"),
    ("key_escape", "back"),
    ("key_f10", "menu"),
];

/// Around a hint that can be pressed.
const ROOM: f32 = 8.;

/// What pressing a key of the hints does. The arrows only show what they are for.
fn command(key: &str) -> Option<Command> {
    Some(match key {
        "key_enter" => Command::Confirm,
        "key_escape" => Command::Back,
        "key_f" => Command::Favorite,
        "key_f2" => Command::Letters,
        "key_q" => Command::Title { backwards: true },
        "key_f10" => Command::Menu,
        "key_f11" => Command::Leave,
        _ => return None,
    })
}

impl FullScreen {
    /// The bar at the bottom of the screens of the mode.
    pub(super) fn hints(&self, metrics: &Metrics, cx: &mut Context<Self>) -> Div {
        let hints: Vec<_> = self
            .current_hints(cx)
            .into_iter()
            .filter_map(|hint| self.hint_button(hint, metrics, cx))
            .collect();
        div()
            .flex()
            .items_center()
            // Each one has room of its own, for the light of the mouse.
            .gap(metrics.px(28. - 2. * ROOM))
            .children(hints)
            .debug_selector(|| "full-screen-hints".into())
            .absolute()
            .bottom_0()
            .left_0()
            .w_full()
            .h(metrics.px(HINTS))
            .px(metrics.px(MARGIN - ROOM))
            // What is behind does not mix with the texts.
            .backdrop_blur(backdrop_blur(cx))
            .bg(Hsla::from(rgb(palette(cx).background)).opacity(0.45))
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
            let capitals = self.search.purpose.has_capitals();
            let all = LETTERS.iter().copied();
            return all.filter(|hint| capitals || hint.1 != "capitals").collect();
        }
        if self.search.typing {
            // The same button that erases with them.
            let letters = if self.pad.in_use { "key_f" } else { "key_f2" };
            return vec![
                ("key_enter", self.search.purpose.end()),
                (letters, "screen_letters"),
                ("key_escape", "back"),
            ];
        }
        let post = self.chosen_post().is_some();
        if self.side.is_some() && post {
            return vec![("key_enter", "choose"), ("key_f", "like"), ("key_escape", "close")];
        }
        if self.options.is_some() || self.side.is_some() {
            return vec![("key_enter", "choose"), ("key_escape", "close")];
        }
        if let Some(card) = self.card() {
            let enter = if card.nav.is(game::PLAY) {
                self.play_hint(cx)
            } else if card.nav.is(game::MODS) {
                self.mods_hint(cx)
            } else {
                Some("choose")
            };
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
        let hints = hints.iter().filter_map(|&hint| self.hint(hint, metrics, cx));
        div().flex().items_center().gap(metrics.px(28.)).children(hints)
    }

    fn hint(&self, (key, action): Hint, metrics: &Metrics, cx: &App) -> Option<Div> {
        Some(
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(metrics.px(10.))
                .child(self.mark(key, metrics, cx)?)
                .child(
                    div()
                        .text_size(metrics.px(BODY))
                        .text_color(rgb(palette(cx).muted))
                        .child(self.text(action, cx)),
                ),
        )
    }

    /// A hint that does with the mouse what its key does.
    fn hint_button(
        &self,
        hint: Hint,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let face = self.hint(hint, metrics, cx)?.px(metrics.px(ROOM));
        let (key, action) = hint;
        let Some(command) = command(key) else {
            return Some(face.into_any_element());
        };
        let accent = Hsla::from(rgb(palette(cx).accent));
        let id = SharedString::from(format!("full-screen-hint-{action}"));
        let selector = id.to_string();
        let button = face
            .id(id)
            .debug_selector(move || selector)
            .py(metrics.px(3.))
            .rounded(metrics.px(8.))
            .cursor_pointer()
            .hover(|d| d.bg(accent.opacity(0.14)))
            .active(|d| d.bg(accent.opacity(0.26)));
        Some(if action == "hold_to_play" {
            // It is held here too.
            let release =
                |s: &mut Self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>| {
                    s.release_key(cx);
                };
            button
                .on_mouse_down(MouseButton::Left, cx.listener(|s, _, _, cx| s.press_confirm(cx)))
                .on_mouse_up(MouseButton::Left, cx.listener(release))
                .on_mouse_up_out(MouseButton::Left, cx.listener(release))
                .into_any_element()
        } else {
            button
                .on_click(cx.listener(move |s, _, _, cx| s.command(command, cx)))
                .into_any_element()
        })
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
