//! Official launcher installation wizard modal (Runner -> Folder -> Review & Install).
use crate::{
    navigation::Route,
    state::Shell,
    widgets::{button, dialog, icons::icon, input::TextInput, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::installation::{
    DownloadedInstaller, InstalledProton, LauncherInstallRequest, LauncherRecipe,
};
use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WizardStep {
    Runner,
    Destination,
    Review,
    Progress,
}

impl WizardStep {
    fn index(self) -> u8 {
        match self {
            Self::Runner => 1,
            Self::Destination => 2,
            Self::Review | Self::Progress => 3,
        }
    }
}

pub struct LauncherWizardState {
    pub recipe: LauncherRecipe,
    pub step: WizardStep,
    pub runners: Vec<InstalledProton>,
    pub selected_proton: String,
    pub destination: Entity<TextInput>,
    pub reserved_destination: Option<PathBuf>,
    pub selected_deps: BTreeSet<String>,
    pub runner_loading: bool,
    pub busy: bool,
    pub cancelling: bool,
    pub cancel: Option<Arc<AtomicBool>>,
    pub error: Option<String>,
    pub completed: Option<String>,
    pub installer_override: Option<DownloadedInstaller>,
    pub focus: FocusHandle,
    pub material: dialog::Material,
}

impl Shell {
    fn wizard_text(&self, key: &str) -> String {
        self.i18n.section("ui-launcher-install-wizard", key)
    }

    pub fn open_launcher_wizard(
        &mut self,
        recipe_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let recipe = match self.services.launcher_recipes().and_then(|recipes| {
            recipes
                .into_iter()
                .find(|r| r.id == recipe_id)
                .ok_or_else(|| format!("Receita de launcher desconhecida: {recipe_id}."))
        }) {
            Ok(recipe) => recipe,
            Err(err) => {
                self.message = Some(err);
                cx.notify();
                return;
            }
        };
        let placeholder = self.wizard_text("dedicated_installation_folder");
        let destination = cx.new(|cx| TextInput::new(placeholder, cx));
        let focus = cx.focus_handle();
        window.focus(&focus);
        self.game_entry_open = false;
        let recipe_name = recipe.name.clone();
        self.launcher_wizard = Some(LauncherWizardState {
            recipe,
            step: WizardStep::Runner,
            runners: self.installation_runners.clone(),
            selected_proton: self.installation_proton.clone(),
            destination,
            reserved_destination: None,
            selected_deps: BTreeSet::new(),
            runner_loading: true,
            busy: false,
            cancelling: false,
            cancel: None,
            error: None,
            completed: None,
            installer_override: None,
            focus,
            material: dialog::Material::default(),
        });
        cx.notify();

        let service = self.services.clone();
        let home = self.isolated_home.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let runners = service.installation_runners(&home)?;
                    let reserved = service
                        .reserve_installation_destination(&home, &recipe_name)
                        .ok();
                    Ok::<_, String>((runners, reserved))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                let mut reserved_to_set = None;
                let Some(wizard) = s.launcher_wizard.as_mut() else {
                    return;
                };
                wizard.runner_loading = false;
                match result {
                    Ok((runners, reserved)) => {
                        if wizard.selected_proton.is_empty()
                            && let Some(first) = runners.first()
                        {
                            wizard.selected_proton = first.path.clone();
                        }
                        wizard.runners = runners;
                        if let Some(path) = reserved {
                            wizard.reserved_destination = Some(path.clone());
                            reserved_to_set = Some(path.to_string_lossy().into_owned());
                        }
                    }
                    Err(err) => wizard.error = Some(err),
                }
                if let Some(dest) = reserved_to_set {
                    let entity = wizard.destination.clone();
                    entity.update(cx, |input, cx| {
                        if input.content.trim().is_empty() {
                            input.set_content(dest, cx);
                        }
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn close_launcher_wizard(&mut self, cx: &mut Context<Self>) {
        if self.launcher_wizard.as_ref().is_some_and(|w| w.busy) {
            return;
        }
        if let Some(wizard) = self.launcher_wizard.take()
            && let Some(path) = wizard.reserved_destination
        {
            let _ = self.services.release_installation_destination(&path);
        }
        cx.notify();
    }

    pub fn pick_launcher_destination(&mut self, cx: &mut Context<Self>) {
        let Some(wizard) = self.launcher_wizard.as_ref() else {
            return;
        };
        if wizard.busy {
            return;
        }
        let title = self.wizard_text("choose_where_to_install_the_launcher");
        let start = self.isolated_home.clone();
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: false,
            directories: true,
            multiple: false,
            accept_label: None,
            title: Some(title.into()),
        });
        let _ = start;
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = prompt.await else {
                return;
            };
            let Some(chosen) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |s, cx| {
                let Some(wizard) = s.launcher_wizard.as_mut() else {
                    return;
                };
                if let Some(reserved) = wizard.reserved_destination.take() {
                    let _ = s.services.release_installation_destination(&reserved);
                }
                let entity = wizard.destination.clone();
                let next = chosen.to_string_lossy().into_owned();
                entity.update(cx, |input, cx| input.set_content(next, cx));
                cx.notify();
            });
        })
        .detach();
    }

    pub fn start_launcher_install(&mut self, cx: &mut Context<Self>) {
        let missing_dest = self.wizard_text("choose_where_to_install_the_launcher");
        let Some(wizard) = self.launcher_wizard.as_mut() else {
            return;
        };
        if wizard.busy || wizard.selected_proton.is_empty() {
            return;
        }
        let directory = wizard.destination.read(cx).content.trim().to_string();
        if directory.is_empty() {
            wizard.error = Some(missing_dest);
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        wizard.step = WizardStep::Progress;
        wizard.busy = true;
        wizard.cancelling = false;
        wizard.cancel = Some(cancel.clone());
        wizard.error = None;
        wizard.completed = None;
        wizard.reserved_destination = None;

        let request = LauncherInstallRequest {
            recipe_id: wizard.recipe.id.clone(),
            directory,
            proton: wizard.selected_proton.clone(),
            dependencies: wizard.selected_deps.iter().cloned().collect(),
            installer_override: wizard.installer_override.clone(),
        };
        let service = self.services.clone();
        let home = self.isolated_home.clone();
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.install_launcher(&home, request, cancel) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let done_text = s.wizard_text("launcher_added_to_your_library");
                match result {
                    Ok((_, games)) => {
                        s.set_library_games(games);
                        s.library_filter = "Launchers".into();
                        if let Some(wizard) = s.launcher_wizard.as_mut() {
                            wizard.busy = false;
                            wizard.cancel = None;
                            wizard.completed = Some(done_text);
                        }
                    }
                    Err(error) => {
                        if let Some(wizard) = s.launcher_wizard.as_mut() {
                            wizard.busy = false;
                            wizard.cancelling = false;
                            wizard.cancel = None;
                            wizard.step = WizardStep::Review;
                            wizard.error = Some(error);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn cancel_launcher_install(&mut self, cx: &mut Context<Self>) {
        if let Some(wizard) = self.launcher_wizard.as_mut()
            && let Some(cancel) = wizard.cancel.as_ref()
        {
            wizard.cancelling = true;
            cancel.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }

    pub(crate) fn launcher_wizard_layer(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let wizard = self.launcher_wizard.as_ref()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let recipe = wizard.recipe.clone();
        let step = wizard.step;
        let busy = wizard.busy;
        let completed = wizard.completed.clone();
        let error = wizard.error.clone();
        let dest_text = wizard.destination.read(cx).content.trim().to_string();
        let focus = wizard.focus.clone();

        let header = div()
            .flex()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(dialog::title(
                        recipe.name.clone(),
                        scale,
                        colors.accent,
                    ))
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child(
                                self.wizard_text("step_3")
                                    .replace("{{step_1}}", &step.index().to_string()),
                            ),
                    ),
            )
            .when(!busy, |d| {
                d.child(
                    button(cx, "launcher-wizard-close", icon(cx, "close").size(px(15.)))
                        .debug_selector(|| "launcher-wizard-close".into())
                        .flex_shrink_0()
                        .size(px(30.))
                        .p_0()
                        .rounded_full()
                        .on_click(cx.listener(|s, _, _, cx| s.close_launcher_wizard(cx))),
                )
            });

        let body: AnyElement = match step {
            WizardStep::Runner => {
                let runner_rows = div()
                    .id("launcher-wizard-runners")
                    .max_h(px(190.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(wizard.runners.iter().enumerate().map(|(i, runner)| {
                        let path = runner.path.clone();
                        let selected = wizard.selected_proton == path;
                        div()
                            .id(SharedString::from(format!("launcher-runner-{i}")))
                            .debug_selector(move || format!("launcher-runner-{i}"))
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(if selected {
                                Hsla::from(rgb(colors.accent)).opacity(0.6)
                            } else {
                                Hsla::from(colors.line)
                            })
                            .bg(if selected {
                                Hsla::from(rgb(colors.accent)).opacity(0.16)
                            } else {
                                rgba(0xffffff08).into()
                            })
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(13. * scale))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(runner.display_name()),
                            )
                            .when(selected, |d| {
                                d.child(
                                    icon(cx, "check")
                                        .size(px(15.))
                                        .text_color(rgb(colors.accent)),
                                )
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(w) = s.launcher_wizard.as_mut() {
                                    w.selected_proton = path.clone();
                                    cx.notify();
                                }
                            }))
                    }));
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(13.5 * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.wizard_text("prepare_installation")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5 * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.wizard_text("the_installer_comes_from_the_official_vendor_and_runs_in_a_dedicated_prefix_complete_set")),
                    )
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(px(10.))
                            .bg(rgba(0xf59e0b16))
                            .border_1()
                            .border_color(rgba(0xf59e0b44))
                            .text_size(px(12. * scale))
                            .child(self.wizard_text("these_recipes_are_experimental_launcher_updates_may_require_compatibility_adjustments")),
                    )
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.wizard_text("recommended_ge_proton_with_umu_choose_an_installed_runner_peligames_prepares_umu")),
                    )
                    .child(runner_rows)
                    .into_any_element()
            }
            WizardStep::Destination => div()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    div()
                        .text_size(px(13.5 * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.wizard_text("dedicated_installation_folder")),
                )
                .child(
                    div()
                        .text_size(px(12.5 * scale))
                        .text_color(rgb(colors.muted))
                        .child(self.wizard_text("choose_a_new_folder_existing_prefixes_and_installations_are_preserved")),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .id("launcher-dest-field")
                                .flex_1()
                                .min_w_0()
                                .min_h(px(40.))
                                .px(px(12.))
                                .rounded(px(10.))
                                .border_1()
                                .border_color(colors.line)
                                .bg(rgba(0xffffff0a))
                                .flex()
                                .items_center()
                                .child(wizard.destination.clone()),
                        )
                        .child(
                            button(
                                cx,
                                "launcher-browse-folder",
                                self.wizard_text("choose_folder"),
                            )
                            .debug_selector(|| "launcher-browse-folder".into())
                            .flex_shrink_0()
                            .on_click(cx.listener(|s, _, _, cx| s.pick_launcher_destination(cx))),
                        ),
                )
                .into_any_element(),
            WizardStep::Review => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(13.5 * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.wizard_text("review_and_install")),
                )
                .child(
                    div()
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(rgba(0xffffff08))
                        .border_1()
                        .border_color(colors.line)
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(review_row(
                            self.wizard_text("destination"),
                            dest_text.clone(),
                            scale,
                            colors.muted,
                        ))
                        .child(review_row(
                            self.wizard_text("source"),
                            recipe.download.url.clone(),
                            scale,
                            colors.muted,
                        )),
                )
                .when(!recipe.dependencies.is_empty(), |d| {
                    d.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12.5 * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.wizard_text("optional_components")),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5 * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(self.wizard_text("install_only_if_needed_components_have_their_own_licenses")),
                            )
                            .children(recipe.dependencies.iter().enumerate().map(|(i, dep)| {
                                let verb = dep.verb.clone();
                                let checked = wizard.selected_deps.contains(&verb);
                                div()
                                    .id(SharedString::from(format!("launcher-dep-{i}")))
                                    .debug_selector(move || format!("launcher-dep-{i}"))
                                    .px(px(10.))
                                    .py(px(8.))
                                    .rounded(px(8.))
                                    .border_1()
                                    .border_color(colors.line)
                                    .bg(rgba(0xffffff06))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .size(px(18.))
                                            .rounded(px(4.))
                                            .border_1()
                                            .border_color(if checked {
                                                Hsla::from(rgb(colors.accent))
                                            } else {
                                                Hsla::from(colors.line)
                                            })
                                            .bg(if checked {
                                                Hsla::from(rgb(colors.accent))
                                            } else {
                                                rgba(0x00000000).into()
                                            })
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .when(checked, |b| {
                                                b.child(icon(cx, "check").size(px(12.)).text_color(rgb(0x111111)))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .child(div().text_size(px(12.5 * scale)).font_weight(FontWeight::MEDIUM).child(dep.verb.clone()))
                                            .when(!dep.reason.is_empty(), |col| {
                                                col.child(div().text_size(px(11.5 * scale)).text_color(rgb(colors.muted)).child(dep.reason.clone()))
                                            }),
                                    )
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        if let Some(w) = s.launcher_wizard.as_mut() {
                                            if !w.selected_deps.remove(&verb) {
                                                w.selected_deps.insert(verb.clone());
                                            }
                                            cx.notify();
                                        }
                                    }))
                            })),
                    )
                })
                .child(
                    div()
                        .text_size(px(12. * scale))
                        .text_color(rgb(colors.muted))
                        .child(self.wizard_text("vendor_terms")),
                )
                .into_any_element(),
            WizardStep::Progress => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(14. * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(if completed.is_some() {
                            self.wizard_text("launcher_added_to_your_library")
                        } else if wizard.cancelling {
                            self.wizard_text("cancelling")
                        } else {
                            self.wizard_text("installing_launcher")
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5 * scale))
                        .text_color(rgb(colors.muted))
                        .child(if completed.is_some() {
                            self.wizard_text("library_added")
                        } else {
                            self.wizard_text("peligames_downloads_and_verifies_the_installer_prepares_the_prefix_and_opens_setup_compl")
                        }),
                )
                .into_any_element(),
        };

        let can_advance = match step {
            WizardStep::Runner => !wizard.selected_proton.is_empty(),
            WizardStep::Destination => !dest_text.is_empty(),
            WizardStep::Review => !wizard.selected_proton.is_empty() && !dest_text.is_empty() && !busy,
            WizardStep::Progress => false,
        };

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .pt(px(10.))
            .border_t_1()
            .border_color(colors.line)
            .child(match step {
                WizardStep::Destination | WizardStep::Review => {
                    button(cx, "launcher-wizard-back", self.wizard_text("back"))
                        .debug_selector(|| "launcher-wizard-back".into())
                        .on_click(cx.listener(|s, _, _, cx| {
                            if let Some(w) = s.launcher_wizard.as_mut() {
                                w.error = None;
                                w.step = match w.step {
                                    WizardStep::Destination => WizardStep::Runner,
                                    WizardStep::Review => WizardStep::Destination,
                                    other => other,
                                };
                                cx.notify();
                            }
                        }))
                        .into_any_element()
                }
                _ => div().into_any_element(),
            })
            .child(match step {
                WizardStep::Runner | WizardStep::Destination => {
                    button(cx, "launcher-wizard-next", self.wizard_text("next"))
                        .debug_selector(|| "launcher-wizard-next".into())
                        .bg(rgba(0xf9731633))
                        .border_color(rgba(0xf9731666))
                        .opacity(if can_advance { 1. } else { 0.45 })
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !can_advance {
                                return;
                            }
                            if let Some(w) = s.launcher_wizard.as_mut() {
                                w.error = None;
                                w.step = match w.step {
                                    WizardStep::Runner => WizardStep::Destination,
                                    WizardStep::Destination => WizardStep::Review,
                                    other => other,
                                };
                                cx.notify();
                            }
                        }))
                        .into_any_element()
                }
                WizardStep::Review => button(
                    cx,
                    "launcher-wizard-install",
                    self.wizard_text("download_and_install"),
                )
                .debug_selector(|| "launcher-wizard-install".into())
                .bg(rgba(0xf9731633))
                .border_color(rgba(0xf9731666))
                .opacity(if can_advance { 1. } else { 0.45 })
                .on_click(cx.listener(move |s, _, _, cx| {
                    if can_advance {
                        s.start_launcher_install(cx);
                    }
                }))
                .into_any_element(),
                WizardStep::Progress => {
                    if completed.is_some() {
                        button(cx, "launcher-wizard-done", self.wizard_text("done"))
                            .debug_selector(|| "launcher-wizard-done".into())
                            .bg(rgba(0xf9731633))
                            .border_color(rgba(0xf9731666))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.launcher_wizard = None;
                                s.navigate(Route::Library, cx);
                            }))
                            .into_any_element()
                    } else {
                        button(
                            cx,
                            "launcher-wizard-cancel",
                            self.wizard_text("cancel_installation"),
                        )
                        .debug_selector(|| "launcher-wizard-cancel".into())
                        .on_click(cx.listener(|s, _, _, cx| s.cancel_launcher_install(cx)))
                        .into_any_element()
                    }
                }
            });

        Some(
            div()
                .id("launcher-wizard-backdrop")
                .debug_selector(|| "launcher-wizard-backdrop".into())
                .absolute()
                .top(px(50.))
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
                    cx.listener(|s, _, _, cx| {
                        s.close_launcher_wizard(cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("launcher-wizard-dialog")
                        .debug_selector(|| "launcher-wizard-dialog".into())
                        .relative()
                        .overflow_hidden()
                        .w(px(560.))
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
                        .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.key == "escape" {
                                s.close_launcher_wizard(cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(wizard.material.layer(colors))
                        .child(
                            div()
                                .relative()
                                .flex()
                                .flex_col()
                                .gap(px(14.))
                                .child(header)
                                .when_some(error, |d, msg| {
                                    d.child(
                                        div()
                                            .p(px(10.))
                                            .rounded(px(10.))
                                            .bg(rgba(0xef44441a))
                                            .border_1()
                                            .border_color(rgba(0xef444455))
                                            .text_size(px(12. * scale))
                                            .text_color(rgb(0xfca5a5))
                                            .child(msg),
                                    )
                                })
                                .child(body)
                                .child(footer),
                        ),
                )
                .into_any_element(),
        )
    }
}

fn review_row(label: String, value: String, scale: f32, muted: u32) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(10.))
        .child(
            div()
                .flex_shrink_0()
                .w(px(86.))
                .text_size(px(12. * scale))
                .text_color(rgb(muted))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12. * scale))
                .child(value),
        )
        .into_any_element()
}
