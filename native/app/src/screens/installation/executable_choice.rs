//! Choose the primary executable after the Windows installer has exited.
use crate::{
    screens::titlebar,
    state::Shell,
    widgets::{dialog, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::installation::ExecutableCandidate;
use std::path::Path;

pub(in crate::screens) struct State {
    candidates: Vec<ExecutableCandidate>,
    selected: Option<usize>,
    busy: bool,
    error: Option<String>,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    focus_requested: bool,
    material: dialog::Material,
}

impl Shell {
    pub(in crate::screens) fn offer_installation_executables(
        &mut self,
        candidates: Vec<ExecutableCandidate>,
        cx: &mut Context<Self>,
    ) {
        self.installation_layout.executable_choice = Some(State {
            candidates,
            selected: None,
            busy: false,
            error: None,
            focus: cx.focus_handle(),
            return_focus: None,
            focus_requested: true,
            material: Default::default(),
        });
    }

    fn keep_installation_executables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .installation_layout
            .executable_choice
            .as_ref()
            .is_some_and(|state| state.busy)
        {
            return;
        }
        if let Some(state) = self.installation_layout.executable_choice.take() {
            if let Some(focus) = state.return_focus {
                window.focus(&focus);
            }
            cx.notify();
        }
    }

    fn confirm_installation_executable(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.installation_layout.executable_choice.as_mut() else {
            return;
        };
        let Some(id) = state
            .selected
            .and_then(|selected| state.candidates.get(selected))
            .filter(|_| !state.busy)
            .map(|candidate| candidate.id.clone())
        else {
            return;
        };
        state.busy = true;
        state.error = None;
        let service = self.services.clone();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    service.choose_executable(&id)?;
                    service.library()
                })
                .await;
            let _ = this.update_in(cx, |shell, window, cx| {
                let Some(state) = shell.installation_layout.executable_choice.as_mut() else {
                    return;
                };
                state.busy = false;
                match result {
                    Ok(games) => {
                        shell.set_library_games(games);
                        shell.keep_installation_executables(window, cx);
                    }
                    Err(error) => state.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn installation_executable_choice_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.installation_layout.executable_choice.as_mut()?;
        if state.focus_requested {
            state.return_focus = window.focused(cx);
            window.focus(&state.focus);
            state.focus_requested = false;
        }
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let tr = |key| self.i18n.section("gameModes", key);
        let recommended = tr("chooseExecutableRecommended");
        let busy = state.busy;
        let mut list = div()
            .id("installation-executables")
            .max_h(px(248.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(7.));
        for (idx, candidate) in state.candidates.iter().enumerate() {
            let selected = state.selected == Some(idx);
            let name = Path::new(&candidate.executable)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(&candidate.executable)
                .to_string();
            let path = candidate.executable.split_once("/drive_c/").map_or_else(
                || candidate.executable.clone(),
                |(_, rest)| format!("C:/{rest}"),
            );
            let badge = if candidate.recommended {
                Some(recommended.clone())
            } else {
                candidate.source.clone()
            };
            list = list.child(
                div()
                    .id(("installation-executable", idx))
                    .when(!busy, |d| d.tab_index(0).focus(|d| d.border_color(accent)))
                    .px(px(11.))
                    .py(px(9.))
                    .border_1()
                    .rounded(px(10.))
                    .border_color(if selected {
                        accent.opacity(0.65)
                    } else {
                        p.line.into()
                    })
                    .bg(if selected {
                        accent.opacity(0.13)
                    } else {
                        p.card.into()
                    })
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .cursor_pointer()
                    .child(
                        div()
                            .size(px(15.))
                            .flex_shrink_0()
                            .rounded_full()
                            .border_1()
                            .border_color(if selected {
                                accent
                            } else {
                                rgb(p.muted).into()
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(selected, |d| {
                                d.child(div().size(px(7.)).rounded_full().bg(accent))
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(rgb(p.muted))
                                    .truncate()
                                    .child(path),
                            ),
                    )
                    .when_some(badge, |d, label| {
                        d.child(
                            div()
                                .flex_shrink_0()
                                .px(px(7.))
                                .py(px(3.))
                                .rounded_full()
                                .bg(accent.opacity(0.12))
                                .text_size(px(11.))
                                .text_color(accent)
                                .child(label),
                        )
                    })
                    .when(!busy, |d| {
                        d.hover(|d| d.border_color(accent.opacity(0.55)))
                            .on_click(cx.listener(move |shell, _, _, cx| {
                                shell.select_installation_executable(idx, cx)
                            }))
                    }),
            );
        }
        let body = div()
            .flex()
            .flex_col()
            .gap(px(11.))
            .child(
                div()
                    .text_color(rgb(p.muted))
                    .child(tr("chooseExecutableHint")),
            )
            .child(list)
            .when_some(state.error.clone(), |d, error| {
                d.child(div().text_color(rgb(0xf87171)).child(error))
            });
        let actions = div()
            .flex()
            .justify_end()
            .gap(px(8.))
            .child(
                dialog::form::action(
                    cx,
                    "installation-executables-keep",
                    "",
                    tr("chooseExecutableKeepAll"),
                    false,
                    busy,
                )
                .when(!busy, |d| {
                    d.tab_index(0)
                        .focus(|d| d.border_color(accent))
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.keep_installation_executables(window, cx);
                        }))
                }),
            )
            .child(
                dialog::form::action(
                    cx,
                    "installation-executables-confirm",
                    "interface-check",
                    tr("chooseExecutableConfirm"),
                    true,
                    busy || state.selected.is_none(),
                )
                .when(!busy && state.selected.is_some(), |d| {
                    d.tab_index(0)
                        .focus(|d| d.border_color(accent))
                        .on_click(cx.listener(|shell, _, window, cx| {
                            shell.confirm_installation_executable(window, cx);
                        }))
                }),
            );
        Some(dialog::form::modal(
            cx,
            dialog::form::Frame {
                id: "installation-executable-choice",
                close_id: "installation-executables-close",
                icon: "menu-document",
                top: px(titlebar::HEIGHT),
                title: tr("chooseExecutableTitle"),
                focus: &state.focus,
                material: &state.material,
                busy,
                scroll_body: true,
            },
            body,
            actions,
            Self::keep_installation_executables,
        ))
    }

    fn select_installation_executable(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(state) = self
            .installation_layout
            .executable_choice
            .as_mut()
            .filter(|state| !state.busy)
        {
            state.selected = Some(index);
            state.error = None;
            cx.notify();
        }
    }
}
