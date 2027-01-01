//! What is turned on for the game, beside its name: add-ons and launch settings.
use super::*;

impl Shell {
    pub(super) fn active_chips(
        &self,
        game: &LibraryGame,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        // Of the games whose launch settings the launcher keeps, as in the settings tabs.
        let kept = game.info.launcher == "PeliGames" || game.external_id.is_some();
        let settings = &self.details_runtime.settings;
        let saved = kept.then(|| {
            configuration_badges(&settings.draft, settings.monitoring_profile.as_ref(), &self.i18n)
        });
        let note = self.i18n.section(
            "ui-game-configuration-chips",
            "saved_configuration_not_a_live_runtime_confirmation",
        );
        let accent = Hsla::from(rgb(palette(cx).accent));
        self.active_addons(game, kept)
            .into_iter()
            .map(|(id, label)| Badge {
                id: format!("addon-{id}"),
                label,
                description: String::new(),
            })
            .chain(saved.into_iter().flatten())
            .map(|badge| {
                let chip = self
                    .details_chip(badge.label, cx)
                    .border_color(accent.opacity(0.35))
                    .bg(accent.opacity(0.14));
                let hint = format!("{} {note}", badge.description).trim().to_owned();
                self.hinted_chip(format!("details-cfg-{}", badge.id), chip, hint, cx)
            })
            .collect()
    }

    /// A chip that explains itself under the pointer.
    pub(super) fn hinted_chip(
        &self,
        id: String,
        chip: Div,
        hint: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let anchor = self.hints.register(id.clone(), hint);
        chip.id(SharedString::from(id.clone()))
            .debug_selector({
                let id = id.clone();
                move || id
            })
            .relative()
            .child(crate::widgets::hint::anchor(anchor))
            .on_hover(cx.listener(move |s, over, _, cx| {
                if *over {
                    s.begin_hint(&id, false, cx);
                } else {
                    s.hints.leave(&id);
                }
                cx.notify();
            }))
            .into_any_element()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Badge {
    id: String,
    label: String,
    description: String,
}

/// Computes saved launch configuration chips matching `gameBadges.ts`.
fn configuration_badges(
    raw: &peligames_desktop::details_settings::AdvancedSettings,
    profile: Option<&peligames_desktop::monitoring::Settings>,
    i18n: &crate::i18n::Translations,
) -> Vec<Badge> {
    let tx = |key: &str| i18n.section("gameConfigurationBadges", key);
    let mut badges = Vec::new();
    let mut add = |id: &str, label: String, description: String| {
        badges.push(Badge { id: id.to_string(), label, description });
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
        add("mangohud", "MangoHUD".into(), tx("monitoring_enabled_for_this_game"));
    }
    if raw.overlay_enabled == Some(true) {
        add("overlay", "Overlay".into(), tx("peligames_overlay_enabled_in_the_profile"));
    }
    if scope {
        add("gamescope", "Gamescope".into(), tx("gamescope_enabled_for_this_game"));
    }
    if scope && g.enable_limiter && g.fps > 0 {
        add("fps", format!("{} FPS", g.fps), tx("gamescope_fps_limiter_enabled"));
    } else if raw.on("dxvk_limit") {
        let val =
            raw.option_values.get("dxvk_limit").cloned().filter(|v| !v.is_empty()).unwrap_or_else(
                || {
                    peligames_desktop::details_settings::advanced_option_catalog()
                        .into_iter()
                        .find(|s| s.id == "dxvk_limit")
                        .map(|s| s.value)
                        .unwrap_or_else(|| "60".into())
                },
            );
        add(
            "fps",
            format!("{val} FPS"),
            tx("dxvk_fps_limiter_enabled_applies_to_games_using_dxvk"),
        );
    } else if injected {
        let cycle = if game_limit.is_none() {
            profile
                .map(|p| {
                    peligames_desktop::monitoring::text(p, "launcher_fps_limits").trim().to_string()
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
            add("fps", format!("{limit} FPS"), tx("mangohud_fps_limiter_enabled"));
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
            format!("{} · {} FPS", tx("unfocused"), raw.background_fps.unwrap_or(0)),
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
                v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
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
