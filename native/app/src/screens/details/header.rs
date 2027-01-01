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
        // The games whose launch settings the launcher keeps, as in the settings tabs.
        if game.info.launcher == "PeliGames" || game.external_id.is_some() {
            let disclaimer = self.i18n.section(
                "ui-game-configuration-chips",
                "saved_configuration_not_a_live_runtime_confirmation",
            );
            let settings = &self.details_runtime.settings;
            let generators = self.hub.overview.as_ref().map(|overview| {
                peligames_desktop::addons::frame_generators(&settings.draft, &overview.state)
            });
            let addons = generators.into_iter().flatten().map(|(id, name)| ConfigurationBadge {
                id: format!("addon-{id}"),
                label: name,
                description: String::new(),
            });
            let profile = settings.monitoring_profile.as_ref();
            let saved = configuration_badges(&settings.draft, profile, &self.i18n);
            for badge in addons.chain(saved).collect::<Vec<_>>() {
                let hint_id = format!("details-cfg-{}", badge.id);
                let hint = self.hints.register(
                    hint_id.clone(),
                    format!("{} {disclaimer}", badge.description).trim().to_owned(),
                );
                chips.push(
                    self.details_chip(badge.label, cx)
                        .id(SharedString::from(hint_id.clone()))
                        .debug_selector({
                            let id = badge.id.clone();
                            move || format!("details-cfg-{id}")
                        })
                        .border_color(Hsla::from(rgb(colors.accent)).opacity(0.35))
                        .bg(Hsla::from(rgb(colors.accent)).opacity(0.14))
                        .relative()
                        .child(crate::widgets::hint::anchor(hint))
                        .on_hover(cx.listener(move |s, over, _, cx| {
                            if *over {
                                s.begin_hint(&hint_id, false, cx);
                            } else {
                                s.hints.leave(&hint_id);
                            }
                            cx.notify();
                        }))
                        .into_any_element(),
                );
            }
        }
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
    fn details_chip(&self, text: String, cx: &App) -> Div {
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigurationBadge {
    pub id: String,
    pub label: String,
    pub description: String,
}

/// Computes saved launch configuration chips matching `gameConfigurationBadges.ts`.
pub fn configuration_badges(
    raw: &peligames_desktop::details_settings::AdvancedSettings,
    profile: Option<&peligames_desktop::monitoring::Settings>,
    i18n: &crate::i18n::Translations,
) -> Vec<ConfigurationBadge> {
    let tx = |key: &str| i18n.section("gameConfigurationBadges", key);
    let mut badges = Vec::new();
    let mut add = |id: &str, label: String, description: String| {
        badges.push(ConfigurationBadge {
            id: id.to_string(),
            label,
            description,
        });
    };
    let g = &raw.gamescope;
    let scope = g.enabled();
    let game_limit = raw.mangohud_fps_limit;
    let background = raw.overlay_enabled == Some(true) && raw.background_fps.unwrap_or(0) > 0;
    let global_enabled =
        profile.is_some_and(|p| peligames_desktop::monitoring::enabled(p, "launcher_enabled"));
    let display = raw
        .mangohud_enabled
        .unwrap_or(global_enabled || raw.on("mangohud") || raw.on("mangohud_env"));
    let injected = !scope && (display || game_limit.unwrap_or(0) > 0 || background);

    if !scope && display {
        add(
            "mangohud",
            "MangoHUD".into(),
            tx("monitoring_enabled_for_this_game"),
        );
    }
    if raw.overlay_enabled == Some(true) {
        add(
            "overlay",
            "Overlay".into(),
            tx("peligames_overlay_enabled_in_the_profile"),
        );
    }
    if scope {
        add(
            "gamescope",
            "Gamescope".into(),
            tx("gamescope_enabled_for_this_game"),
        );
    }
    if scope && g.enable_limiter && g.fps > 0 {
        add(
            "fps",
            format!("{} FPS", g.fps),
            tx("gamescope_fps_limiter_enabled"),
        );
    } else if raw.on("dxvk_limit") {
        let val = raw
            .option_values
            .get("dxvk_limit")
            .cloned()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| {
                peligames_desktop::details_settings::advanced_option_catalog()
                    .into_iter()
                    .find(|s| s.id == "dxvk_limit")
                    .map(|s| s.value)
                    .unwrap_or_else(|| "60".into())
            });
        add(
            "fps",
            format!("{val} FPS"),
            tx("dxvk_fps_limiter_enabled_applies_to_games_using_dxvk"),
        );
    } else if injected {
        let cycle = if game_limit.is_none() {
            profile
                .map(|p| {
                    peligames_desktop::monitoring::text(p, "launcher_fps_limits")
                        .trim()
                        .to_string()
                })
                .unwrap_or_default()
        } else {
            String::new()
        };
        let limit = game_limit.unwrap_or_else(|| {
            profile
                .map(|p| peligames_desktop::monitoring::number(p, "fps_limit").round() as u32)
                .unwrap_or(0)
        });
        if !cycle.is_empty() {
            let formatted = cycle
                .split(',')
                .map(|v| {
                    let t = v.trim();
                    if t == "0" { "∞" } else { t }
                })
                .collect::<Vec<_>>()
                .join("/");
            add(
                "fps",
                format!("FPS · {formatted}"),
                tx("mangohud_fps_limit_cycle_the_selected_limit_may_change_in_game"),
            );
        } else if limit > 0 {
            add(
                "fps",
                format!("{limit} FPS"),
                tx("mangohud_fps_limiter_enabled"),
            );
        }
    }
    if scope && g.enable_limiter && g.fps_unfocused > 0 {
        add(
            "background",
            format!("{} · {} FPS", tx("unfocused"), g.fps_unfocused),
            tx("gamescope_fps_cap_while_the_game_is_unfocused"),
        );
    } else if !scope && background {
        add(
            "background",
            format!(
                "{} · {} FPS",
                tx("unfocused"),
                raw.background_fps.unwrap_or(0)
            ),
            tx("peligames_overlay_fps_cap_while_the_game_is_unfocused"),
        );
    }
    if injected && let Some(profile) = profile {
        let vk_owned = peligames_desktop::monitoring::text(profile, "vsync");
        let vk = vk_owned.trim();
        if matches!(vk, "0" | "2" | "3") {
            add(
                "vsync-vulkan",
                "VSync · Vulkan".into(),
                tx("vulkan_vsync_configured_through_mangohud_depends_on_the_game_s_graphics_api"),
            );
        }
        let gl_vsync = profile
            .get("gl_vsync")
            .and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
            })
            .unwrap_or(0);
        if gl_vsync > 0 {
            add(
                "vsync-gl",
                "VSync · OpenGL".into(),
                tx("opengl_vsync_configured_through_mangohud_depends_on_the_game_s_graphics_api"),
            );
        }
    }
    badges
}

