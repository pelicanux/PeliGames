use super::*;
use crate::screens::library::{
    cards::launcher,
    model,
};
pub(super) const FULL_COVER_WIDTH: f32 = 108.;
pub(super) const COMPACT_COVER_WIDTH: f32 = 88.;
impl Shell {
    pub(super) fn game_spotlight(
        &self,
        game: &LibraryGame,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.details_scale();
        let browsing = self.addon_browsing_amount(window);
        let compact = width <= 920.;
        let full_cover = if compact {
            COMPACT_COVER_WIDTH * scale
        } else {
            FULL_COVER_WIDTH * scale
        };
        let cover_width = full_cover + (52. * scale - full_cover) * browsing;
        let cover_height = cover_width * 1.5;
        let colors = palette(cx);
        let index = self
            .games
            .iter()
            .position(|g| g.id() == game.id() && g.info.launcher == game.info.launcher);
        let cover = self.game_details_cover(game, index, cover_width, cover_height, cx);
        let mut chips = Vec::new();
        let playtime = model::playtime(game.minutes);
        if !playtime.is_empty() {
            chips.push(
                self.details_chip(self.i18n.modern("hoursPlayed").replace("{n}", &playtime), cx)
                    .into_any_element(),
            );
        }
        if game.last_played > 0 {
            let days = model::days_since(game.last_played);
            let last = if days == 0 {
                self.i18n.modern("playedToday")
            } else if days == 1 {
                self.i18n.modern("playedYesterday")
            } else {
                self.i18n
                    .modern("playedDaysAgo")
                    .replace("{n}", &days.to_string())
            };
            if days >= 0 {
                chips.push(self.details_chip(last, cx).into_any_element());
            }
        }
        chips.extend(self.linux_chips(cx));
        chips.extend(self.active_chips(game, cx));
        let has_meta = !chips.is_empty();
        let meta = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_wrap()
            .gap(px(5. * scale))
            .children(chips);
        let info = div()
            .id("details-info")
            .debug_selector(|| "details-info".into())
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .text_size(px(12. * scale))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(rgb(colors.muted))
                    .children(launcher(cx, &game.info.launcher, 14. * self.details_runtime.head_scale))
                    .child(game.info.launcher.to_uppercase()),
            )
            .child(
                div()
                    .id("details-title")
                    .debug_selector(|| "details-title".into())
                    .w_full()
                    .min_w_0()
                    .mt(px((4. - browsing) * scale))
                    .when(has_meta, |d| d.mb(px((6. - 2. * browsing) * scale)))
                    .text_size(px(
                        (width * 0.026 * scale).clamp(23. * scale, 32. * scale) * (1. - browsing)
                            + 21. * scale * browsing,
                    ))
                    .line_height(relative(1.1))
                    .font_weight(FontWeight::BLACK)
                    .child(game.info.name.clone()),
            )
            .children(has_meta.then_some(meta));
        let stacked = width <= 560. && browsing < 0.5;
        let hide_actions = self.tab == GameTab::Addon && self.details_runtime.addon_fullscreen;
        let row_gap = (if compact { 20. } else { 24. } * (1. - browsing) + 14. * browsing) * scale;
        let actions_offset = ((cover_height - 96. * scale) * 0.5).max(38. * scale);
        let browse_pr = (if width <= 600. { 194. } else { 214. }) * scale;
        let mut top = div()
            .w_full()
            .id("game-details-header")
            .debug_selector(|| "game-details-header".into())
            .px(px(if width <= 820. { 24. } else { 28. } * scale * (1. - browsing) + 20. * scale * browsing))
            .pr(px(if width <= 820. { 24. } else { 28. } * scale * (1. - browsing) + browse_pr * browsing))
            .pt(px(if width <= 820. { 18. } else { 20. } * scale * (1. - browsing) + 12. * scale * browsing))
            .pb(px(14. * scale * (1. - browsing) + 12. * scale * browsing))
            .when(browsing > 0.01, |d| {
                d.min_h(px((104. * scale).max(100.) * browsing))
            })
            .flex()
            .flex_col()
            .gap(px(18. * (1. - browsing) + 8. * browsing));
        if stacked {
            top = top
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_end()
                        .gap(px(row_gap))
                        .child(cover)
                        .child(info),
                )
                .when(!hide_actions, |d| d.child(self.details_actions(game, width, cx)));
        } else {
            top = top.child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_start()
                    .gap(px(row_gap))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_end()
                            .gap(px(row_gap))
                            .child(cover)
                            .child(info),
                    )
                    .when(!hide_actions, |d| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .mt(px(actions_offset))
                                .child(self.details_actions(game, width, cx)),
                        )
                    }),
            );
        }
        let measured = self.details_runtime.header_height.clone();
        let entity = cx.entity_id();
        top.relative()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let h = f32::from(bounds.size.height);
                        if (measured.get() - h).abs() > 0.5 {
                            measured.set(h);
                            cx.notify(entity);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .into_any_element()
    }
    /// Of what is at the top of the details: the one of the settings, and bigger in the full screen.
    pub(super) fn details_scale(&self) -> f32 {
        self.preferences.scale * self.details_runtime.head_scale
    }
    pub(super) fn details_chip(&self, text: String, cx: &App) -> Div {
        let scale = self.details_scale();
        div()
            .px(px(8. * scale))
            .py(px(3. * scale))
            .rounded_full()
            .border_1()
            .border_color(rgba(0xffffff1f))
            .bg(rgba(0xffffff14))
            .text_size(px(11. * scale))
            .line_height(relative(1.2))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(palette(cx).text))
            .child(text)
    }
    fn details_actions(
        &self,
        game: &LibraryGame,
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.play_state(game, self.details_runtime.metadata.as_ref());
        let blocked = state.busy || state.reserved;
        let pending = state.steam_pending && !state.active;
        let play = if pending {
            self.steam_setup_actions(blocked, cx)
        } else {
            self.details_play_button(game, state, cx).into_any_element()
        };
        let head = self.details_runtime.head_scale;
        let mut quick = div().flex().items_center().justify_end().gap(px(8. * head));
        for (action, drawing) in [
            (
                "favorite",
                if game.favorite {
                    "details-heart"
                } else {
                    "details-heart"
                },
            ),
            ("folder", "details-folder"),
            ("logs", "details-logs"),
        ]
        .into_iter()
        .chain((game.info.launcher == "PeliGames").then_some(("uninstall", "library-trash")))
        {
            let enabled = action != "uninstall" || !blocked;
            let hint_id = format!("details-{action}");
            let label = match action {
                "favorite" => self.i18n.modern("favorite"),
                "folder" => self.i18n.modern("openFolder"),
                "logs" => self.i18n.modern("logs"),
                _ => self.i18n.section("gameInfo", "uninstall"),
            };
            let hint = self.hints.register(hint_id.clone(), label);
            let hover = self.detail_hover_amount(&hint_id, 0.15);
            quick = quick.child(
                div()
                    .id(SharedString::from(format!("details-{action}")))
                    .debug_selector(move || format!("details-{action}"))
                    .track_focus(&self.detail_control(&format!("details-{action}"), cx))
                    .tab_index(0)
                    .size(px(40. * head))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(12. * head))
                    .border_1()
                    .border_color(rgba(0xffffff1f))
                    .bg(white().opacity(0.08 + 0.08 * hover))
                    .cursor_pointer()
                    .when(!enabled, |d| d.opacity(0.45))
                    .child(
                        icon(cx, drawing)
                            .size(px(18. * head))
                            .when(action == "favorite" && game.favorite, |i| {
                                i.text_color(rgb(0xff5c8a))
                            }),
                    )
                    .child(crate::widgets::hint::anchor(hint))
                    .on_hover(cx.listener(move |s, over, _, cx| {
                        s.set_detail_hover(&hint_id, *over, cx);
                        if *over {
                            s.begin_hint(&hint_id, false, cx);
                        } else {
                            s.hints.leave(&hint_id);
                        }
                        cx.notify();
                    }))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if enabled {
                            s.details_action(action, w, cx);
                        }
                    }))
                    .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                        if enabled && ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                            s.details_action(action, w, cx);
                            cx.stop_propagation();
                        }
                    })),
            );
        }
        if blocked || !state.launchable {
            self.details_runtime
                .order
                .borrow_mut()
                .retain(|id| id != "details-play");
        }
        if blocked {
            self.details_runtime
                .order
                .borrow_mut()
                .retain(|id| id != "details-uninstall");
        }
        div()
            .id("details-actions")
            .w(px(if pending { 304. } else { self.details_play_width() }))
            .when(width <= 560., |d| d.w_full())
            .flex_shrink_0()
            .debug_selector(|| "details-actions".into())
            .flex()
            .flex_col()
            .items_end()
            .gap(px(10. * head))
            .child(play)
            .child(quick)
            .into_any_element()
    }
}
