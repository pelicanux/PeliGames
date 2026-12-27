//! PrefixUninstallModal port + Steam uninstall trigger.
use super::*;
use gpui::Task;
use peligames_desktop::uninstall::{UninstallOptions, UninstallResult, UninstallTarget};

#[derive(Default)]
pub struct State {
    pub modal: Option<Modal>,
    pub(crate) task: Option<Task<()>>,
}

impl State {
    pub fn busy(&self) -> bool {
        self.modal.as_ref().is_some_and(|m| m.busy)
    }

    pub fn is_open(&self) -> bool {
        self.modal.is_some()
    }
}

pub struct Modal {
    pub path: String,
    pub name: String,
    pub prefix: String,
    pub remove_prefix: bool,
    pub remove_settings: bool,
    pub remove_only: bool,
    pub busy: bool,
    pub error: Option<String>,
    pub focus: FocusHandle,
    pub return_focus: Option<FocusHandle>,
    pub material: crate::widgets::dialog::Material,
}

impl Modal {
    fn new(
        path: String,
        name: String,
        prefix: String,
        focus: FocusHandle,
        return_focus: Option<FocusHandle>,
    ) -> Self {
        Self {
            path,
            name,
            prefix,
            remove_prefix: false,
            remove_settings: false,
            remove_only: false,
            busy: false,
            error: None,
            focus,
            return_focus,
            material: Default::default(),
        }
    }

    fn effective_prefix(&self) -> bool {
        !self.remove_only && self.remove_prefix
    }

    fn effective_settings(&self) -> bool {
        !self.remove_only && self.remove_settings
    }

    fn can_confirm(&self) -> bool {
        !self.busy && (self.remove_only || self.remove_prefix || self.remove_settings)
    }
}

