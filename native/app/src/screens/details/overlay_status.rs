//! Whether the overlay works in this game and what happened the last time it was opened.
use super::*;
use peligames_desktop::{
    details_settings::AdvancedSettings,
    game_overlay::{Level, Outcome, Session, Status, Unavailable, started_at},
};

const TEXTS: &str = "ui-game-performance-panel";

#[derive(Default)]
pub struct OverlayStatus {
    /// The game and whether it was running when `status` was requested.
    key: Option<(String, bool)>,
    status: Option<Status>,
    steps_open: bool,
}

impl OverlayStatus {
    /// Whether the overlay loads in the game with these options.
    pub(super) fn turned_on(&self, settings: &AdvancedSettings) -> bool {
        settings
            .overlay_enabled
            .unwrap_or_else(|| self.status.as_ref().is_some_and(|status| status.inherited))
    }
    pub(super) fn unavailable(&self) -> Option<Unavailable> {
        self.status.as_ref()?.unavailable
    }
    pub(super) fn limiter_missing(&self) -> bool {
        self.status.as_ref().is_some_and(|status| status.limiter_missing)
    }
    /// Every other Flatpak launcher is unavailable, so an available one is Steam.
    fn runs_inside_the_sandbox(&self, game: &LibraryGame) -> bool {
        game.flatpak && self.can_turn_on()
    }
    pub(super) fn limiter_supported(&self) -> bool {
        self.status.as_ref().is_none_or(|status| status.limiter_supported)
    }
    /// Unknown until the check ends.
    pub(super) fn can_turn_on(&self) -> bool {
        self.status
            .as_ref()
            .is_some_and(|status| status.unavailable.is_none())
    }
    pub(super) fn shortcut(&self) -> &str {
        self.status
            .as_ref()
            .map_or("F8", |status| status.shortcut.as_str())
    }
}

fn unavailable_text(reason: Unavailable) -> &'static str {
    match reason {
        Unavailable::Flatpak => "overlay_not_available_on_flatpak",
        Unavailable::SteamNeverOpened => "open_flatpak_steam_once",
        Unavailable::Edition => "overlay_requires_the_linux_x86_64_edition",
        Unavailable::GameFolder => "game_folder_unavailable",
        Unavailable::Linux32 => "linux_32_bit_not_supported",
        Unavailable::UnknownArchitecture => "unknown_game_architecture",
    }
}

impl Shell {
    fn overlay_outcome(&self, outcome: &Outcome) -> String {
        let (key, reason) = match outcome {
            Outcome::Working => ("session_working", ""),
            Outcome::NotLoaded(reason) => ("session_not_loaded", reason.as_str()),
            Outcome::UncoveredImage(reason) => ("session_uncovered_image", reason.as_str()),
            Outcome::UncoveredInput(reason) => ("session_uncovered_input", reason.as_str()),
            Outcome::WithoutInput => ("session_without_input", ""),
            Outcome::UnsupportedWaylandInput => ("session_unsupported_wayland_input", ""),
            Outcome::WithoutVulkanWindow => ("session_without_vulkan_window", ""),
            Outcome::NothingRecorded => ("session_nothing_recorded", ""),
        };
        self.i18n.section(TEXTS, key).replace("{reason}", reason)
    }

    /// Reads it again when the game opens or closes, because that is when the answer changes.
    pub(super) fn refresh_overlay_status(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        let key = (
            crate::screens::library::model::identity(&game),
            self.library_execution.is_running(game.id()),
        );
        let current = &mut self.details_runtime.settings.overlay;
        if current.key.as_ref() == Some(&key) {
            return;
        }
        if current.key.as_ref().is_none_or(|(id, _)| *id != key.0) {
            *current = OverlayStatus::default();
        }
        current.key = Some(key.clone());
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        cx.spawn(async move |this, cx| {
            let status = cx
                .background_executor()
                .spawn(async move { host.overlay_status(&sources, &game) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let current = &mut s.details_runtime.settings.overlay;
                if current.key.as_ref() == Some(&key) {
                    current.status = Some(status);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Why the overlay cannot be turned on, or what it asks from the game.
    pub(super) fn overlay_support_text(&self) -> String {
        let details = &self.details_runtime;
        let overlay = &details.settings.overlay;
        if let Some(reason) = overlay.unavailable() {
            return self.i18n.section(TEXTS, unavailable_text(reason));
        }
        let mut text = self.i18n.section(
            TEXTS,
            "experimental_requires_64_bit_vulkan_native_linux_input_requires_wayland_32_bit_windows_g",
        );
        if details.selected.as_ref().is_some_and(|game| overlay.runs_inside_the_sandbox(game)) {
            text += &self.i18n.section(
                TEXTS,
                "on_flatpak_steam_the_overlay_is_prepared_inside_the_sandbox",
            );
        }
        text
    }

    pub(super) fn overlay_last_session(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let overlay = &self.details_runtime.settings.overlay;
        let session: &Session = overlay.status.as_ref()?.last_session.as_ref()?;
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let tone = match session.outcome.level() {
            Level::Working => 0x4ade80,
            Level::Warning => 0xfbbf24,
            Level::Error => 0xf87171,
        };
        let open = overlay.steps_open;
        Some(
            div()
                .id("overlay-last-session")
                .debug_selector(|| "overlay-last-session".into())
                .w_full()
                .py(px(10.))
                .border_t_1()
                .border_color(colors.line)
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(div().size(px(8.)).flex_shrink_0().rounded_full().bg(rgb(tone)))
                        .child(div().text_size(px(14. * scale)).child(format!(
                            "{} · {}",
                            self.i18n.section(TEXTS, "last_launch"),
                            started_at(session, &self.preferences.language)
                        ))),
                )
                .child(
                    div()
                        .text_size(px(12. * scale))
                        .text_color(rgb(colors.muted))
                        .child(self.overlay_outcome(&session.outcome)),
                )
                .when(!session.steps.is_empty(), |d| {
                    d.child(
                        div()
                            .id("overlay-steps-toggle")
                            .debug_selector(|| "overlay-steps-toggle".into())
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.accent))
                            .cursor_pointer()
                            .child(
                                icon(cx, "chevronDown")
                                    .size(px(10.))
                                    .text_color(rgb(colors.accent))
                                    .when(!open, |chevron| {
                                        chevron.with_transformation(Transformation::rotate(
                                            percentage(0.75),
                                        ))
                                    }),
                            )
                            .child(self.i18n.section(TEXTS, "recorded_steps"))
                            .on_click(cx.listener(|s, _, _, cx| {
                                let overlay = &mut s.details_runtime.settings.overlay;
                                overlay.steps_open = !overlay.steps_open;
                                cx.notify();
                            })),
                    )
                })
                .when(open, |d| {
                    d.child(
                        div()
                            .debug_selector(|| "overlay-steps".into())
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .children(session.steps.iter().cloned().map(|step| div().child(step))),
                    )
                })
                .into_any_element(),
        )
    }
}
