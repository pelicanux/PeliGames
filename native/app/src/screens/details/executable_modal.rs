//! ExecutableChoiceModal: allows choosing the installation's primary executable and hiding helpers.

use super::{settings_state::ExecutableChoiceModal, *};
use gpui::{prelude::*, *};

fn format_prefix_relative(executable: &str) -> String {
    let lower = executable.to_ascii_lowercase();
    if let Some(pos) = lower.find("/drive_c/") {
        format!("C:/{}", &executable[pos + "/drive_c/".len()..])
    } else {
        executable.to_string()
    }
}

impl Shell {
    pub(super) fn open_executable_choice_modal(
        &mut self,
        game: &LibraryGame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = game.id().to_string();
        let focus = cx.focus_handle();
        window.focus(&focus);
        self.details_runtime.settings.executable_modal = Some(ExecutableChoiceModal {
            selected: path.clone(),
            choices: vec![game.clone()],
            busy: true,
            error: None,
            focus,
            material: crate::widgets::dialog::Material::default(),
        });
        cx.notify();
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.executable_choices(&path) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let Some(modal) = s.details_runtime.settings.executable_modal.as_mut() else {
                    return;
                };
                modal.busy = false;
                match result {
                    Ok(choices) if !choices.is_empty() => {
                        modal.choices = choices;
                    }
                    Ok(_) => {
                        modal.error = Some("Nenhum outro executável encontrado.".into());
                    }
                    Err(error) => modal.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn close_executable_choice_modal(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.details_runtime.settings.executable_modal = None;
        if let Some(focus) = self.details_runtime.focus.as_ref() {
            window.focus(focus);
        }
        cx.notify();
    }

    pub(super) fn confirm_executable_choice(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(modal) = self.details_runtime.settings.executable_modal.as_mut() else {
            return;
        };
        if modal.busy || modal.selected.trim().is_empty() {
            return;
        }
        modal.busy = true;
        modal.error = None;
        let selected = modal.selected.clone();
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let chosen = host.choose_executable(&selected)?;
                    let meta = host.game_metadata(&sources, &chosen)?;
                    let adv = host
                        .game_advanced_settings(&sources, &chosen)
                        .unwrap_or_default();
                    let games = host.library()?;
                    Ok::<_, String>((chosen, meta, adv, games))
                })
                .await;
            let _ = this.update_in(cx, |s, window, cx| {
                match result {
                    Ok((chosen, meta, adv, games)) => {
                        s.details_runtime.settings.executable_modal = None;
                        s.set_library_games(games);
                        s.details_runtime.selected = Some(chosen.clone());
                        s.details_runtime.metadata = Some(meta);
                        s.details_runtime.settings.draft = adv;
                        s.details_runtime.settings.sync_from_draft(&chosen, cx);
                        if let Some(focus) = s.details_runtime.focus.as_ref() {
                            window.focus(focus);
                        }
                    }
                    Err(error) => {
                        if let Some(m) = s.details_runtime.settings.executable_modal.as_mut() {
                            m.busy = false;
                            m.error = Some(error);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn executable_choice_layer(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.details_runtime.settings.executable_modal.as_ref()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let busy = modal.busy;
        let selected = modal.selected.clone();
        let focus = modal.focus.clone();

        Some(
            div()
                .id("executable-choice-backdrop")
                .debug_selector(|| "executable-choice-backdrop".into())
                .absolute()
                .top(px(crate::screens::titlebar::height(cx)))
                .bottom_0()
                .left_0()
                .right_0()
                .occlude()
                .bg(rgba(0x00000090)).backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, w, cx| {
                        shell.close_executable_choice_modal(w, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("executable-choice-dialog")
                        .debug_selector(|| "executable-choice-dialog".into())
                        .relative()
                        .overflow_hidden()
                        .w(px(540.))
                        .max_w(relative(0.92))
                        .p(px(22.))
                        .rounded(px(20.))
                        .border_1()
                        .border_color(colors.line)
                        .text_color(rgb(colors.text))
                        .track_focus(&focus)
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.stop_propagation()),
                        )
                        .on_key_down(cx.listener(|shell, e: &KeyDownEvent, w, cx| {
                            if e.keystroke.key == "escape" {
                                shell.close_executable_choice_modal(w, cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(modal.material.layer(colors))
                        .child(
                            div()
                                .relative()
                                .flex()
                                .flex_col()
                                .gap(px(12.))
                                .child(div().flex().child(crate::widgets::dialog::form::heading(
                                    cx,
                                    "details-play",
                                    "Escolher executável principal".into(),
                                )))
                                .child(
                                    div()
                                        .text_size(px(13. * scale))
                                        .text_color(rgb(colors.muted))
                                        .child("Os demais executáveis descobertos ficam ocultos nas futuras verificações até que você altere novamente."),
                                )
                                .child(
                                    div()
                                        .id("executable-choice-list")
                                        .max_h(px(280.))
                                        .overflow_y_scroll()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.))
                                        .children(modal.choices.iter().enumerate().map(|(idx, choice)| {
                                            let is_selected = choice.id() == selected;
                                            let choice_path = choice.id().to_string();
                                            let display_path = format_prefix_relative(
                                                choice.executable.as_deref().unwrap_or(&choice_path),
                                            );
                                            div()
                                                .id(SharedString::from(format!("exe-choice-{idx}")))
                                                .debug_selector(move || format!("exe-choice-{idx}"))
                                                .p(px(10.))
                                                .rounded(px(12.))
                                                .border_1()
                                                .border_color(if is_selected {
                                                    rgb(colors.accent).into()
                                                } else {
                                                    colors.line
                                                })
                                                .bg(colors.card)
                                                .cursor_pointer()
                                                .flex()
                                                .flex_col()
                                                .gap(px(2.))
                                                .child(div().text_size(px(13. * scale)).font_weight(FontWeight::SEMIBOLD).child(choice.info.name.clone()))
                                                .child(div().text_size(px(11. * scale)).text_color(rgb(colors.muted)).child(display_path))
                                                .on_click(cx.listener(move |shell, _, _, cx| {
                                                    if let Some(m) = shell.details_runtime.settings.executable_modal.as_mut() {
                                                        m.selected = choice_path.clone();
                                                        cx.notify();
                                                    }
                                                }))
                                        })),
                                )
                                .children(modal.error.clone().map(|err| {
                                    div().text_size(px(12. * scale)).text_color(rgb(0xf87171)).child(err)
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .justify_end()
                                        .gap(px(8.))
                                        .child(
                                            button(cx, "exe-choice-cancel", "Cancelar").on_click(
                                                cx.listener(|shell, _, w, cx| {
                                                    shell.close_executable_choice_modal(w, cx);
                                                }),
                                            ),
                                        )
                                        .child(
                                            button(cx, "exe-choice-confirm", "Confirmar escolha")
                                                .debug_selector(|| "exe-choice-confirm".into())
                                                .when(!busy, |b| {
                                                    b.on_click(cx.listener(|shell, _, w, cx| {
                                                        shell.confirm_executable_choice(w, cx);
                                                    }))
                                                }),
                                        ),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
