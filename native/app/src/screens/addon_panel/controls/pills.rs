//! Pills that switch a metric or choose a palette, and the marks they share.
use super::*;
use crate::widgets::theme::Palette;

const MARK: f32 = 14.;

/// Filled with a check when on. It keeps its size, so that a pill does not change width.
fn state_mark(on: bool, p: Palette) -> Div {
    let accent = Hsla::from(rgb(p.accent));
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(MARK))
        .rounded_full()
        .border_1()
        .border_color(if on {
            accent
        } else {
            Hsla::from(rgb(p.muted)).opacity(0.55)
        })
        .when(on, |d| {
            let check = crate::widgets::icons::icon_colored("connection-check", white());
            d.bg(accent).child(check.size(px(9.)))
        })
}

/// The dots that say an element can be dragged.
pub(super) fn grip(p: Palette) -> Div {
    let dot = move || div().size(px(2.)).rounded_full().bg(rgb(p.muted));
    let column = move || {
        div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children([dot(), dot(), dot()])
    };
    div()
        .flex()
        .flex_none()
        .gap(px(2.))
        .children([column(), column()])
}

/// The dots of a palette, apart and outlined against the pill and each other.
fn swatches(colors: Vec<u32>, p: Palette) -> Div {
    let outline = Hsla::from(rgb(p.text)).opacity(0.55);
    div()
        .flex()
        .flex_none()
        .gap(px(4.))
        .children(colors.into_iter().map(move |color| {
            div()
                .size(px(MARK))
                .rounded_full()
                .border_1()
                .border_color(outline)
                .bg(rgb(color))
        }))
}

impl Panel {
    fn pill(&self, id: String, on: bool, enabled: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let selector = id.clone();
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .h(px(30.))
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .border_1()
            .border_color(if on {
                accent.opacity(0.6)
            } else {
                p.line.into()
            })
            .bg(if on {
                accent.opacity(0.16)
            } else {
                p.card.into()
            })
            .text_size(px(12.))
            .whitespace_nowrap()
            .text_color(rgb(if on { p.text } else { p.muted }))
            .when(on, |d| d.font_weight(FontWeight::MEDIUM))
            .when(enabled, |d| {
                d.cursor_pointer().hover(move |d| {
                    if on {
                        d.border_color(accent).bg(accent.opacity(0.24))
                    } else {
                        d.border_color(accent.opacity(0.55)).bg(p.card2)
                    }
                })
            })
            .child(state_mark(on, p))
    }

    pub(super) fn color_palettes(
        &self,
        id: String,
        choices: Vec<ui::PaletteChoice>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let enabled = self.action_enabled(&id);
        div()
            .max_w(px(380.))
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .children(choices.into_iter().map(|choice| {
                let id = id.clone();
                let value = choice.name.clone();
                self.pill(
                    format!("native-palette-{id}-{value}"),
                    choice.selected,
                    enabled,
                    cx,
                )
                .child(choice.name)
                .child(swatches(choice.colors, p))
                .on_click(cx.listener(move |panel, _, _, cx| {
                    if enabled {
                        panel.load(
                            Some(Action {
                                id: id.clone(),
                                value: Some(value.clone()),
                            }),
                            cx,
                        );
                    }
                }))
            }))
            .into_any_element()
    }

    pub(super) fn toggle_pill(
        &self,
        id: String,
        label: String,
        selected: bool,
        reorder: Option<ui::ReorderItem>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let drag_label = label.clone();
        let pill = self.metric_pill(id, label, selected, reorder.is_some(), cx);
        self.sortable(pill, reorder, drag_label, cx)
            .into_any_element()
    }

    /// Ends in the dots when it can be dragged, or in a link when it follows another one.
    pub(super) fn metric_pill(
        &self,
        id: String,
        label: String,
        selected: bool,
        has_handle: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let enabled = self.action_enabled(&id);
        let end = if has_handle {
            grip(p)
        } else {
            let link = crate::widgets::icons::icon_colored("mango-linked", rgb(p.muted));
            div().flex_none().child(link.size(px(12.)))
        };
        self.pill(format!("native-metric-{id}"), selected, enabled, cx)
            .child(label)
            .child(end)
            .on_click(cx.listener(move |s, _, _, cx| {
                if enabled && !cx.has_active_drag() {
                    s.load(
                        Some(Action {
                            id: id.clone(),
                            value: Some((!selected).to_string()),
                        }),
                        cx,
                    );
                }
            }))
    }
}
