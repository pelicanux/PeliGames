//! The list under the field of the name.
use super::{Found, GameSuggestions};
use crate::{
    screens::library::artwork::artwork,
    state::Shell,
    widgets::{icons::icon, palette, scrollbar::vertical_scrollbar, selection},
};
use gpui::{prelude::*, *};

const COVER: (f32, f32) = (30., 45.);
const ROW: f32 = COVER.1 + 8.;
/// The other games are reached by scrolling.
const VISIBLE: usize = 5;

impl Shell {
    /// The field of the name with its list.
    pub(crate) fn suggested_name_field(&self, field: Stateful<Div>, cx: &mut Context<Self>) -> Div {
        let state = self.game_suggestions.read(cx);
        let anchor = selection::anchor_tracker(state.field.clone());
        let list = state.open.then(|| self.suggestions_list(cx));
        div()
            .relative()
            .w_full()
            .min_w_0()
            .on_key_down(cx.listener(|shell, event: &KeyDownEvent, _, cx| {
                let handled = shell
                    .game_suggestions
                    .update(cx, |state, cx| state.key(&event.keystroke.key, cx));
                if handled {
                    cx.stop_propagation();
                }
            }))
            .child(anchor)
            .child(field)
            .children(list)
    }

    fn suggestions_list(&self, cx: &mut Context<Self>) -> Deferred {
        let state = self.game_suggestions.read(cx);
        let scroll = state.scroll.clone();
        let more = state.games().len() > VISIBLE;
        let scrollbar = more.then(|| {
            let held = scroll.clone();
            vertical_scrollbar(
                "game-suggestions-scroll",
                &scroll,
                0.,
                |_, _, _| {},
                move |_, y, _| held.clone().start_thumb_drag(y),
                self.preferences.reduce_motion,
                cx,
            )
        });
        let cx = &*cx;
        let state = self.game_suggestions.read(cx);
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let text = |key: &str| self.i18n.section("game-suggestions", key);
        let message = match &state.found {
            Found::Searching => Some(text("searching")),
            Found::Failed => Some(text("failed")),
            Found::Games(games) if games.is_empty() => Some(text("nothing")),
            _ => None,
        };
        let focus = Hsla::from(rgb(colors.accent)).opacity(0.22);
        let row = move |id: SharedString| {
            div()
                .id(id)
                .tab_index(0)
                .focus(move |row| row.bg(focus))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(6.))
                .py(px(4.))
                .rounded(px(8.))
                .text_size(px(13. * scale))
                .cursor_pointer()
                .hover(|row| row.bg(rgba(0xa0aabe1a)))
        };
        let games = state.games().iter().enumerate().map(|(index, game)| {
            let (width, height) = (COVER.0 * scale, COVER.1 * scale);
            let cover = state.cover(game).and_then(|path| artwork(Some(path), 5., width, height, false));
            let cover = cover.unwrap_or_else(|| {
                icon(cx, "menu-gamepad")
                    .size(px(15. * scale))
                    .text_color(rgb(colors.muted))
                    .into_any_element()
            });
            row(format!("game-suggestion-{index}").into())
                .flex_shrink_0()
                .h(px(ROW * scale))
                .debug_selector(move || format!("game-suggestion-{index}"))
                .when(index == state.active, |row| {
                    row.bg(Hsla::from(rgb(colors.accent)).opacity(0.14))
                })
                .child(
                    div()
                        .relative()
                        .flex_shrink_0()
                        .w(px(width))
                        .h(px(height))
                        .rounded(px(5.))
                        .overflow_hidden()
                        .bg(colors.line)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(cover),
                )
                .child(div().flex_1().min_w_0().truncate().child(game.title.clone()))
                .on_click(cx.listener(move |shell, _, _, cx| {
                    shell.game_suggestions.update(cx, |state, cx| state.choose(index, cx));
                }))
        });
        let games = div()
            .id("game-suggestions-games")
            .debug_selector(|| "game-suggestions-games".into())
            .max_h(px(ROW * scale * VISIBLE as f32))
            .when(more, |games| games.pr(px(12.)))
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&scroll.scroll)
            .children(games);
        let keep = row("game-suggestion-keep".into())
            .debug_selector(|| "game-suggestion-keep".into())
            .text_size(px(12. * scale))
            .text_color(rgb(colors.muted))
            .child(div().min_w_0().truncate().child(text("keep").replace("{name}", &state.name)))
            .on_click(cx.listener(|shell, _, _, cx| {
                shell.game_suggestions.update(cx, |state, cx| state.close(cx));
            }));
        let field = state.field.clone();
        let list = selection::compact_surface(cx, "game-suggestions".into(), 0.)
            .debug_selector(|| "game-suggestions".into())
            .absolute()
            .left_0()
            .top(relative(1.))
            .mt(px(8.))
            .w_full()
            .on_mouse_down_out(cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                if !field.get().contains(&event.position) {
                    shell.game_suggestions.update(cx, |state, cx| state.close(cx));
                }
            }))
            .children(message.map(|message| {
                div()
                    .px(px(6.))
                    .py(px(6.))
                    .text_size(px(12. * scale))
                    .text_color(rgb(colors.muted))
                    .child(message)
            }))
            .child(div().relative().child(games).children(scrollbar.flatten()))
            .child(div().mt(px(4.)).pt(px(4.)).border_t_1().border_color(colors.line).child(keep));
        deferred(list).with_priority(450)
    }
}

impl GameSuggestions {
    /// Whether the list used the key.
    fn key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if !self.open {
            return false;
        }
        match key {
            "down" => self.step(true, cx),
            "up" => self.step(false, cx),
            "escape" => self.close(cx),
            "enter" if !self.games().is_empty() => self.choose(self.active, cx),
            _ => return false,
        }
        true
    }
}
