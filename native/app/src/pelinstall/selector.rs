//! EntrySelector: one value of a short list, opened over the window.
use super::{Assistant, card::file_name, look::Look};
use crate::widgets::selection::{
    anchor_tracker, bounded_dropdown_layout, compact_option, compact_surface,
};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Selector {
    /// Library entry of the opened file.
    Entry,
    /// Executable of the entry being repaired.
    Repair,
    /// Program to play after installing.
    Program,
}

#[derive(Default)]
pub(super) struct Selectors {
    pub(super) open: Option<Selector>,
    highlighted: usize,
    anchor: Rc<Cell<Bounds<Pixels>>>,
}

struct Options {
    /// Value and label.
    items: Vec<(String, String)>,
    selected: Option<usize>,
}

impl Assistant {
    fn options(&self, selector: Selector) -> Options {
        let (items, value): (Vec<(String, String)>, Option<&str>) = match selector {
            Selector::Entry => (
                self.library
                    .matches
                    .iter()
                    .enumerate()
                    .map(|(index, found)| {
                        let program = &found.program;
                        (
                            program.id.clone(),
                            format!("{}. {}", index + 1, program.name),
                        )
                    })
                    .collect(),
                self.target().map(|target| target.program.id.as_str()),
            ),
            Selector::Repair => {
                let mut items: Vec<(String, String)> = Vec::new();
                for program in self
                    .target()
                    .map(|target| &target.program)
                    .into_iter()
                    .chain(&self.repairable)
                {
                    if items.iter().all(|(value, _)| *value != program.executable) {
                        items.push((
                            program.executable.clone(),
                            file_name(&program.executable).into(),
                        ));
                    }
                }
                (items, Some(&self.file))
            }
            Selector::Program => (
                self.programs
                    .iter()
                    .map(|program| {
                        let source = program
                            .source
                            .as_ref()
                            .map(|source| format!(" ({source})"))
                            .unwrap_or_default();
                        let file = file_name(&program.executable);
                        (
                            program.id.clone(),
                            format!("{} — {file}{source}", program.name),
                        )
                    })
                    .collect(),
                self.chosen.as_deref(),
            ),
        };
        let selected = value.and_then(|value| items.iter().position(|(item, _)| item == value));
        Options { items, selected }
    }

    fn select(&mut self, selector: Selector, index: usize, cx: &mut Context<Self>) {
        let value = self
            .options(selector)
            .items
            .into_iter()
            .nth(index)
            .map(|(value, _)| value);
        if let Some(value) = value {
            match selector {
                Selector::Entry => self.library.target = index,
                Selector::Repair => self.file = value,
                Selector::Program => self.chosen = Some(value),
            }
        }
        self.selector.open = None;
        self.load_icon(cx);
        cx.notify();
    }

    fn toggle_selector(&mut self, selector: Selector, cx: &mut Context<Self>) {
        self.selector.highlighted = self.options(selector).selected.unwrap_or(0);
        self.selector.open = (self.selector.open != Some(selector)).then_some(selector);
        cx.notify();
    }

    pub(super) fn selector(
        &self,
        selector: Selector,
        disabled: bool,
        look: Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let options = self.options(selector);
        let label = options
            .selected
            .and_then(|index| options.items.get(index))
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| self.i18n.section("gameModes", "selectExecutable"));
        let count = options.items.len();
        let open = self.selector.open == Some(selector);
        look.control(div().id("installer-selector"), disabled, 0.5)
            .debug_selector(|| "installer-selector".into())
            .relative()
            .flex_shrink_0()
            .min_h(px(44.))
            .px(px(14.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .rounded(px(13.))
            .border_1()
            .border_color(if open {
                look.accent(1.)
            } else {
                look.line.into()
            })
            .bg(look.card_strong)
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(
                div()
                    .text_size(look.rem(0.625))
                    .text_color(rgb(look.muted))
                    .child("▼"),
            )
            .when(open, |trigger| {
                trigger.child(anchor_tracker(self.selector.anchor.clone()))
            })
            .when(!disabled, |trigger| {
                trigger
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |assistant, event: &ClickEvent, _, cx| {
                        if !matches!(event, ClickEvent::Keyboard(_)) {
                            assistant.toggle_selector(selector, cx);
                        }
                    }))
                    .on_key_down(cx.listener(move |assistant, event: &KeyDownEvent, _, cx| {
                        let highlighted = assistant.selector.highlighted;
                        match (event.keystroke.key.as_str(), open) {
                            ("down" | "up" | "enter" | "space", false) => {
                                assistant.toggle_selector(selector, cx)
                            }
                            ("down", true) if count > 0 => {
                                assistant.selector.highlighted = (highlighted + 1) % count
                            }
                            ("up", true) if count > 0 => {
                                assistant.selector.highlighted = (highlighted + count - 1) % count
                            }
                            ("enter" | "space", true) => {
                                assistant.select(selector, highlighted, cx)
                            }
                            _ => return,
                        }
                        cx.notify();
                        cx.stop_propagation();
                    }))
            })
            .into_any_element()
    }

    pub(super) fn selector_layer(
        &self,
        look: Look,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let selector = self.selector.open?;
        let options = self.options(selector);
        let layout =
            bounded_dropdown_layout(self.selector.anchor.get(), window.viewport_size(), 260., 0.);
        let menu = compact_surface(cx, "installer-selector-menu".into(), layout.width)
            .debug_selector(|| "installer-selector-menu".into())
            .absolute()
            .left(px(layout.left))
            .max_h(px(layout.max_height))
            .map(|menu| {
                if layout.opens_below {
                    menu.top(px(layout.top))
                } else {
                    menu.bottom(px(layout.bottom))
                }
            })
            .overflow_y_scroll()
            .on_mouse_down_out(cx.listener(|assistant, _, _, cx| {
                assistant.selector.open = None;
                cx.notify();
            }))
            .children(
                options
                    .items
                    .into_iter()
                    .enumerate()
                    .map(|(index, (_, label))| {
                        compact_option(
                            div()
                                .id(("installer-selector-option", index))
                                .debug_selector(move || {
                                    format!("installer-selector-option-{index}")
                                })
                                .flex()
                                .flex_shrink_0()
                                .cursor_pointer(),
                            label,
                            options.selected == Some(index),
                            look.scale,
                            cx,
                        )
                        .when(index == self.selector.highlighted, |option| {
                            option.bg(look.accent(0.22))
                        })
                        .on_click(cx.listener(
                            move |assistant, _, _, cx| assistant.select(selector, index, cx),
                        ))
                    }),
            );
        Some(menu.into_any_element())
    }

    /// Closes the innermost open menu, if any.
    pub(super) fn close_menus(&mut self, cx: &mut Context<Self>) -> bool {
        let closed = self.selector.open.take().is_some() || self.settings.close();
        if closed {
            cx.notify();
        }
        closed
    }
}
