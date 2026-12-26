//! GameTab::Reset view: scoped tab and installation resets with explicit confirmation modal.

use super::{
    settings_state::{details_card, details_mini_btn, details_segment_btn},
    *,
};
use gpui::{prelude::*, *};
use peligames_desktop::details_settings::ResetSection;

const SCOPES: &[(ResetSection, &str, &str)] = &[
    (ResetSection::Options, "reset_options", "reset_options_hint"),
    (ResetSection::Overlay, "reset_overlay", "reset_overlay_hint"),
    (
        ResetSection::Advanced,
        "reset_advanced",
        "reset_advanced_hint",
    ),
    (
        ResetSection::All,
        "reset_launcher_all",
        "reset_launcher_all_hint",
    ),
];

fn scope_description_key(section: ResetSection) -> (&'static str, &'static str) {
    let &(_, title, description) = SCOPES
        .iter()
        .find(|(scope, _, _)| *scope == section)
        .expect("all supported reset scopes have labels");
    (title, description)
}

impl Shell {
    pub(super) fn game_reset_workspace(
        &mut self,
        supports_options: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let launcher = if supports_options {
            self.game_reset_panel(cx)
        } else {
            self.unsupported_launcher_panel(GameTab::Reset, cx)
        };
        let addons =
            self.installed_detail_addons()
                .into_iter()
                .filter_map(|manifest| {
                    let contribution = manifest.contributions.iter().find(|item| {
                        item.target != peligames_addon_kit::manifest::Target::Settings
                    })?;
                    let category = contribution.reset_category.clone()?;
                    Some((manifest.id, manifest.name, category))
                })
                .collect::<Vec<_>>();
        let mut content = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(launcher);
        if !addons.is_empty() {
            let target_game = self.details_runtime.selected.as_ref();
            let index = target_game.and_then(|selected| {
                self.games.iter().position(|game| {
                    game.id() == selected.id() && game.info.launcher == selected.info.launcher
                })
            });
            let disabled = self.details_runtime.settings.busy
                || self
                    .details_runtime
                    .metadata
                    .as_ref()
                    .is_none_or(|meta| meta.copy.reserved())
                || target_game.is_some_and(|game| self.library_execution.is_running(game.id()));
            let mut card = details_card(cx).gap(px(10.)).child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.i18n.section("native-maintenance", "addon_reset_title")),
            );
            for (id, name, category) in addons {
                let button = details_mini_btn(
                    cx,
                    SharedString::from(format!("reset-addon-{id}")),
                    self.i18n.section("native-maintenance", "addon_reset_open"),
                    false,
                    disabled || index.is_none(),
                )
                .when(!disabled, |button| {
                    button.on_click(cx.listener(move |shell, _, _, cx| {
                        if let Some(index) = index {
                            shell.open_game_addon_tab(
                                index,
                                id.clone(),
                                Some(category.clone()),
                                cx,
                            );
                        }
                    }))
                });
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .py(px(8.))
                        .border_t_1()
                        .border_color(palette(cx).line)
                        .child(name)
                        .child(button),
                );
            }
            content = content.child(card);
        }
        content.into_any_element()
    }

    fn game_reset_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let s = &self.details_runtime.settings;
        let busy = s.busy;
        let selected = s.reset_scope;
        let (_, desc_key) = scope_description_key(selected);

        let pills = div()
            .p(px(4.))
            .rounded(px(14.))
            .border_1()
            .border_color(colors.line)
            .bg(rgba(0x00000026))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .children(SCOPES.iter().map(|&(section, _, _)| {
                let (title_key, _) = scope_description_key(section);
                let tag = format!("reset-scope-{section:?}");
                let active = selected == section;
                details_segment_btn(
                    cx,
                    SharedString::from(tag.clone()),
                    self.i18n.section("native-maintenance", title_key),
                    active,
                    busy,
                )
                .px(px(10.))
                .debug_selector(move || tag.clone())
                .when(!busy, |b| {
                    b.on_click(cx.listener(move |shell, _, _, cx| {
                        shell.details_runtime.settings.reset_scope = section;
                        shell.details_runtime.settings.error = None;
                        shell.details_runtime.settings.reset_report = None;
                        cx.notify();
                    }))
                })
            }));

        let mut card = details_card(cx)
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(15. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                self.i18n
                                    .section("native-maintenance", "launcher_game_settings"),
                            ),
                    )
                    .child(pills),
            )
            .child(
                div()
                    .text_size(px(13. * scale))
                    .text_color(rgb(colors.text))
                    .child(self.i18n.section("native-maintenance", desc_key)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child(
                                self.i18n
                                    .section("native-maintenance", "game_reset_preserved"),
                            ),
                    )
                    .child(
                        details_mini_btn(
                            cx,
                            "reset-open-confirm",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .child(icon(cx, "repair").size(px(14.)))
                                .child(self.i18n.section("ui-game-reset-panel", "reset_selection")),
                            true,
                            busy,
                        )
                        .debug_selector(|| "reset-open-confirm".into())
                        .when(!busy, |b| {
                            b.on_click(cx.listener(move |shell, _, _, cx| {
                                shell.details_runtime.settings.error = None;
                                shell.details_runtime.settings.reset_report = None;
                                shell.details_runtime.settings.confirm_reset = Some(selected);
                                cx.notify();
                            }))
                        }),
                    ),
            );

        if let Some((completed, warnings)) = &s.reset_report {
            card = card.child(
                div()
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(colors.line)
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(completed.iter().map(|line| {
                        div()
                            .text_size(px(13. * scale))
                            .text_color(rgb(0x4ade80))
                            .child(line.clone())
                    }))
                    .children(warnings.iter().map(|line| {
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(0xfbbf24))
                            .child(line.clone())
                    })),
            );
        }

        if let Some(err) = &s.error
            && s.confirm_reset.is_none()
        {
            card = card.child(
                div()
                    .text_size(px(13. * scale))
                    .text_color(rgb(0xff7070))
                    .child(err.clone()),
            );
        }

        card.into_any_element()
    }

    pub(super) fn reset_confirm_modal_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let pending = self.details_runtime.settings.confirm_reset?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let busy = self.details_runtime.settings.busy;
        let game_name = self
            .details_runtime
            .selected
            .as_ref()
            .map(|g| g.info.name.clone())
            .unwrap_or_default();
        let (title_key, desc_key) = scope_description_key(pending);
        let scope_label = self.i18n.section("native-maintenance", title_key);
        let prompt = self.i18n.section(
            "ui-game-reset-panel",
            if pending == ResetSection::All {
                "confirm_all"
            } else {
                "confirm_selection"
            },
        );
        let title = format!(
            "{} · {}",
            self.i18n.section("ui-game-reset-panel", "reset"),
            scope_label
        );

        Some(
            div()
                .id("details-reset-confirm-backdrop")
                .debug_selector(|| "details-reset-confirm-backdrop".into())
                .absolute()
                .inset_0()
                .bg(rgba(0x00000099))
                .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |shell, _, _, cx| {
                        if !busy {
                            shell.details_runtime.settings.confirm_reset = None;
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }),
                )
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("details-reset-confirm-modal")
                        .debug_selector(|| "details-reset-confirm-modal".into())
                        .occlude()
                        .w(px(500.))
                        .max_w(relative(0.92))
                        .p(px(20.))
                        .rounded(px(18.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(rgb(colors.surface))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            icon(cx, "repair")
                                                .size(px(16.))
                                                .text_color(rgb(0xf87171)),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(16. * scale))
                                                .font_weight(FontWeight::BOLD)
                                                .child(title),
                                        ),
                                )
                                .child(
                                    details_mini_btn(cx, "reset-modal-x", "×", false, busy).when(
                                        !busy,
                                        |b| {
                                            b.on_click(cx.listener(|shell, _, _, cx| {
                                                shell.details_runtime.settings.confirm_reset = None;
                                                cx.notify();
                                            }))
                                        },
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .text_size(px(14. * scale))
                                        .font_weight(FontWeight::BOLD)
                                        .child(game_name),
                                )
                                .child(div().text_size(px(13. * scale)).child(prompt))
                                .child(
                                    div()
                                        .text_size(px(13. * scale))
                                        .text_color(rgb(colors.muted))
                                        .child(self.i18n.section("native-maintenance", desc_key)),
                                )
                                .child(
                                    div()
                                        .text_size(px(12. * scale))
                                        .text_color(rgb(colors.muted))
                                        .child(
                                            self.i18n.section(
                                                "native-maintenance",
                                                "game_reset_preserved",
                                            ),
                                        ),
                                )
                                .when_some(
                                    self.details_runtime.settings.error.clone(),
                                    |d, err| {
                                        d.child(
                                            div()
                                                .text_size(px(12. * scale))
                                                .text_color(rgb(0xff7070))
                                                .child(err),
                                        )
                                    },
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(8.))
                                .child(
                                    details_mini_btn(
                                        cx,
                                        "reset-cancel-btn",
                                        self.i18n.section("ui-game-reset-panel", "cancel"),
                                        false,
                                        busy,
                                    )
                                    .when(!busy, |b| {
                                        b.on_click(cx.listener(|shell, _, _, cx| {
                                            shell.details_runtime.settings.confirm_reset = None;
                                            cx.notify();
                                        }))
                                    }),
                                )
                                .child(
                                    details_mini_btn(
                                        cx,
                                        "reset-confirm-btn",
                                        self.i18n.section(
                                            "ui-game-reset-panel",
                                            if busy { "resetting" } else { "confirm_reset" },
                                        ),
                                        true,
                                        busy,
                                    )
                                    .debug_selector(|| "reset-confirm-btn".into())
                                    .when(!busy, |b| {
                                        b.on_click(cx.listener(move |shell, _, _, cx| {
                                            shell.commit_details_reset(pending, cx);
                                        }))
                                    }),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