#[cfg(test)]
mod tests {
    use super::configuration_badges;
    use crate::i18n::Translations;
    use peligames_desktop::{
        details_settings::AdvancedSettings,
        monitoring::{Settings as MangoSettings, defaults},
    };

    #[test]
    fn configuration_badges_match_frontend_rules() {
        let i18n = Translations::new("pt-BR");
        let mut raw = AdvancedSettings::default();
        raw.mangohud_enabled = Some(true);
        raw.mangohud_fps_limit = Some(120);
        raw.overlay_enabled = Some(true);
        raw.background_fps = Some(30);
        let mut profile: MangoSettings = defaults();
        profile.insert("vsync".into(), serde_json::json!("0"));
        profile.insert("gl_vsync".into(), serde_json::json!("1"));

        let badges = configuration_badges(&raw, Some(&profile), &i18n);
        let ids: Vec<_> = badges.iter().map(|b| (b.id.as_str(), b.label.as_str())).collect();
        assert_eq!(
            ids,
            vec![
                ("mangohud", "MangoHUD"),
                ("overlay", "Overlay"),
                ("fps", "120 FPS"),
                ("background", "Sem foco · 30 FPS"),
                ("vsync-vulkan", "VSync · Vulkan"),
                ("vsync-gl", "VSync · OpenGL"),
            ]
        );
    }
}
