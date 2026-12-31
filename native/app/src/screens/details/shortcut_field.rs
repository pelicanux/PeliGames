//! Where the game has a shortcut outside of the launcher: each place is turned on and off.
use super::settings_state::details_switch;
use crate::{state::Shell, widgets::palette};
use gpui::{prelude::*, *};
use peligames_desktop::pelinstall::ShortcutPlaces;
use std::sync::Arc;

impl Shell {
    /// The shortcuts are named after the game, so they are offered beside the name field.
    pub(super) fn game_shortcuts_field(&self, blocked: bool, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let settings = &self.details_runtime.settings;
        let places = settings.shortcut_places;
        let blocked = blocked || settings.shortcuts_changing;
        let place = |id: &'static str, on: bool, wanted: ShortcutPlaces, cx: &mut Context<Self>| {
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(13. * scale))
                .child(self.i18n.section("installation-steps", id))
                .child(
                    details_switch(cx, id, on, blocked)
                        .debug_selector(move || format!("details-{id}"))
                        .when(!blocked, |d| {
                            d.on_click(cx.listener(move |shell, _, _, cx| {
                                shell.change_game_shortcuts(wanted, cx);
                            }))
                        }),
                )
        };
        let menu = ShortcutPlaces { menu: !places.menu, ..places };
        let desktop = ShortcutPlaces { desktop: !places.desktop, ..places };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12. * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.i18n.section("ui-modern-game-options", "game_shortcuts")),
            )
            .child(
                div()
                    .w_full()
                    .min_h(px(38.))
                    .px(px(12.))
                    .py(px(6.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.card2)
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(22.))
                    .gap_y(px(6.))
                    .child(place("shortcut_menu", places.menu, menu, cx))
                    .child(place("shortcut_desktop", places.desktop, desktop, cx)),
            )
    }

    fn change_game_shortcuts(&mut self, wanted: ShortcutPlaces, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else { return };
        let settings = &mut self.details_runtime.settings;
        if settings.shortcuts_changing {
            return;
        }
        settings.shortcuts_changing = true;
        let before = settings.shortcut_places;
        let created = wanted.menu && !before.menu || wanted.desktop && !before.desktop;
        let (host, home) = (self.services.clone(), self.isolated_home.clone());
        let token = self.details_runtime.request.clone();
        cx.spawn(async move |this, cx| {
            let (result, now) = cx
                .background_executor()
                .spawn(async move {
                    let result = host.set_game_shortcuts(&home, &game, wanted);
                    (result, host.game_shortcuts(&home, &game))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if !Arc::ptr_eq(&token, &s.details_runtime.request) {
                    return;
                }
                let settings = &mut s.details_runtime.settings;
                settings.shortcuts_changing = false;
                settings.shortcut_places = now.unwrap_or(before);
                settings.error = result.err();
                if settings.error.is_none() {
                    let key = if created { "shortcut_created" } else { "shortcut_removed" };
                    let text = s.i18n.section("ui-modern-game-options", key);
                    s.set_details_save_status(Some(text), cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
