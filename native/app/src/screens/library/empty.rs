//! Empty-library actions follow GameGrid and .empty-library-* in App.css.
use super::*;
use crate::widgets::icons::icon_colored;
impl Shell {
    pub(super) fn library_empty(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        if !self.query.read(cx).content.is_empty() || !self.games.is_empty() {
            return div()
                .debug_selector(|| "library-no-results".into())
                .p(px(32. * scale))
                .text_center()
                .text_color(rgb(palette(cx).muted))
                .child(self.i18n.section("gameGrid", "noSearchResults"))
                .into_any_element();
        }
        let mut actions = div()
            .flex()
            .w_full()
            .max_w(px(620.))
            .gap(px(
                (f32::from(window.viewport_size().width) * 0.05).clamp(20., 64.)
            ));
        for (index, drawing, title, body) in [
            (
                0,
                "plus",
                self.i18n.section("gameModes", "entryTitle"),
                self.i18n.section("gameGrid", "noOwnGamesMessage"),
            ),
            (
                1,
                "mods",
                self.i18n.section("gameModes", "mods"),
                self.i18n.section("gameGrid", "emptyModDescription"),
            ),
        ] {
            actions = actions.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(22.))
                    .child(
                        div()
                            .id(SharedString::from(format!("library-empty-action-{index}")))
                            .debug_selector(move || format!("library-empty-action-{index}"))
                            .focusable()
                            .size(px(104.))
                            .flex_shrink_0()
                            .rounded_full()
                            .border_1()
                            .border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.55))
                            .bg(Hsla::from(rgb(palette(cx).accent)).opacity(0.10))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .child(icon_colored(drawing, rgb(palette(cx).accent)).size(px(44.)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.navigate(
                                    if index == 0 {
                                        Route::Install
                                    } else {
                                        Route::AddonHub
                                    },
                                    cx,
                                )
                            }))
                            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                    s.navigate(
                                        if index == 0 {
                                            Route::Install
                                        } else {
                                            Route::AddonHub
                                        },
                                        cx,
                                    );
                                    cx.stop_propagation();
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_center()
                            .child(
                                div()
                                    .text_size(px(15.2 * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .mb(px(8.))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(14.4 * scale))
                                    .line_height(px(23.04 * scale))
                                    .text_color(rgb(palette(cx).muted))
                                    .child(body),
                            )
                            .child(
                                div()
                                    .mt(px(6.))
                                    .text_size(px(12.8 * scale))
                                    .text_color(rgb(palette(cx).muted))
                                    .child(self.i18n.section("gameGrid", "noOwnGamesHint")),
                            ),
                    ),
            );
        }
        div()
            .debug_selector(|| "library-empty".into())
            .w_full()
            .flex_1()
            .min_h(px(240.))
            .py(px(28.))
            .px(px(16.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .child(actions)
            .into_any_element()
    }
}