impl Shell {
    pub(crate) fn request_game_uninstall(
        &mut self,
        game: &LibraryGame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.library_mutation_busy() || self.installation_busy {
            return;
        }
        match self.services.uninstall_target(game) {
            Ok(UninstallTarget::PeliGames { path, name, prefix }) => {
                let return_focus = window.focused(cx);
                let focus = cx.focus_handle();
                window.focus(&focus);
                self.library_uninstall.modal =
                    Some(Modal::new(path, name, prefix, focus, return_focus));
                cx.notify();
            }
            Ok(UninstallTarget::Steam { app_id }) => {
                let host = self.services.clone();
                let title = self
                    .i18n
                    .section("ui-prefix-uninstall-modal", "uninstall_2");
                self.library_uninstall.task = Some(cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move { host.request_steam_uninstall(&app_id) })
                        .await;
                    if let Err(err) = res {
                        let _ = this.update(cx, |s, cx| {
                            s.message = Some(format!("{title}: {err}"));
                            cx.notify();
                        });
                    }
                }));
            }
            Err(err) => {
                self.message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn close_game_uninstall(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_uninstall.busy() {
            return;
        }
        if let Some(modal) = self.library_uninstall.modal.take() {
            if let Some(handle) = modal.return_focus {
                window.focus(&handle);
            }
            cx.notify();
        }
    }

    pub(crate) fn close_game_uninstall_on_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.library_uninstall.is_open() {
            return false;
        }
        self.close_game_uninstall(window, cx);
        true
    }

    fn confirm_game_uninstall(&mut self, cx: &mut Context<Self>) {
        let Some(modal) = self.library_uninstall.modal.as_mut() else {
            return;
        };
        if !modal.can_confirm()
            || self.library_scanning
            || (modal.effective_settings() && self.library_runtime.artwork_pending != 0)
        {
            return;
        }
        if !modal.remove_only && self.library_execution.is_active(&modal.path) {
            modal.error = Some(
                self.i18n
                    .section("ui-prefix-uninstall-modal", "close_game_first"),
            );
            cx.notify();
            return;
        }
        modal.busy = true;
        modal.error = None;
        let path = modal.path.clone();
        let remove_only = modal.remove_only;
        let options = UninstallOptions {
            remove_prefix: modal.remove_prefix,
            remove_settings: modal.remove_settings,
        };
        let host = self.services.clone();
        let home = self.isolated_home.clone();
        cx.notify();
        self.library_uninstall.task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if remove_only {
                        host.remove_peligames_library_entry(&path)
                            .map(|games| UninstallResult {
                                games,
                                cleared_workspaces: Default::default(),
                                warnings: Vec::new(),
                            })
                    } else {
                        host.uninstall_peligames_entry(&home, &path, options)
                    }
                })
                .await;
            let _ = this.update(cx, |s, cx| match res {
                Ok(result) => {
                    let game_name = s.library_uninstall.modal.take().map(|modal| modal.name);
                    s.set_library_games(result.games);
                    s.sync_selection_after_removal();
                    let count = s.preferences.details_workspaces.len();
                    s.preferences
                        .details_workspaces
                        .retain(|key, _| !result.cleared_workspaces.contains(key));
                    if s.preferences.details_workspaces.len() != count {
                        s.save_preferences(cx);
                    }
                    if !result.warnings.is_empty() {
                        s.record_notice(
                            "error",
                            game_name.as_deref(),
                            result.warnings.join("\n"),
                            cx,
                        );
                    }
                    cx.notify();
                }
                Err(error) => {
                    if let Some(m) = s.library_uninstall.modal.as_mut() {
                        m.busy = false;
                        m.error = Some(error);
                    }
                    cx.notify();
                }
            });
        }));
    }

    fn sync_selection_after_removal(&mut self) {
        if self.details_runtime.clear_if_removed(&self.games) {
            self.route = Route::Library;
        }
    }

    pub(crate) fn library_uninstall_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.library_uninstall.modal.as_ref()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let busy = modal.busy;
        let remove_only = modal.remove_only;
        let eff_prefix = modal.effective_prefix();
        let eff_settings = modal.effective_settings();
        let finishing_library_work =
            self.library_scanning || (eff_settings && self.library_runtime.artwork_pending != 0);
        let can_confirm = modal.can_confirm() && !finishing_library_work;
        let t = |key: &str| self.i18n.section("ui-prefix-uninstall-modal", key);
        let accent = Hsla::from(rgb(colors.accent));

        let summary = if remove_only {
            t(
                "only_this_entry_leaves_the_library_game_files_prefix_saves_settings_logs_and_shortcuts_s",
            )
        } else if eff_prefix {
            t("the_prefix_will_be_permanently_deleted_with_the_game_programs_and_saves_inside_it")
        } else {
            t("the_prefix_and_the_game_stay_on_disk_they_only_leave_the_library")
        };

        let summary = if remove_only {
            summary
        } else {
            format!(
                "{summary} {}",
                t(
                    "all_games_using_this_prefix_leave_the_library_with_their_shortcuts_complete_cleanup_incl"
                )
            )
        };

        let confirm_label = if busy {
            t("uninstalling")
        } else if finishing_library_work {
            t("finishing_library_work")
        } else if remove_only || !eff_prefix && !eff_settings {
            t("remove_from_library")
        } else if eff_prefix && eff_settings {
            t("uninstall_everything")
        } else {
            t("uninstall_2")
        };

        let option_card = |id: &'static str,
                           checked: bool,
                           disabled: bool,
                           title: String,
                           subtitle: String,
                           toggle: fn(&mut Modal),
                           cx: &mut Context<Self>| {
            let toggle = move |s: &mut Shell, cx: &mut Context<Shell>| {
                if let Some(modal) = s.library_uninstall.modal.as_mut() {
                    toggle(modal);
                    cx.notify();
                }
            };
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .p(px(12.))
                .rounded(px(12.))
                .border_1()
                .border_color(if checked {
                    accent.opacity(0.55)
                } else {
                    rgba(0xa0b1cc2e).into()
                })
                .when(checked, |d| d.bg(accent.opacity(0.08)))
                .flex()
                .items_start()
                .gap(px(12.))
                .when(disabled, |d| d.opacity(0.5))
                .when(!disabled, |d| {
                    d.focusable()
                        .tab_index(0)
                        .cursor_pointer()
                        .focus(|d| d.border_color(accent))
                        .on_click(cx.listener(move |s, _, _, cx| toggle(s, cx)))
                        .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                            if matches!(event.keystroke.key.as_str(), "space" | "enter") {
                                toggle(s, cx);
                                cx.stop_propagation();
                            }
                        }))
                })
                .child(
                    div()
                        .mt(px(2.))
                        .size(px(18.))
                        .flex_shrink_0()
                        .rounded(px(4.))
                        .border_1()
                        .border_color(if checked {
                            rgb(colors.accent)
                        } else {
                            rgb(colors.muted)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(checked, |d| {
                            d.bg(accent).child(
                                icons::icon_colored("interface-check", rgb(0x08101c)).size(px(14.)),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .text_size(px(13. * scale))
                                .line_height(px(18. * scale))
                                .font_weight(FontWeight::BOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .line_height(px(18. * scale))
                                .text_color(rgb(colors.muted))
                                .child(subtitle),
                        ),
                )
        };

        let prefix_card = option_card(
            "uninstall-opt-prefix",
            eff_prefix,
            busy || remove_only,
            t("remove_prefix"),
            t("deletes_the_wine_proton_folder_and_everything_installed_in_it_saves_included"),
            |modal| modal.remove_prefix = !modal.remove_prefix,
            cx,
        );
        let settings_card = option_card(
            "uninstall-opt-settings",
            eff_settings,
            busy || remove_only,
            t("delete_settings_logs_and_profiles"),
            t(
                "deletes_the_game_record_and_log_folders_when_removing_the_prefix_too_also_deletes_profil",
            ),
            |modal| modal.remove_settings = !modal.remove_settings,
            cx,
        );
        let only_card = option_card(
            "uninstall-opt-only-library",
            remove_only,
            busy,
            t("only_remove_from_library"),
            t("keeps_all_files_and_removes_only_this_peligames_entry"),
            |modal| {
                modal.remove_only = !modal.remove_only;
                modal.remove_prefix = false;
                modal.remove_settings = false;
            },
            cx,
        );

        let viewport = window.viewport_size();
        let side_padding = px(if viewport.width <= px(480.) { 16. } else { 24. });
        let layout_width = (viewport.width - px(32.)).clamp(px(1.), px(600.));
        let layout_height = (viewport.height - px(32.)).max(px(1.));
        let close_button = crate::widgets::dialog::form::close_button(cx, "uninstall-close", busy)
            .absolute()
            .top(px(9.))
            .right(px(10.))
            .border_color(accent.opacity(0.4))
            .when(!busy, |d| {
                d.focusable()
                    .tab_index(0)
                    .on_click(cx.listener(|s, _, w, cx| s.close_game_uninstall(w, cx)))
                    .on_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            s.close_game_uninstall(w, cx);
                            cx.stop_propagation();
                        }
                    }))
            });

        let panel = div()
            .id("prefix-uninstall-modal")
            .debug_selector(|| "prefix-uninstall-modal".into())
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .relative()
            .w(layout_width)
            .max_h(layout_height)
            .rounded(px(22.))
            .clip_corners()
            .overflow_hidden()
            .font_family(crate::widgets::typography::BODY)
            .text_color(rgb(colors.text))
            .flex()
            .flex_col()
            .child(modal.material.layer(colors))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .min_h(px(56.))
                    .pl(side_padding)
                    .pr(px(64.))
                    .py(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        icons::icon(cx, "library-trash")
                            .size(px(20.))
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .text_size(px(16. * scale))
                            .line_height(px(22. * scale))
                            .font_weight(FontWeight(650.))
                            .truncate()
                            .child(t("uninstall")),
                    )
                    .child(close_button),
            )
            .child(
                div()
                    .id("prefix-uninstall-body")
                    .relative()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(side_padding)
                    .pt(px(4.))
                    .pb(px(20.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .text_size(px(13.6 * scale))
                            .line_height(px(20. * scale))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .child(modal.name.clone()),
                            )
                            .when(!modal.prefix.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(12.8 * scale))
                                        .font_family("monospace")
                                        .text_color(rgb(colors.muted))
                                        .child(modal.prefix.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(prefix_card)
                            .child(settings_card)
                            .child(only_card),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .text_size(px(12. * scale))
                            .line_height(px(18. * scale))
                            .child(summary),
                    )
                    .when_some(modal.error.clone(), |d, err| {
                        d.child(
                            div()
                                .mt(px(10.))
                                .text_size(px(13. * scale))
                                .text_color(rgb(0xfca5a5))
                                .child(err),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(8.))
                    .px(side_padding)
                    .py(px(if viewport.width <= px(480.) { 12. } else { 14. }))
                    .border_t_1()
                    .border_color(rgba(0xa0b1cc1f))
                    .bg(rgba(0x00000014))
                    .child(
                        stateful_uninstall_button(
                            cx,
                            "uninstall-cancel",
                            t("cancel"),
                            false,
                            !busy,
                        )
                        .when(!busy, |d| {
                            d.on_click(cx.listener(|s, _, w, cx| s.close_game_uninstall(w, cx)))
                                .on_key_down(cx.listener(|s, event: &KeyDownEvent, w, cx| {
                                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                        s.close_game_uninstall(w, cx);
                                        cx.stop_propagation();
                                    }
                                }))
                        }),
                    )
                    .child(
                        stateful_uninstall_button(
                            cx,
                            "uninstall-confirm",
                            confirm_label,
                            true,
                            can_confirm,
                        )
                        .when(can_confirm, |d| {
                            d.on_click(cx.listener(|s, _, w, cx| {
                                if let Some(m) = s.library_uninstall.modal.as_ref() {
                                    w.focus(&m.focus);
                                }
                                s.confirm_game_uninstall(cx);
                            }))
                            .on_key_down(cx.listener(
                                |s, event: &KeyDownEvent, _, cx| {
                                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                        s.confirm_game_uninstall(cx);
                                        cx.stop_propagation();
                                    }
                                },
                            ))
                        }),
                    ),
            );

        Some(
            div()
                .id("prefix-uninstall-backdrop")
                .track_focus(&modal.focus)
                .tab_group()
                .tab_index(0)
                .tab_stop(false)
                .absolute()
                .inset_0()
                .bg(rgba(0x050810b0))
                .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.key == "escape" && s.close_game_uninstall_on_escape(w, cx) {
                        cx.stop_propagation();
                    }
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, w, cx| {
                        s.close_game_uninstall(w, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(panel)
                .into_any_element(),
        )
    }
}

fn stateful_uninstall_button(
    cx: &App,
    id: &'static str,
    label: String,
    primary: bool,
    enabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    let accent = Hsla::from(rgb(colors.accent));
    crate::widgets::button_frame(cx, id)
        .debug_selector(move || id.into())
        .h(px(36.))
        .px(px(12.))
        .rounded(px(10.))
        .text_size(px(13. * colors.text_scale))
        .font_weight(FontWeight::MEDIUM)
        .bg(if primary {
            accent.opacity(0.18)
        } else {
            rgba(0xa0b1cc12).into()
        })
        .border_color(if primary {
            accent.opacity(0.4)
        } else {
            rgba(0xa0b1cc33).into()
        })
        .when(enabled, |d| {
            d.focusable()
                .tab_index(0)
                .focus(|d| d.border_color(accent))
                .hover(|d| d.border_color(accent.opacity(0.5)))
        })
        .when(!enabled, |d| d.opacity(0.45).cursor_default())
        .child(label)
}
