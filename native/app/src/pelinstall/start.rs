//! First step: what to do with the file, or with the game it already is in the library.
use super::{
    Assistant, Mode, Step,
    card::{CardState, cards, file_name},
    look::Look,
    selector::Selector,
};
use crate::widgets::icons::{self, action_badge};
use gpui::{prelude::*, *};
use peligames_desktop::pelinstall::Match;

/// Name of a copy, before the user changes it.
pub(super) fn copy_name(name: &str) -> String {
    format!("{name} (cópia)")
}

impl Assistant {
    pub(super) fn check_library(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.load_icon(cx);
        let Some(file) = self.opened.clone() else {
            return;
        };
        self.library.checking = true;
        self.run(
            window,
            cx,
            move |services, _| services.installer_matches(&file),
            |assistant, found, _, cx| {
                assistant.library.checking = false;
                match found {
                    Ok(matches) => assistant.library.matches = matches,
                    Err(error) => assistant.error = Some(error),
                }
                assistant.load_icon(cx);
            },
        );
    }

    pub(super) fn start_step(&self, look: Look, cx: &mut Context<Self>) -> Vec<AnyElement> {
        if self.library.checking {
            let status = self.text("checking_the_library");
            return vec![look.hint(status).into_any_element()];
        }
        match self.target() {
            Some(target) => self.entry_actions(target, look, cx),
            None => vec![
                look.heading(self.text("what_do_you_want_to_do"))
                    .into_any_element(),
                cards([
                    look.card(
                        "installer-install",
                        action_badge("entry-download", rgb(0x5aa9ff), rgb(0x2058d8)),
                        self.text("install"),
                        self.text("runs_the_installer_with_proton_and_adds_the_game"),
                        CardState::default(),
                    )
                    .on_click(cx.listener(|assistant, _, window, cx| {
                        assistant.begin(Mode::Install, window, cx)
                    })),
                    look.card(
                        "installer-add",
                        action_badge("plusCircle", rgb(0x3ee0a6), rgb(0x06946a)),
                        self.text("add"),
                        self.text("the_game_is_already_installed_only_creates_the_entry"),
                        CardState::default(),
                    )
                    .on_click(cx.listener(|assistant, _, window, cx| {
                        assistant.begin(Mode::Add, window, cx)
                    })),
                ]),
            ],
        }
    }

    fn entry_actions(
        &self,
        target: &Match,
        look: Look,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let program = &target.program;
        let mut detail = program.prefix.clone();
        if !program.proton.is_empty() {
            detail = format!("{detail} · {}", file_name(&program.proton));
        }
        let cover = program
            .cover
            .as_deref()
            .and_then(crate::screens::library::artwork::cached_local_artwork_path);
        let game = look
            .file_row()
            .debug_selector(|| "installer-entry".into())
            .child(
                div()
                    .w(px(42.))
                    .h(px(56.))
                    .flex_shrink_0()
                    .rounded(px(8.))
                    .bg(look.card_strong)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(match cover {
                        Some(cover) => img(cover)
                            .size_full()
                            .rounded(px(8.))
                            .object_fit(ObjectFit::Cover)
                            .into_any_element(),
                        None => icons::icon_colored("menu-gamepad", rgb(look.muted))
                            .size(px(20.))
                            .into_any_element(),
                    }),
            )
            .child(look.names(program.name.clone(), detail));
        let state = CardState {
            disabled: self.busy,
            ..CardState::default()
        };
        let enabled = !self.busy;
        let mut content = vec![game.into_any_element()];
        if self.library.matches.len() > 1 {
            content.push(self.selector(Selector::Entry, self.busy, look, cx));
        }
        content.push(
            look.heading(self.text("already_in_the_library"))
                .into_any_element(),
        );
        content.push(cards([
            look.card(
                "installer-repair",
                action_badge("repair", rgb(0xffb54d), rgb(0xef6a17)),
                self.text("repair"),
                self.text("updates_the_prefix_proton_and_shortcuts"),
                state,
            )
            .when(enabled, |card| {
                card.on_click(cx.listener(|assistant, _, window, cx| {
                    assistant.begin_repair(window, cx)
                }))
            }),
            look.card(
                "installer-duplicate",
                action_badge("library-copy", rgb(0xc28dff), rgb(0x7432e8)),
                self.text("duplicate"),
                self.text("installs_again_in_another_prefix"),
                state,
            )
            .when(enabled, |card| {
                card.on_click(cx.listener(|assistant, _, window, cx| {
                    assistant.begin_copy(window, cx)
                }))
            }),
            look.card(
                "installer-game-settings",
                action_badge("menu-settings", rgb(0xa3abbd), rgb(0x555e73)),
                self.text("settings"),
                self.text("opens_the_game_in_peligames"),
                state,
            )
            .when(enabled, |card| {
                card.on_click(cx.listener(|assistant, _, window, cx| {
                    let id = assistant.target().map(|target| target.program.id.clone());
                    assistant.open_launcher(id, window, cx)
                }))
            }),
            look.card(
                "installer-uninstall",
                action_badge("library-trash", rgb(0xff7f8e), rgb(0xd1293f)),
                self.text("uninstall"),
                self.text("choose_what_to_delete_prefix_shortcuts_saves"),
                CardState {
                    danger: true,
                    ..state
                },
            )
            .when(enabled, |card| {
                card.on_click(cx.listener(|assistant, _, window, cx| {
                    assistant.ask_uninstall(window, cx)
                }))
            }),
        ]));
        content
    }

    fn begin(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = Some(mode);
        self.enter(Step::Name, window, cx);
    }

    /// Repairing keeps the prefix, so it starts by choosing the Proton.
    fn begin_repair(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(program) = self.target().map(|target| target.program.clone()) else {
            return;
        };
        self.release_location(cx);
        self.set_name(program.name, cx);
        self.proton.value = program.proton;
        self.file = program.executable;
        self.mode = Some(Mode::Repair);
        self.repairable = self
            .library
            .matches
            .iter()
            .map(|found| found.program.clone())
            .filter(|found| found.prefix == program.prefix)
            .collect();
        self.run(
            window,
            cx,
            |services, _| services.installed_programs(),
            move |assistant, found, _, _| match found {
                Ok(mut programs) => {
                    programs.retain(|found| found.prefix == program.prefix);
                    assistant.repairable = programs;
                }
                Err(error) => {
                    assistant.error = Some(format!(
                        "Não foi possível consultar os executáveis: {error}"
                    ));
                }
            },
        );
        self.enter(Step::Proton, window, cx);
    }

    /// Installs again from the same installer or, without one, adds the program again.
    fn begin_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.target().cloned() else {
            return;
        };
        self.release_location(cx);
        self.set_name(copy_name(&target.program.name), cx);
        self.proton.value = target.program.proton;
        self.mode = Some(if target.installer.is_some() {
            Mode::Install
        } else {
            Mode::Add
        });
        self.file = target
            .installer
            .or_else(|| self.opened.clone())
            .map(|file| file.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.enter(Step::Name, window, cx);
    }

    fn set_name(&self, name: String, cx: &mut Context<Self>) {
        self.name.update(cx, |input, cx| input.set_content(name, cx));
    }

    pub(super) fn back_to_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = None;
        self.set_name(String::new(), cx);
        self.proton.value.clear();
        self.release_location(cx);
        self.file = self
            .opened
            .as_ref()
            .map(|file| file.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.enter(Step::Start, window, cx);
    }
}
