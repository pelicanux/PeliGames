//! Steam linkage actions in the details header and manual setup dialog.
use super::*;
use crate::widgets::{dialog::form, typography};
use peligames_desktop::steam_setup::{Action, Manual};

#[derive(Default)]
pub(super) struct State {
    action: Option<Action>,
    manual: Option<ManualDialog>,
}

struct ManualDialog {
    options: Manual,
    copied: bool,
    focus: FocusHandle,
    material: dialog::Material,
}

impl Shell {
    fn steam_text(&self, key: &str) -> String {
        self.i18n.section("ui-steam-pending-actions", key)
    }

    pub(super) fn steam_setup_actions(&self, blocked: bool, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let running = self.details_runtime.steam_setup.action;
        let disabled = blocked || running.is_some() || self.details_runtime.settings.busy;
        div()
            .w_full()
            .max_w(px(302.))
            .font_family(typography::BODY)
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(13. * colors.text_scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.steam_text("complete_steam_setup")),
            )
            .child(
                div()
                    .text_size(px(12. * colors.text_scale))
                    .text_color(rgb(colors.muted))
                    .child(self.steam_text("link_the_profile_in_the_game_s_launch_options")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.))
                    .child(
                        self.steam_setup_button(Action::Configure, disabled, cx)
                            .flex_1(),
                    )
                    .child(
                        self.steam_setup_button(Action::Revert, disabled, cx)
                            .flex_1(),
                    ),
            )
            .child(self.steam_setup_button(Action::Restart, disabled, cx))
            .into_any_element()
    }

    fn steam_setup_button(
        &self,
        action: Action,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, label) = match action {
            Action::Configure => ("steam-setup-configure", "configure_in_steam"),
            Action::Revert => ("steam-setup-revert", "revert_changes"),
            Action::Restart => (
                "steam-setup-restart",
                "restart_steam_and_apply_automatically",
            ),
            Action::Verify => ("steam-setup-verify", "i_added_it_verify"),
        };
        let busy = self.details_runtime.steam_setup.action == Some(action);
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        button_frame(cx, id)
            .font_family(typography::BODY)
            .text_size(px(13. * colors.text_scale))
            .font_weight(FontWeight::SEMIBOLD)
            .track_focus(&self.detail_control(id, cx))
            .tab_index(0)
            .min_w_0()
            .min_h(px(34.))
            .h_auto()
            .px(px(8.))
            .py(px(5.))
            .line_height(relative(1.25))
            .rounded(px(10.))
            .when(action == Action::Configure, |d| {
                d.bg(accent.opacity(0.37)).border_color(accent)
            })
            .child(
                div()
                    .min_w_0()
                    .text_center()
                    .child(self.steam_text(if busy { "please_wait" } else { label })),
            )
            .when(disabled && !busy, |d| d.opacity(0.52))
            .when(!disabled, |d| {
                d.hover(|d| d.border_color(accent).bg(accent.opacity(0.25)))
                    .on_click(cx.listener(move |s, _, _, cx| s.run_steam_setup(action, cx)))
                    .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            s.run_steam_setup(action, cx);
                            cx.stop_propagation();
                        }
                    }))
            })
    }

    fn run_steam_setup(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        if self.details_runtime.steam_setup.action.is_some()
            || self.details_runtime.settings.busy
            || self.library_execution.is_active(game.id())
        {
            return;
        }
        self.details_runtime.steam_setup.action = Some(action);
        cx.notify();
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        let key = crate::screens::library::model::identity(&game);
        let token = self.details_runtime.request.clone();
        let name = game.info.name.clone();
        cx.spawn(async move |this, cx| {
            let (result, metadata) = cx
                .background_executor()
                .spawn(async move {
                    let result = host.steam_setup(&sources, &game, action);
                    let metadata = (action != Action::Configure)
                        .then(|| host.game_metadata(&sources, &game).ok())
                        .flatten();
                    (result, metadata.map(|metadata| (game, metadata)))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                let selected = s.detail_matches(&key, &token);
                if selected {
                    s.details_runtime.steam_setup.action = None;
                    if let Some((game, metadata)) = metadata {
                        if !metadata.steam_pending {
                            s.details_runtime.steam_setup.manual = None;
                        }
                        s.details_runtime.metadata = Some(metadata);
                        if action == Action::Revert && result.is_ok() {
                            s.load_details_settings(&game, cx);
                        }
                    }
                }
                match result {
                    Ok(Some(manual)) if selected => {
                        s.details_runtime.steam_setup.manual = Some(ManualDialog {
                            options: manual,
                            copied: false,
                            focus: cx.focus_handle(),
                            material: Default::default(),
                        });
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => {
                        let message = s.steam_text(match action {
                            Action::Verify => "steam_options_verified_profile_preserved",
                            Action::Revert => "changes_reverted",
                            Action::Restart => "settings_applied_steam_restarted",
                            Action::Configure => return,
                        });
                        s.push_notice("info", Some(&name), message, None, cx);
                    }
                    Err(error) => s.push_notice("error", Some(&name), error, None, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn refresh_steam_setup(&self, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        if game.info.launcher != "Steam"
            || self.details_runtime.steam_setup.action.is_some()
            || self.details_runtime.settings.busy
            || self.details_runtime.metadata.is_none()
        {
            return;
        }
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        let token = self.details_runtime.request.clone();
        let key = crate::screens::library::model::identity(&game);
        cx.spawn(async move |this, cx| {
            if let Ok(pending) = cx
                .background_executor()
                .spawn(async move { host.steam_setup_pending(&sources, &game) })
                .await
            {
                let _ = this.update(cx, |s, cx| {
                    if s.detail_matches(&key, &token)
                        && !s.details_runtime.settings.busy
                        && s.details_runtime.steam_setup.action.is_none()
                        && let Some(metadata) = s.details_runtime.metadata.as_mut()
                        && metadata.steam_pending != pending
                    {
                        metadata.steam_pending = pending;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(super) fn close_steam_setup_dialog(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let state = &mut self.details_runtime.steam_setup;
        if state.manual.is_none() {
            return false;
        }
        if state.action.is_none() {
            state.manual = None;
            if let Some(focus) = self
                .details_runtime
                .controls
                .borrow()
                .get("steam-setup-configure")
            {
                window.focus(focus);
            }
            cx.notify();
        }
        true
    }

    pub(super) fn steam_setup_dialog(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = &self.details_runtime.steam_setup;
        let dialog = state.manual.as_ref()?;
        if !dialog.focus.contains_focused(window, cx) {
            window.focus(&dialog.focus);
        }
        let colors = palette(cx);
        let scale = colors.text_scale;
        let accent = Hsla::from(rgb(colors.accent));
        let line = dialog.options.line.clone();
        let pending = self
            .details_runtime
            .metadata
            .as_ref()
            .is_some_and(|meta| meta.steam_pending);
        let busy = state.action.is_some();
        let verifying = state.action == Some(Action::Verify);
        let proton = dialog
            .options
            .proton
            .as_deref()
            .and_then(|path| std::path::Path::new(path).file_name())
            .map(|name| {
                let name = name.to_string_lossy();
                let template = self.steam_text("select_proton_in_steam");
                if let Some((before, after)) =
                    template.split_once("<strong>{{protonName}}</strong>")
                {
                    let range = before.len()..before.len() + name.len();
                    StyledText::new(format!("{before}{name}{after}")).with_highlights([(
                        range,
                        HighlightStyle {
                            font_weight: Some(FontWeight::SEMIBOLD),
                            ..Default::default()
                        },
                    )])
                } else {
                    StyledText::new(template.replace("{{protonName}}", &name))
                }
            });
        let paragraph = |size: f32, color: u32, label: String| {
            div()
                .text_size(px(size * scale))
                .line_height(relative(1.6))
                .text_color(rgb(color))
                .whitespace_normal()
                .child(label)
        };
        let body = div()
            .font_family(typography::BODY)
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(paragraph(13., colors.muted, self.steam_text(
                "in_steam_open_game_properties_general_launch_options_and_replace_the_line_with_the_optio",
            )))
            .child(
                div().flex().flex_col().gap(px(8.))
                    .child(div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.steam_text("generated_launch_options")))
                    .child(div()
                        .id("steam-setup-command")
                        .debug_selector(|| "steam-setup-command".into())
                        .w_full()
                        .min_h(px(110.))
                        .px(px(16.))
                        .py(px(14.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(if colors.light { colors.card2 } else { rgba(0x0000003d) })
                        .font_family(typography::CODE)
                        .text_size(px(12. * scale))
                        .line_height(relative(1.7))
                        .whitespace_normal()
                        .overflow_x_scroll()
                        .child(line.clone())),
            )
            .when_some(proton, |body, hint| {
                body.child(div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .px(px(14.))
                    .py(px(12.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(accent.opacity(0.18))
                    .bg(accent.opacity(0.07))
                    .child(icon(cx, "hub-info").size(px(16.)).mt(px(3.)).text_color(accent).flex_shrink_0())
                    .child(div()
                        .min_w_0()
                        .text_size(px(13. * scale))
                        .line_height(relative(1.6))
                        .whitespace_normal()
                        .child(hint)))
            })
            .child(paragraph(12., colors.muted, self.steam_text(
                "add_this_command_once_and_use_i_added_it_verify_mangohud_frame_generation_and_variables_",
            )));

        let verify_label = self.steam_text(if verifying {
            "please_wait"
        } else if pending {
            "i_added_it_verify"
        } else {
            "no_pending_changes"
        });
        let verify = form::action(
            cx,
            "steam-setup-verify",
            "",
            verify_label,
            false,
            busy || !pending,
        )
        .when(!busy && pending, |d| {
            d.focusable()
                .tab_index(0)
                .on_click(cx.listener(|shell, _, _, cx| shell.run_steam_setup(Action::Verify, cx)))
        });
        let (copy_icon, copy_label) = if dialog.copied {
            ("interface-check", "copied")
        } else {
            ("library-copy", "copy_options")
        };
        let copy = form::action(
            cx,
            "steam-setup-copy",
            copy_icon,
            self.steam_text(copy_label),
            true,
            false,
        )
        .focusable()
        .tab_index(0)
        .on_click(cx.listener(move |shell, _, _, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(line.clone()));
            if let Some(dialog) = shell.details_runtime.steam_setup.manual.as_mut() {
                dialog.copied = true;
            }
            cx.notify();
        }));
        let actions = div()
            .font_family(typography::BODY)
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.))
            .child(
                verify
                    .h(px(38.))
                    .rounded(px(12.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(
                copy.h(px(38.))
                    .rounded(px(12.))
                    .font_weight(FontWeight::SEMIBOLD),
            );

        let top = px(crate::screens::titlebar::height(cx));
        Some(form::modal_with_width(
            cx,
            form::Frame {
                id: "steam-setup-dialog",
                close_id: "steam-setup-close",
                icon: "hub-settings",
                top,
                title: self.steam_text("configure_in_steam"),
                focus: &dialog.focus,
                material: &dialog.material,
                busy,
                scroll_body: true,
            },
            body,
            actions,
            |shell, window, cx| {
                shell.close_steam_setup_dialog(window, cx);
            },
            px(760.),
        ))
    }
}
