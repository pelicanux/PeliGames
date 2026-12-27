//! The questions before the installation: name, location and review.
use super::{
    Assistant, Mode, Step,
    card::{CardState, cards, file_name},
    location::Place,
    look::{Kind, Look},
    selector::Selector,
};
use crate::widgets::{hint, icons, icons::action_badge, input::TextInput, toggle};
use gpui::{prelude::*, *};

impl Assistant {
    fn input(&self, input: &Entity<TextInput>, look: Look, window: &Window, cx: &App) -> Div {
        let focused = input.read(cx).focus_handle(cx).is_focused(window);
        look.field(focused, input.clone())
    }

    fn step_labels(&self) -> [String; 5] {
        let action = match self.mode {
            Some(Mode::Add) => "add",
            Some(Mode::Repair) => "repair",
            _ => "install",
        };
        ["name", "location", "Proton", "review", action].map(|key| match key {
            "Proton" => key.into(),
            key => self.text(key),
        })
    }

    pub(super) fn progress(&self, look: Look) -> Option<AnyElement> {
        let current = match self.step {
            Step::Name => 0,
            Step::Location => 1,
            Step::Proton => 2,
            Step::Review => 3,
            Step::Running => 4,
            Step::Start | Step::Done | Step::Removed => return None,
        };
        let accent = rgb(look.accent);
        let bars = (0..5).map(|index| {
            div()
                .flex_1()
                .h(px(4.))
                .rounded_full()
                .bg(if index < current { accent } else { look.track })
                .when(index == current, |bar| {
                    bar.child(div().w(relative(0.5)).h_full().rounded_l_full().bg(accent))
                })
        });
        let labels = self.step_labels().into_iter().enumerate().map(|(index, label)| {
            div()
                .when(index == current, |label| {
                    label
                        .text_color(rgb(look.text))
                        .font_weight(FontWeight::BOLD)
                })
                .child(label)
        });
        Some(
            div()
                .debug_selector(|| "installer-progress".into())
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(6.))
                .child(div().flex().gap(px(6.)).children(bars))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(look.rem(0.75))
                        .text_color(rgb(look.muted))
                        .children(labels),
                )
                .into_any_element(),
        )
    }

    pub(super) fn name_step(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut content = vec![
            look.heading(self.text("what_is_the_name_of_the_game_or_program"))
                .into_any_element(),
            self.input(&self.name, look, window, cx)
                .debug_selector(|| "installer-name".into())
                .into_any_element(),
            look.hint(self.text("the_default_prefix_folder_will_use_this_name_choose"))
                .into_any_element(),
        ];
        if !self.valid_file() {
            let label = if self.mode == Some(Mode::Install) {
                "select_installer"
            } else {
                "select_executable"
            };
            content.push(
                look.button(
                    "installer-choose-file",
                    Some("folderSearch"),
                    self.text(label),
                    Kind::Plain,
                    false,
                )
                .on_click(cx.listener(|assistant, _, window, cx| {
                    assistant.choose_file(window, cx)
                }))
                .into_any_element(),
            );
        }
        content
    }

    pub(super) fn location_step(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let adding = self.mode == Some(Mode::Add);
        let heading = look.heading(self.text(if adding {
            "where_should_the_prefix_be_created"
        } else {
            "where_should_it_be_installed"
        }));
        let heading = div()
            .flex()
            .flex_wrap()
            .flex_shrink_0()
            .items_baseline()
            .gap_x(px(16.))
            .gap_y(px(6.))
            .child(heading)
            .when(adding, |heading| {
                heading.child(
                    look.hint(self.text("a_folder_with_the_windows_environment_used_by_the"))
                        .mt_0()
                        .flex_1()
                        .min_w(px(150.))
                        .text_size(look.rem(0.75)),
                )
            });
        let place = self.location.place();
        let pressed = |kind: Place| CardState {
            pressed: place == Some(kind),
            ..CardState::default()
        };
        let mut content = vec![
            heading.into_any_element(),
            cards([
                look.card(
                    "installer-default-folder",
                    action_badge(
                        "entry-download",
                        rgb(look.accent_high),
                        rgb(look.accent_low),
                    ),
                    self.text("default_folder"),
                    self.text("peligames_games_folder_set_in_settings"),
                    pressed(Place::Default),
                )
                .on_click(cx.listener(|assistant, _, window, cx| {
                    assistant.choose_default_folder(window, cx)
                })),
                look.card(
                    "installer-other-folder",
                    action_badge("folder", rgb(0xffb54d), rgb(0xef6a17)),
                    self.text("choose_another"),
                    self.text("opens_the_system_folder_picker_starting_in_mnt"),
                    pressed(Place::Custom),
                )
                .on_click(cx.listener(|assistant, _, window, cx| {
                    assistant.choose_folder(window, cx)
                })),
            ]),
        ];
        let Some(directory) = self.location.directory(&self.name(cx)) else {
            content.push(
                look.hint(self.text("choose_one_of_the_options_to_continue"))
                    .into_any_element(),
            );
            return content;
        };
        content.push(look.label(self.text("chosen_location")).into_any_element());
        let change = look
            .control(div().id("installer-change-folder"), false, 1.)
            .debug_selector(|| "installer-change-folder".into())
            .size(px(32.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(9.))
            .border_1()
            .border_color(look.line)
            .bg(look.card)
            .tooltip(hint::label(self.text("change_installation_location")))
            .child(icons::icon_colored("folderSearch", rgb(look.text)).size(px(16.)))
            .on_click(cx.listener(|assistant, _, window, cx| assistant.choose_folder(window, cx)));
        content.push(
            div()
                .id("installer-directory")
                .debug_selector(|| "installer-directory".into())
                .flex_shrink_0()
                .when(!directory.is_empty(), |field| {
                    field.tooltip(hint::label(directory))
                })
                .child(self.input(&self.directory, look, window, cx).child(change))
                .into_any_element(),
        );
        content
    }

    /// Where the game is, or will be.
    pub(super) fn destination(&self, cx: &App) -> String {
        if self.mode == Some(Mode::Repair) {
            return self
                .target()
                .map(|target| target.program.prefix.clone())
                .unwrap_or_default();
        }
        self.location.directory(&self.name(cx)).unwrap_or_default()
    }

    fn switch_row(
        &self,
        title: String,
        detail: String,
        switch: Stateful<Div>,
        look: Look,
    ) -> AnyElement {
        look.panel()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(12.))
            .px(px(14.))
            .py(px(12.))
            .child(
                div().flex_1().min_w_0().child(title).child(
                    div()
                        .mt(px(2.))
                        .text_color(rgb(look.muted))
                        .text_size(look.rem(0.75))
                        .child(detail),
                ),
            )
            .child(switch)
            .into_any_element()
    }

    pub(super) fn review_step(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let repairing = self.mode == Some(Mode::Repair);
        let shortcuts = &self.shortcuts;
        let unknown = repairing && (shortcuts.checking || shortcuts.failed);
        let existing = repairing && !shortcuts.existing.is_empty();
        let mut content = vec![
            look.heading(self.text("review_before_continuing"))
                .into_any_element(),
        ];
        if repairing {
            content.push(
                self.input(&self.name, look, window, cx)
                    .debug_selector(|| "installer-name".into())
                    .into_any_element(),
            );
            content.push(look.label(self.text("executable")).into_any_element());
            content.push(self.selector(Selector::Repair, self.busy, look, cx));
        }
        let title = match (repairing, existing) {
            (true, _) if shortcuts.checking => "checking_shortcuts",
            (true, _) if shortcuts.failed => "could_not_check_shortcuts",
            (_, true) => "remove_desktop_shortcut",
            _ => "create_desktop_shortcut",
        };
        let detail = if existing {
            "this_game_already_has_a_desktop_shortcut"
        } else {
            "starts_the_game_directly_without_opening_peligames"
        };
        let disabled = self.busy || unknown;
        let on = if existing {
            shortcuts.remove
        } else {
            shortcuts.create
        };
        let switch = look
            .control(
                toggle::option(cx, "installer-shortcut", on, false),
                disabled,
                0.5,
            )
            .debug_selector(|| "installer-shortcut".into())
            .when(!disabled, |switch| {
                switch.on_click(cx.listener(|assistant, _, _, cx| {
                    assistant.shortcuts.toggle_first();
                    cx.notify();
                }))
            });
        content.push(self.switch_row(self.text(title), self.text(detail), switch, look));
        if existing {
            let switch = look
                .control(
                    toggle::option(cx, "installer-update-shortcut", shortcuts.update, false),
                    disabled,
                    0.5,
                )
                .debug_selector(|| "installer-update-shortcut".into())
                .when(!disabled, |switch| {
                    switch.on_click(cx.listener(|assistant, _, _, cx| {
                        assistant.shortcuts.toggle_update();
                        cx.notify();
                    }))
                });
            content.push(self.switch_row(
                self.text("update_shortcut_when_repairing_2"),
                self.text("points_the_shortcut_to_the_chosen_executable_and_proton"),
                switch,
                look,
            ));
        }
        let destination = self.destination(cx);
        let proton = self.proton.value.clone();
        let shown_proton = file_name(&proton).to_owned();
        let value = |id: &'static str, shown: String, full: String| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .truncate()
                .when(!full.is_empty(), |value| value.tooltip(hint::label(full)))
                .child(shown)
        };
        content.push(
            look.panel()
                .flex()
                .flex_shrink_0()
                .gap(px(14.))
                .px(px(14.))
                .py(px(12.))
                .text_size(look.rem(0.8125))
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .text_color(rgb(look.muted))
                        .child(self.text("destination_2"))
                        .child("Proton"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(value(
                            "installer-destination",
                            destination.clone(),
                            destination,
                        ))
                        .child(value("installer-chosen-proton", shown_proton, proton)),
                )
                .into_any_element(),
        );
        content.push(
            look.hint(self.text(match self.mode {
                Some(Mode::Add) => "the_executable_will_be_added_to_the_library_with",
                Some(Mode::Repair) => "the_prefix_will_be_updated_if_the_selected_proton",
                _ => "the_windows_installer_will_open_its_own_windows_finish",
            }))
            .into_any_element(),
        );
        content
    }

    fn can_continue(&self, cx: &App) -> bool {
        !self.busy
            && match self.step {
                Step::Name => !self.name(cx).is_empty() && self.valid_file(),
                Step::Location => !self.destination(cx).trim().is_empty() && self.valid_file(),
                _ => !self.proton.value.is_empty(),
            }
    }

    pub(super) fn can_finish(&self, cx: &App) -> bool {
        !self.busy
            && !(self.mode == Some(Mode::Repair)
                && (self.shortcuts.checking || self.shortcuts.failed))
            && !self.name(cx).is_empty()
            && self.valid_file()
            && !self.proton.value.is_empty()
            && !self.destination(cx).trim().is_empty()
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            Step::Location => self.enter(Step::Name, window, cx),
            Step::Proton if self.mode != Some(Mode::Repair) => {
                self.enter(Step::Location, window, cx)
            }
            Step::Review => self.enter(Step::Proton, window, cx),
            _ => self.back_to_start(window, cx),
        }
    }

    fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = match self.step {
            Step::Name => Step::Location,
            Step::Location => Step::Proton,
            _ => Step::Review,
        };
        self.enter(next, window, cx);
    }

    /// Buttons below the content.
    pub(super) fn actions(&self, look: Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let row = div().flex().flex_shrink_0().gap(px(10.)).mt(px(2.));
        let row = match self.step {
            Step::Name | Step::Location | Step::Proton | Step::Review => row
                .child(
                    look.button(
                        "installer-back",
                        Some("installer-back"),
                        self.text("back"),
                        Kind::Plain,
                        self.busy,
                    )
                    .when(!self.busy, |button| {
                        button.on_click(
                            cx.listener(|assistant, _, window, cx| assistant.back(window, cx)),
                        )
                    }),
                )
                .child(if self.step == Step::Review {
                    self.finish_button(look, cx)
                } else {
                    let disabled = !self.can_continue(cx);
                    look.button(
                        "installer-next",
                        None,
                        self.text("next"),
                        Kind::Primary,
                        disabled,
                    )
                    .flex_1()
                    .child(
                        icons::icon_colored("details-play", rgb(0xffffff))
                            .relative()
                            .size(px(17.)),
                    )
                    .when(!disabled, |button| {
                        button.on_click(
                            cx.listener(|assistant, _, window, cx| assistant.advance(window, cx)),
                        )
                    })
                }),
            Step::Running => row.child(self.cancel_button(look, cx)),
            Step::Done if self.choosing => return None,
            Step::Done | Step::Removed => row
                .child(
                    look.button(
                        "installer-finish",
                        None,
                        self.text("finish"),
                        Kind::Plain,
                        self.busy,
                    )
                    .flex_1()
                    .when(!self.busy, |button| {
                        button.on_click(
                            cx.listener(|assistant, _, window, cx| assistant.close(window, cx)),
                        )
                    }),
                )
                .child(
                    look.button(
                        "installer-open",
                        None,
                        self.text("open_in_peligames"),
                        Kind::Plain,
                        self.busy,
                    )
                    .flex_1()
                    .when(!self.busy, |button| {
                        button.on_click(cx.listener(|assistant, _, window, cx| {
                            assistant.open_launcher(assistant.chosen.clone(), window, cx)
                        }))
                    }),
                ),
            Step::Start => return None,
        };
        Some(row.into_any_element())
    }

    fn finish_button(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let (glyph, key) = match (self.mode, self.busy) {
            (Some(Mode::Add), true) => ("folder", "adding"),
            (Some(Mode::Add), false) => ("folder", "add"),
            (Some(Mode::Repair), busy) => ("repair", if busy { "saving" } else { "repair" }),
            (_, busy) => ("entry-download", if busy { "saving" } else { "install" }),
        };
        let disabled = !self.can_finish(cx);
        look.button(
            "installer-start",
            Some(glyph),
            self.text(key),
            Kind::Primary,
            disabled,
        )
        .flex_1()
        .when(!disabled, |button| {
            button.on_click(cx.listener(|assistant, _, window, cx| assistant.install(window, cx)))
        })
    }
}
