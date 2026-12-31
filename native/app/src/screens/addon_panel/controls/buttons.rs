//! Compact button, icon-button, checkbox, and radio-group controls.
use super::*;

#[derive(Default)]
pub(super) struct ButtonStyle {
    pub(super) icon: String,
    pub(super) quiet: bool,
    pub(super) stretch: bool,
}

/// The action that the page is for.
pub(super) fn is_primary(id: &str) -> bool {
    id.contains(".primary") || id == "download"
}

impl Panel {
    pub(super) fn render_button(
        &mut self,
        id: String,
        label: String,
        enabled: bool,
        danger: bool,
        confirmation: Option<String>,
        style: ButtonStyle,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(working) = self.working_button(&id) {
            return self.render_working_button(id, label, style, working, cx);
        }
        let p = palette(cx);
        let enabled = enabled && self.action_enabled(&id);
        let confirming = self.confirmation.as_ref() == Some(&id);
        let primary_style = is_primary(&id);
        let accent = Hsla::from(rgb(p.accent));
        let setup_continue = self.id == "dlssnr-mochizuki" && id == "model.setup.continue.primary";
        let setup_started = setup_continue.then(|| self.mochi_setup_working()).flatten();
        let steady = self.reduce_motion;
        let label = if setup_started.is_some() {
            match self.progress.as_ref().map(|progress| progress.report().phase.as_str()) {
                Some("extracting-model") => self.label("Extraindo modelos…", "Extracting models…"),
                Some("importing-model") => self.label("Validando modelos…", "Validating models…"),
                _ => self.label("Preparando…", "Preparing…"),
            }
        } else { label };
        let question = confirming.then(|| {
            div()
                .w_full()
                .text_size(px(12.))
                .text_color(rgb(p.muted))
                .child(confirmation.clone().unwrap_or_default())
        });
        let mut row = div().min_w_0().max_w_full().flex().items_center().gap(px(8.))
            .when(setup_continue || style.stretch, |d| d.w_full());
        if confirming {
            row = row.child(
                button_frame(cx, SharedString::from(format!("native-cancel-{id}")))
                    .child(self.label("Cancelar", "Cancel"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.confirmation = None;
                        cx.notify();
                    })),
            );
        }
        let row = row.child(
            button_frame(cx, SharedString::from(format!("native-action-{id}")))
            .when(self.in_expandable_item, |d| d.bg(self.expandable_button_fill(cx)))
                .debug_selector({
                    let id = id.clone();
                    move || format!("native-action-{id}")
                })
                .when(enabled, |d| {
                    d.when(primary_style, |d| d.hover(|h| h.opacity(0.9)))
                        .when(!primary_style, |d| d.hover(move |h| h.bg(p.card)))
                })
                .when(style.quiet, |d| d.bg(transparent_black()).border_color(transparent_black()))
                .when(style.stretch, |d| d.w_full().h(px(36.)).justify_center())
                .when(!enabled && setup_started.is_none(), |d| d.opacity(0.4))
                .when(setup_continue, |d| d.relative().overflow_hidden().w_full().h(px(38.)).justify_center())
                .when_some(setup_started, |d, started| {
                    d.child(
                        canvas(|_, _, _| (), move |bounds, (), window, cx| {
                            if !window.content_mask().bounds.intersects(&bounds) { return; }
                            let elapsed = started.elapsed().as_secs_f32().min(60.);
                            let width = if steady { 0.3 } else if elapsed < 15. {
                                elapsed / 15. * 0.30
                            } else if elapsed < 39. {
                                0.30 + (elapsed - 15.) / 24. * 0.35
                            } else {
                                0.65 + (elapsed - 39.) / 21. * 0.29
                            };
                            window.paint_quad(quad(
                                Bounds::new(bounds.origin, size(bounds.size.width * width, bounds.size.height)),
                                px(0.), white().opacity(0.20), px(0.), transparent_black(), BorderStyle::Solid,
                            ));
                            if elapsed < 60. && !steady { window.request_slow_frame(bounds, cx); }
                        }).absolute().inset_0().size_full(),
                    )
                })
                .when(danger, |d| d.text_color(rgb(0xf19d9d)))
                .when(primary_style && (!style.stretch || enabled || setup_started.is_some()), |d| {
                    d.bg(accent)
                        .border_color(accent)
                        .text_color(rgb(0x101218))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .child(div().relative().flex().items_center().justify_center().gap(px(7.))
                    .when(!style.icon.is_empty(), |d| d.child(
                        crate::widgets::icons::icon_colored(&style.icon, rgb(if primary_style && (!style.stretch || enabled) { 0x101218 } else if danger { 0xf19d9d } else { p.muted })).size(px(15.))
                    ))
                    .child(if confirming {
                    self.label("Confirmar", "Confirm")
                } else {
                    label
                }))
                .on_hover(self.pointer_listener(&id, cx))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled {
                        if confirmation.is_some() && !confirming {
                            s.confirmation = Some(id.clone());
                            cx.notify();
                        } else {
                            if confirming {
                                // This button goes away, and the one with its place comes back.
                                s.pointer = Default::default();
                            }
                            s.load(
                                Some(Action {
                                    id: id.clone(),
                                    value: None,
                                }),
                                cx,
                            );
                        }
                    }
                })),
        );
        div()
            .py(px(4.))
            .min_w_0()
            .max_w_full()
            .when(setup_continue || style.stretch || confirming, |d| d.w_full())
            .flex()
            .flex_col()
            .gap(px(8.))
            .children(question)
            .child(row)
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_icon_button(
        &mut self,
        id: String,
        icon_name: String,
        label: String,
        enabled: bool,
        danger: bool,
        confirmation: Option<String>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let active = enabled && self.action_enabled(&id);
        let confirming = self.confirmation.as_ref() == Some(&id);
        let accent = Hsla::from(rgb(p.accent));
        let ghost = icon_name == "library-info" && !danger;
        let _ = label;
        let mut row = div().flex().items_center().gap(px(6.));
        if confirming {
            row = row
                .child(
                    button_frame(cx, SharedString::from(format!("native-cancel-{id}")))
                        .h(px(28.))
                        .px(px(8.))
                        .child(self.label("Cancelar", "Cancel"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.confirmation = None;
                            cx.notify();
                        })),
                )
                .child(
                    button_frame(cx, SharedString::from(format!("native-action-{id}")))
                        .h(px(28.))
                        .px(px(8.))
                        .text_color(rgb(0xf19d9d))
                        .child(self.label("Confirmar", "Confirm"))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if active {
                                s.load(
                                    Some(Action {
                                        id: id.clone(),
                                        value: None,
                                    }),
                                    cx,
                                );
                            }
                        })),
                );
        } else if ghost {
            row = row.child(
                div()
                    .id(SharedString::from(format!("native-icon-{id}")))
                    .debug_selector({
                        let id = id.clone();
                        move || format!("native-icon-{id}")
                    })
                    .size(px(26.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!active, |d| d.opacity(0.4))
                    .when(active, |d| {
                        d.cursor_pointer()
                            .hover(move |h| h.bg(accent.opacity(0.14)))
                    })
                    .child(icon(cx, &icon_name).size(px(16.)).text_color(rgb(p.muted)))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active {
                            if confirmation.is_some() {
                                s.confirmation = Some(id.clone());
                                cx.notify();
                            } else {
                                s.load(
                                    Some(Action {
                                        id: id.clone(),
                                        value: None,
                                    }),
                                    cx,
                                );
                            }
                        }
                    })),
            );
        } else {
            row = row.child(
                div()
                    .id(SharedString::from(format!("native-icon-{id}")))
                    .debug_selector({
                        let id = id.clone();
                        move || format!("native-icon-{id}")
                    })
                    .size(px(28.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.card2)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!active, |d| d.opacity(0.4))
                    .when(active, |d| {
                        d.cursor_pointer().hover(move |h| {
                            h.border_color(accent.opacity(0.5)).bg(accent.opacity(0.12))
                        })
                    })
                    .child(
                        icon(cx, &icon_name)
                            .size(px(15.))
                            .text_color(rgb(if danger { 0xf19d9d } else { p.text })),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active {
                            if confirmation.is_some() {
                                s.confirmation = Some(id.clone());
                                cx.notify();
                            } else {
                                s.load(
                                    Some(Action {
                                        id: id.clone(),
                                        value: None,
                                    }),
                                    cx,
                                );
                            }
                        }
                    })),
            );
        }
        row.into_any_element()
    }

    pub(super) fn render_check(
        &mut self,
        id: String,
        label: String,
        hint: String,
        checked: bool,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let active = enabled && self.action_enabled(&id);
        let accent = Hsla::from(rgb(p.accent));
        let compact = label.is_empty() && hint.is_empty();
        div()
            .id(SharedString::from(format!("native-check-{id}")))
            .when(!compact, |d| d.py(px(7.)).gap(px(9.)))
            .flex()
            .items_start()
            .when(!active, |d| d.opacity(0.45))
            .when(active, |d| d.cursor_pointer())
            .child(
                div()
                    .when(!compact, |d| d.mt(px(1.)))
                    .w(px(16.))
                    .h(px(16.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if checked {
                        Hsla::from(rgb(p.accent))
                    } else {
                        Hsla::from(p.line)
                    })
                    .bg(if checked {
                        accent.opacity(0.22)
                    } else {
                        Hsla::from(p.card)
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .when(checked, |d| {
                        d.child(
                            icon(cx, "connection-check")
                                .size(px(11.))
                                .text_color(rgb(p.accent)),
                        )
                    }),
            )
            .when(!compact, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .when(!label.is_empty(), |col| {
                            col.child(div().text_size(px(12.5)).child(label))
                        })
                        .when(!hint.is_empty(), |col| {
                            col.child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(rgb(p.muted))
                                    .line_height(relative(1.4))
                                    .child(hint),
                            )
                        }),
                )
            })
            .on_click(cx.listener(move |s, _, _, cx| {
                if active {
                    s.load(
                        Some(Action {
                            id: id.clone(),
                            value: Some(if checked { "false" } else { "true" }.into()),
                        }),
                        cx,
                    );
                }
            }))
            .into_any_element()
    }

    pub(super) fn render_tool_button(
        &mut self,
        id: String,
        icon_name: String,
        label: String,
        active_btn: bool,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let usable = enabled && self.action_enabled(&id);
        let primary = active_btn && id.ends_with(".primary");
        button_frame(cx, SharedString::from(format!("native-tool-{id}")))
            .when(self.in_expandable_item, |d| d.bg(self.expandable_button_fill(cx)))
            .debug_selector({
                let id = id.clone();
                move || format!("native-tool-{id}")
            })
            .px(px(10.))
            .gap(px(6.))
            .when(primary, |d| {
                d.bg(accent).border_color(accent).text_color(rgb(0x101218)).font_weight(FontWeight::SEMIBOLD)
            })
            .when(active_btn && !primary, |d| {
                d.border_color(accent.opacity(0.65))
                    .bg(accent.opacity(0.14))
                    .text_color(rgb(p.accent))
            })
            .when(!usable, |d| d.opacity(0.45))
            .when(usable, |d| {
                d.tab_index(0).hover(move |h| {
                    if primary { h.opacity(0.9) } else { h.border_color(accent.opacity(0.55)).bg(accent.opacity(0.12)) }
                })
            })
            .child(
                icon(cx, &icon_name)
                    .size(px(14.))
                    .text_color(rgb(if primary { 0x101218 } else if active_btn { p.accent } else { p.muted })),
            )
            .child(label)
            .on_click(cx.listener(move |s, _, _, cx| {
                if usable {
                    s.load(
                        Some(Action {
                            id: id.clone(),
                            value: None,
                        }),
                        cx,
                    );
                }
            }))
            .into_any_element()
    }
}
