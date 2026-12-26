//! PeliRun universal profile export card and instructions modal.
use super::*;
use peligames_desktop::details_settings::PeliRunExport;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeliRunTarget {
    Steam,
    Heroic,
    Lutris,
    Outro,
}

impl PeliRunTarget {
    pub const ALL: [Self; 4] = [Self::Steam, Self::Heroic, Self::Lutris, Self::Outro];

    pub fn from_launcher(launcher: &str) -> Self {
        match launcher {
            "Steam" => Self::Steam,
            "Heroic" => Self::Heroic,
            "Lutris" => Self::Lutris,
            _ => Self::Outro,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Heroic => "Heroic",
            Self::Lutris => "Lutris",
            Self::Outro => "Outro",
        }
    }
}

#[derive(Clone)]
pub struct PeliRunModalState {
    pub game_name: String,
    pub installation: String,
    pub target: PeliRunTarget,
    pub export: Option<PeliRunExport>,
    pub busy: bool,
    pub error: Option<String>,
    pub copied_key: Option<String>,
    pub help_open: bool,
    pub custom_fixture: Option<(PathBuf, Vec<u8>)>,
}

impl Shell {
    pub(super) fn pelirun_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let blocked = self.details_runtime.settings.busy
            || self.details_runtime.pelirun.as_ref().is_some_and(|p| p.busy);
        let label = self
            .i18n
            .section("ui-peli-run-profile", "use_in_another_launcher");
        div()
            .w_full()
            .pt(px(14.))
            .border_t_1()
            .border_color(colors.line)
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(14. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("PeliRun"),
                    )
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.i18n.section(
                                "ui-peli-run-profile",
                                "use_this_profile_in_another_launcher_settings_saved_here_apply_on_the_next_game_launch",
                            )),
                    ),
            )
            .child(
                super::settings_state::details_mini_btn(
                    cx,
                    "opts-pelirun-btn",
                    label,
                    false,
                    false,
                )
                .debug_selector(|| "opts-pelirun-btn".into())
                .when(!blocked, |b| {
                    b.on_click(cx.listener(|shell, _, _, cx| {
                        shell.open_pelirun_modal(cx);
                    }))
                }),
            )
            .into_any_element()
    }

    pub(crate) fn open_pelirun_modal(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        let installation = self
            .details_runtime
            .metadata
            .as_ref()
            .and_then(|m| m.directory.clone())
            .filter(|d| !d.trim().is_empty())
            .unwrap_or_else(|| game.id().to_string());
        let custom_fixture = self
            .details_runtime
            .pelirun
            .as_ref()
            .and_then(|p| p.custom_fixture.clone());
        self.details_runtime.pelirun = Some(PeliRunModalState {
            game_name: game.info.name.clone(),
            installation,
            target: PeliRunTarget::from_launcher(&game.info.launcher),
            export: None,
            busy: false,
            error: None,
            copied_key: None,
            help_open: false,
            custom_fixture,
        });
        self.export_pelirun_profile_async(cx);
    }

    pub(super) fn export_pelirun_profile_async(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.details_runtime.pelirun.as_mut() else {
            return;
        };
        if modal.busy {
            return;
        }
        modal.busy = true;
        modal.error = None;
        let name = modal.game_name.clone();
        let installation = PathBuf::from(&modal.installation);
        let custom = modal.custom_fixture.clone();
        let advanced = self.details_runtime.settings.draft.clone();
        let host = self.services.clone();
        let token = self.details_runtime.request.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if let Some((root, bytes)) = custom {
                        host.export_pelirun_profile_in(
                            &root,
                            Some(&bytes),
                            &name,
                            &installation,
                            &advanced,
                        )
                    } else {
                        host.export_pelirun_profile(&name, &installation, &advanced)
                    }
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if !Arc::ptr_eq(&token, &shell.details_runtime.request) {
                    return;
                }
                if let Some(modal) = shell.details_runtime.pelirun.as_mut() {
                    modal.busy = false;
                    match result {
                        Ok(export) => {
                            modal.export = Some(export);
                            modal.error = None;
                        }
                        Err(err) => modal.error = Some(err),
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn pelirun_modal_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.details_runtime.pelirun.as_ref()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let t = |k: &str| self.i18n.section("ui-peli-run-profile", k);

        let title = match &modal.export {
            Some(export) => format!("PeliRun · {}", export.id),
            None => "PeliRun".to_string(),
        };

        let mut content = div().flex().flex_col().gap(px(12.));
        if let Some(export) = &modal.export {
            let target = modal.target;
            let route_text = match target {
                PeliRunTarget::Steam => t("steam_destination"),
                PeliRunTarget::Heroic => t("heroic_destination"),
                PeliRunTarget::Lutris => t("lutris_destination"),
                PeliRunTarget::Outro => t(
                    "use_the_launcher_s_wrapper_or_command_prefix_setting_it_must_pass_the_complete_game_comm",
                ),
            };
            content = content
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
                                    icon(cx, "connection-check")
                                        .size(px(16.))
                                        .text_color(rgb(0x4ade80)),
                                )
                                .child(
                                    div()
                                        .text_size(px(14. * scale))
                                        .font_weight(FontWeight::BOLD)
                                        .child(t("command_ready")),
                                ),
                        )
                        .child(
                            button(cx, "pelirun-refresh", t("refresh_command"))
                                .debug_selector(|| "pelirun-refresh".into())
                                .when(modal.busy, |b| b.opacity(0.45))
                                .when(!modal.busy, |b| {
                                    b.on_click(cx.listener(|shell, _, _, cx| {
                                        shell.export_pelirun_profile_async(cx);
                                    }))
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(PeliRunTarget::ALL.into_iter().map(|item| {
                            let label = if item == PeliRunTarget::Outro {
                                t("other_launcher")
                            } else {
                                item.id().to_string()
                            };
                            let active = item == target;
                            settings_state::details_pill(
                                cx,
                                SharedString::from(format!("pelirun-target-{}", item.id())),
                                label,
                                active,
                            )
                            .debug_selector(move || format!("pelirun-target-{}", item.id()))
                            .on_click(cx.listener(move |shell, _, _, cx| {
                                if let Some(m) = shell.details_runtime.pelirun.as_mut() {
                                    m.target = item;
                                    m.copied_key = None;
                                    cx.notify();
                                }
                            }))
                        })),
                )
                .child(
                    div()
                        .text_size(px(12.5 * scale))
                        .text_color(rgb(colors.muted))
                        .child(route_text),
                );

            let copy_field = |label: String, key: &str, value: String| {
                let copy_id = format!("pelirun-copy-{key}");
                let full_key = format!("{}:{key}", target.id());
                let copied = modal.copied_key.as_deref() == Some(full_key.as_str());
                let val_copy = value.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .px(px(10.))
                                    .py(px(8.))
                                    .rounded(px(9.))
                                    .border_1()
                                    .border_color(colors.line)
                                    .bg(colors.card)
                                    .font_family("monospace")
                                    .text_size(px(12. * scale))
                                    .child(value),
                            )
                            .child(
                                button(
                                    cx,
                                    SharedString::from(copy_id.clone()),
                                    t(if copied { "copied" } else { "copy" }),
                                )
                                .debug_selector(move || copy_id.clone())
                                .on_click(cx.listener(move |shell, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        val_copy.clone(),
                                    ));
                                    if let Some(m) = shell.details_runtime.pelirun.as_mut() {
                                        m.copied_key = Some(full_key.clone());
                                    }
                                    cx.notify();
                                })),
                            ),
                    )
            };

            if target == PeliRunTarget::Heroic {
                content = content
                    .child(copy_field(
                        t("executable"),
                        "binary",
                        export.executable.clone(),
                    ))
                    .child(copy_field(
                        t("wrapper_arguments"),
                        "args",
                        export.arguments.clone(),
                    ));
            } else {
                let line = if target == PeliRunTarget::Steam {
                    format!("{} %command%", export.line)
                } else {
                    export.line.clone()
                };
                content = content.child(copy_field(t("command"), "line", line));
            }

            content = content
                .child(
                    div()
                        .text_size(px(12. * scale))
                        .text_color(rgb(colors.muted))
                        .child(t("setup_once")),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .id("pelirun-compat-toggle")
                                .debug_selector(|| "pelirun-compat-toggle".into())
                                .cursor_pointer()
                                .text_size(px(12.5 * scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(colors.accent))
                                .child(t("compatibility_details"))
                                .on_click(cx.listener(|shell, _, _, cx| {
                                    if let Some(m) = shell.details_runtime.pelirun.as_mut() {
                                        m.help_open = !m.help_open;
                                        cx.notify();
                                    }
                                })),
                        )
                        .when(modal.help_open, |d| {
                            d.child(
                                div()
                                    .p(px(10.))
                                    .rounded(px(10.))
                                    .border_1()
                                    .border_color(colors.line)
                                    .bg(colors.card)
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.))
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(t(
                                        "set_up_once_then_save_changes_in_peligames_and_relaunch_the_game_this_does_not_automatic",
                                    ))
                                    .child(t(
                                        "flatpak_the_launcher_needs_access_to_pelirun_its_profile_and_the_game_s_components_no_pe",
                                    )),
                            )
                        }),
                );
        } else {
            let status_text = if modal.busy {
                t("preparing_pelirun_profile")
            } else {
                modal
                    .error
                    .clone()
                    .unwrap_or_else(|| t("could_not_prepare_the_profile_try_again"))
            };
            content = content
                .child(
                    div()
                        .text_size(px(13. * scale))
                        .text_color(if modal.error.is_some() {
                            rgb(0xf87171)
                        } else {
                            rgb(colors.muted)
                        })
                        .child(status_text),
                )
                .child(
                    div().flex().gap(px(8.)).child(
                        button(cx, "pelirun-retry", t("retry"))
                            .when(modal.busy, |b| b.opacity(0.45))
                            .when(!modal.busy, |b| {
                                b.on_click(cx.listener(|shell, _, _, cx| {
                                    shell.export_pelirun_profile_async(cx);
                                }))
                            }),
                    ),
                );
        }

        Some(
            div()
                .id("details-pelirun-backdrop")
                .debug_selector(|| "details-pelirun-backdrop".into())
                .absolute()
                .inset_0()
                .bg(rgba(0x00000099)).backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, _, cx| {
                        shell.details_runtime.pelirun = None;
                        cx.notify();
                        cx.stop_propagation();
                    }),
                )
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("details-pelirun-modal")
                        .debug_selector(|| "details-pelirun-modal".into())
                        .occlude()
                        .w(px(620.))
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
                                        .text_size(px(17. * scale))
                                        .font_weight(FontWeight::BOLD)
                                        .child(title),
                                )
                                .child(
                                    button(cx, "pelirun-close", t("close"))
                                        .debug_selector(|| "pelirun-close".into())
                                        .on_click(cx.listener(|shell, _, _, cx| {
                                            shell.details_runtime.pelirun = None;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(content),
                )
                .into_any_element(),
        )
    }
}
