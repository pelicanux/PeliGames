//! While the installer runs, the choice of executable and the result.
use super::{
    Assistant, List, Mode,
    card::file_name,
    look::{Choice, Kind, Look, PLAY, WARNING},
    selector::Selector,
};
use crate::widgets::{hint, icons};
use gpui::{prelude::*, *};
use std::time::Duration;

/// Path of a program as Windows shows it inside the prefix.
fn shown_in_prefix(executable: &str, prefix: &str) -> String {
    match executable
        .strip_prefix(prefix)
        .filter(|_| !prefix.is_empty())
    {
        Some(inside) => match inside.strip_prefix("/drive_c/") {
            Some(file) => format!("C:/{file}"),
            None => inside.into(),
        },
        None => executable.into(),
    }
}

impl Assistant {
    pub(super) fn running_step(&self, look: Look) -> Vec<AnyElement> {
        let repairing = self.mode == Some(Mode::Repair);
        let gradient = linear_gradient(
            90.,
            linear_color_stop(rgb(look.accent_low), 0.),
            linear_color_stop(rgb(look.accent_high), 1.),
        );
        let bar = if look.reduce_motion {
            div().size_full().rounded_full().bg(gradient).opacity(0.5).into_any_element()
        } else {
            let going = Animation::new(Duration::from_millis(1400)).repeat().with_easing(ease_in_out);
            // The track is what moves for GPUI, as the bar leaves it at both ends.
            div()
                .absolute()
                .inset_0()
                .with_animation("installer-working", going, move |track, progress| {
                    let bar = div().h_full().rounded_full().bg(gradient);
                    let left = relative(progress * 1.4 - 0.4);
                    track.child(bar.absolute().top_0().w(relative(0.4)).left(left))
                })
                .into_any_element()
        };
        let title = if self.cancelling {
            "stopping_processes"
        } else if repairing {
            "updating_the_prefix"
        } else {
            "waiting_for_the_windows_installer"
        };
        let detail = if repairing {
            "you_can_finish_when_proton_has_prepared_the_prefix"
        } else {
            "finish_the_installation_in_the_installer_s_own_windows"
        };
        vec![
            div()
                .debug_selector(|| "installer-running".into())
                .flex()
                .flex_col()
                .flex_shrink_0()
                .items_center()
                .gap(px(12.))
                .pt(px(8.))
                .pb(px(2.))
                .text_center()
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(6.))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(look.track)
                        .child(bar),
                )
                .child(look.heading(self.text(title)))
                .child(look.hint(self.text(detail)).mt_0())
                .into_any_element(),
        ]
    }

    pub(super) fn cancel_button(&self, look: Look, cx: &mut Context<Self>) -> Stateful<Div> {
        let label = if self.cancelling {
            "cancelling"
        } else if self.mode == Some(Mode::Repair) {
            "cancel_repair"
        } else {
            "cancel_installation"
        };
        look.button(
            "installer-cancel",
            None,
            self.text(label),
            Kind::Danger,
            self.cancelling,
        )
        .flex_1()
        .when(!self.cancelling, |button| {
            button.on_click(
                cx.listener(|assistant, _, window, cx| assistant.ask_cancel(false, window, cx)),
            )
        })
    }

    pub(super) fn choice_step(&self, look: Look, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let text = |key| self.i18n.section("gameModes", key);
        let prefix = self
            .outcome
            .as_ref()
            .map(|outcome| outcome.prefix.as_str())
            .unwrap_or_default();
        let rows = self
            .programs
            .iter()
            .enumerate()
            .map(|(index, program)| {
                let id = program.id.clone();
                let tag = if program.recommended {
                    Some(text("chooseExecutableRecommended"))
                } else {
                    program.source.clone()
                };
                let choice = Choice {
                    name: file_name(&program.executable).into(),
                    detail: shown_in_prefix(&program.executable, prefix),
                    tag,
                    selected: self.chosen.as_ref() == Some(&program.id),
                    compact: false,
                };
                look.option(("installer-program", index).into(), choice, self.busy)
                    .debug_selector(move || format!("installer-program-{index}"))
                    .when(!self.busy, |option| {
                        option.on_click(cx.listener(move |assistant, _, _, cx| {
                            assistant.chosen = Some(id.clone());
                            cx.notify();
                        }))
                    })
                    .into_any_element()
            })
            .collect();
        let unconfirmed = self.busy || self.chosen.is_none();
        vec![
            look.heading(text("chooseExecutableTitle"))
                .into_any_element(),
            look.hint(text("chooseExecutableHint")).into_any_element(),
            self.scrolling("installer-programs", List::Executables, 260., rows, cx)
                .into_any_element(),
            div()
                .flex()
                .flex_shrink_0()
                .gap(px(10.))
                .mt(px(2.))
                .child(
                    look.button(
                        "installer-keep-all",
                        None,
                        text("chooseExecutableKeepAll"),
                        Kind::Plain,
                        self.busy,
                    )
                    .when(!self.busy, |button| {
                        button.on_click(cx.listener(|assistant, _, _, cx| {
                            assistant.choosing = false;
                            cx.notify();
                        }))
                    }),
                )
                .child(
                    look.button(
                        "installer-confirm-program",
                        None,
                        text("chooseExecutableConfirm"),
                        Kind::Primary,
                        unconfirmed,
                    )
                    .flex_1()
                    .when(!unconfirmed, |button| {
                        button.on_click(cx.listener(|assistant, _, window, cx| {
                            assistant.confirm_program(window, cx)
                        }))
                    }),
                )
                .into_any_element(),
        ]
    }

    pub(super) fn done_step(&self, look: Look, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let (glyph, tone) = if self.error.is_some() {
            ("library-info", WARNING)
        } else {
            ("check", PLAY)
        };
        let title = match self.mode {
            Some(Mode::Add) => "added_to_the_library",
            Some(Mode::Repair) => "repair_complete",
            _ => "installation_complete",
        };
        let detail = match self.programs.len() {
            1 => self.text("ready_to_play_from_peligames_or_the_shortcut"),
            count => format!(
                "{count} {}",
                self.text("executable_s_registered_in_peligames")
            ),
        };
        let mut content = vec![
            div()
                .debug_selector(|| "installer-done".into())
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .size(px(46.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .bg(Hsla::from(rgb(tone)).opacity(0.16))
                        .child(icons::icon_colored(glyph, rgb(tone)).size(px(24.))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(look.heading(self.text(title)))
                        .child(look.hint(detail).mt(px(4.))),
                )
                .into_any_element(),
        ];
        let several = self.programs.len() > 1;
        let unavailable = self.busy || self.chosen.is_none();
        if several {
            content.push(
                look.label(self.text("which_executable_should_be_used"))
                    .into_any_element(),
            );
            content.push(self.selector(Selector::Program, self.busy, look, cx));
        }
        if !self.programs.is_empty() {
            content.push(
                look.button(
                    "installer-play",
                    Some("installer-play"),
                    self.text("play_now"),
                    Kind::Play,
                    unavailable,
                )
                .w_full()
                .when(!unavailable, |button| {
                    button.on_click(
                        cx.listener(|assistant, _, window, cx| assistant.play(window, cx)),
                    )
                })
                .into_any_element(),
            );
        }
        if self.shortcuts.create && self.shortcuts.created.is_none() && several {
            content.push(
                look.button(
                    "installer-create-shortcut",
                    None,
                    self.text("create_shortcut"),
                    Kind::Plain,
                    unavailable,
                )
                .when(!unavailable, |button| {
                    button.on_click(
                        cx.listener(|assistant, _, window, cx| {
                            assistant.create_shortcut(window, cx)
                        }),
                    )
                })
                .into_any_element(),
            );
        }
        content.extend(self.notes(look));
        content
    }

    fn notes(&self, look: Look) -> Option<AnyElement> {
        let done = |id: &'static str, text: String, detail: String| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    icons::icon_colored("check", rgb(PLAY))
                        .size(px(15.))
                        .flex_shrink_0(),
                )
                .child(div().flex_1().min_w_0().truncate().child(text))
                .when(!detail.is_empty(), |note| note.tooltip(hint::label(detail)))
        };
        let shortcuts = &self.shortcuts;
        let mut notes = Vec::new();
        if let Some(created) = &shortcuts.created {
            notes.push(done(
                "installer-shortcut-created",
                self.text("desktop_shortcut_created"),
                created.to_string_lossy().into_owned(),
            ));
        }
        if shortcuts.updated > 0 {
            notes.push(done(
                "installer-shortcut-updated",
                self.text("shortcut_updated"),
                String::new(),
            ));
        }
        if shortcuts.removed > 0 {
            let key = if shortcuts.removed == 1 {
                "shortcut_removed"
            } else {
                "shortcuts_removed"
            };
            notes.push(done(
                "installer-shortcut-removed",
                self.text(key),
                String::new(),
            ));
        }
        if let Some(log) = self
            .outcome
            .as_ref()
            .and_then(|outcome| outcome.log.as_ref())
        {
            let log = log.to_string_lossy().into_owned();
            notes.push(
                div()
                    .id("installer-log")
                    .truncate()
                    .child(format!("Log: {log}"))
                    .tooltip(hint::label(log)),
            );
        }
        (!notes.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .flex_shrink_0()
                .gap(px(6.))
                .text_size(look.rem(0.78125))
                .text_color(rgb(look.muted))
                .children(notes)
                .into_any_element()
        })
    }

    pub(super) fn removed_step(&self, look: Look) -> Vec<AnyElement> {
        vec![
            look.heading(self.text("prefix_uninstalled"))
                .debug_selector(|| "installer-removed".into())
                .into_any_element(),
            look.hint(self.text("entries_using_this_prefix_were_removed_from_the_library"))
                .into_any_element(),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::shown_in_prefix;

    #[core::prelude::v1::test]
    fn programs_are_shown_as_windows_paths_only_inside_the_prefix() {
        let shown = shown_in_prefix("/g/7z/drive_c/Program Files/7zFM.exe", "/g/7z");
        assert_eq!(shown, "C:/Program Files/7zFM.exe");
        assert_eq!(shown_in_prefix("/other/a.exe", "/g/7z"), "/other/a.exe");
    }
}
