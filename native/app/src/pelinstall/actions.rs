//! The buttons under each step and when they are available.
use super::{
    Assistant, Mode, Step,
    look::{Kind, Look},
};
use crate::widgets::icons;
use gpui::{prelude::*, *};

impl Assistant {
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
