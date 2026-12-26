use super::*;
impl Shell {
    pub(super) fn chrome_settings(&self, w: &Window, cx: &mut Context<Self>) -> AnyElement {
        let colors = palette(cx);
        let anchor = self
            .hints
            .anchors
            .borrow()
            .get("quick-settings")
            .map(|a| a.bounds.get())
            .unwrap_or_default();
        let width = 280_f32.min(f32::from(w.viewport_size().width) - 24.);
        let left = (f32::from(anchor.right()) - width).clamp(
            12.,
            (f32::from(w.viewport_size().width) - width - 12.).max(12.),
        );
        let settings = |key| self.i18n.section("settings", key);
        let language = self
            .preferences
            .language_selection
            .as_deref()
            .unwrap_or(&self.preferences.language);
        let label = match language {
            "auto" => self.i18n.section("localization", "automatic"),
            "pt-BR" => "Português (Brasil)".into(),
            _ => "English".into(),
        };
        let preference = self
            .chrome_control("quick-preferences", String::new(), cx)
            .w_full()
            .min_h(px(42.))
            .h_auto()
            .py(px(10.))
            .px(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .justify_start()
            .border_0()
            .bg(transparent_black())
            .rounded(px(11.))
            .text_size(px(13. * self.preferences.scale))
            .child(
                icon(cx, "settings-title")
                    .size(px(18.))
                    .text_color(rgb(colors.accent)),
            )
            .child(settings("preferences"))
            .hover(|d| d.bg(Hsla::from(rgb(colors.accent)).opacity(0.13)));
        let mut panel = div()
            .id("launcher-settings-menu")
            .debug_selector(|| "launcher-settings-menu".into())
            .absolute()
            .left(px(left))
            .top(anchor.bottom() + px(10.))
            .w(px(width))
            .p(px(8.))
            .occlude()
            .rounded(px(18.))
            .border_1()
            .border_color(transparent_black())
            .child(
                self.chrome_ui
                    .settings_material
                    .settings_layer(colors, self.preferences.reduce_motion),
            )
            .when(!self.preferences.reduce_motion, |d| {
                d.shadow(vec![BoxShadow {
                    color: if colors.light {
                        rgba(0x23324b2e).into()
                    } else {
                        rgba(0x00000040).into()
                    },
                    offset: point(px(0.), px(10.)),
                    blur_radius: px(28.),
                    spread_radius: px(0.),
                }])
            })
            .font_family(crate::widgets::typography::BODY)
            .text_color(rgb(colors.text))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(preference);
        for (choice, id, label, value, drawing) in [
            (
                Choice::Language,
                "quick-language",
                settings("language"),
                label,
                "interface-language",
            ),
            (
                Choice::Effects,
                "quick-effects",
                settings("effects"),
                settings(if self.preferences.reduce_motion {
                    "performance"
                } else {
                    "elegant"
                }),
                "bolt",
            ),
        ] {
            // Keep the original intrinsic trigger; only the opened list uses compact SelectionMenu.
            let trigger_width = (quick_text_width(
                w,
                &value,
                12. * self.preferences.scale,
                FontWeight::SEMIBOLD,
            ) + 38.)
                .max(96.);
            let trigger = self
                .chrome_control(id, value, cx)
                .w(px(trigger_width))
                .flex_shrink_0()
                .min_w(px(96.))
                .h(px(32.))
                .font_weight(FontWeight::SEMIBOLD)
                .border_color(rgba(0xa0b1cc2e))
                .bg(rgba(0xa0b1cc14))
                .px(px(9.))
                .text_size(px(12. * self.preferences.scale))
                .rounded(px(9.))
                .hover(|d| d.bg(Hsla::from(rgb(colors.accent)).opacity(0.13)))
                .child(icon(cx, "chevronDown").size(px(10.)).flex_shrink_0());
            let mut anchor = div().relative().flex_shrink_0().child(trigger);
            if self.chrome_ui.choice == Some(choice) {
                let options = if choice == Choice::Language {
                    vec![
                        (
                            "language-auto",
                            self.i18n.section("localization", "automatic"),
                        ),
                        ("language-pt-BR", "Português (Brasil)".into()),
                        ("language-en", "English".into()),
                    ]
                } else {
                    vec![
                        ("effects-elegant", settings("elegant")),
                        ("effects-performance", settings("performance")),
                    ]
                };
                let bounds = self.chrome_ui.submenu_bounds.clone();
                let keys = options
                    .iter()
                    .map(|(key, _)| key.to_string())
                    .collect::<Vec<_>>();
                let menu_width = options
                    .iter()
                    .map(|(_, label)| {
                        quick_text_width(w, label, 12. * self.preferences.scale, FontWeight::NORMAL)
                            + 28.
                    })
                    .fold(trigger_width, f32::max)
                    .min(f32::from(w.viewport_size().width) - 16.);
                let menu = crate::widgets::selection::compact_surface(
                    cx,
                    format!("submenu-{id}").into(),
                    menu_width,
                )
                .debug_selector(move || format!("submenu-{id}"))
                .absolute()
                .top(px(40.))
                .right_0()
                .child(
                    canvas(|_, _, _| (), move |rect, _, _, _| bounds.set(rect))
                        .absolute()
                        .inset_0(),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("submenu-scroll-{id}")))
                        .min_h_0()
                        .max_h(px(250.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .children(options.into_iter().map(|(key, label)| {
                            let selected = match key {
                                "language-auto" => language == "auto",
                                "language-pt-BR" => language == "pt-BR",
                                "language-en" => language == "en",
                                "effects-elegant" => !self.preferences.reduce_motion,
                                _ => self.preferences.reduce_motion,
                            };
                            crate::widgets::selection::compact_option(
                                self.chrome_control(key, String::new(), cx),
                                label,
                                selected,
                                self.preferences.scale,
                                cx,
                            )
                        })),
                )
                .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                    let key = e.keystroke.key.as_str();
                    if ["escape", "tab"].contains(&key) {
                        s.chrome_ui.choice = None;
                        w.focus(&s.chrome_focus(id, cx));
                        cx.notify();
                        cx.stop_propagation();
                    } else if ["up", "down", "home", "end"].contains(&key) {
                        let current = keys
                            .iter()
                            .position(|key| s.chrome_focus(key, cx).is_focused(w))
                            .unwrap_or(0);
                        let next = match key {
                            "home" => 0,
                            "end" => keys.len() - 1,
                            "up" => (current + keys.len() - 1) % keys.len(),
                            _ => (current + 1) % keys.len(),
                        };
                        w.focus(&s.chrome_focus(&keys[next], cx));
                        cx.stop_propagation();
                    }
                }));
                // SelectionMenu portals its list above its parent dialog.
                anchor = anchor.child(deferred(menu).with_priority(1201));
            }
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .min_h(px(42.))
                    .px(px(12.))
                    .py(px(8.))
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(13. * self.preferences.scale))
                            .font_weight(FontWeight::MEDIUM)
                            .debug_selector(move || format!("{id}-label"))
                            .child(
                                icon(cx, drawing)
                                    .size(px(18.))
                                    .flex_shrink_0()
                                    .text_color(rgb(colors.accent)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .line_height(relative(1.4))
                                    .child(label),
                            ),
                    )
                    .child(anchor),
            );
        }
        panel = panel.child(
            div()
                .mt(px(4.))
                .pt(px(10.))
                .px(px(12.))
                .pb(px(6.))
                .border_t_1()
                .border_color(rgba(0xa0b1cc21))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .text_size(px(13. * self.preferences.scale))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            icon(cx, "interface-scale")
                                .size(px(18.))
                                .flex_shrink_0()
                                .text_color(rgb(colors.accent)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .line_height(relative(1.4))
                                .child(settings("scale")),
                        ),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            self.chrome_control("quick-scale-minus", "−".into(), cx)
                                .size(px(28.))
                                .rounded(px(9.))
                                .text_size(px(18. * self.preferences.scale))
                                .border_color(rgba(0xa0b1cc2e))
                                .bg(rgba(0xa0b1cc14))
                                .px_0()
                                .hover(|d| d.bg(Hsla::from(rgb(colors.accent)).opacity(0.13))),
                        )
                        .child(
                            div()
                                .min_w(px(36.))
                                .text_center()
                                .text_size(px(12. * self.preferences.scale))
                                .child(format!("{:.0}%", self.preferences.scale * 100.)),
                        )
                        .child(
                            self.chrome_control("quick-scale-plus", "+".into(), cx)
                                .size(px(28.))
                                .rounded(px(9.))
                                .text_size(px(18. * self.preferences.scale))
                                .border_color(rgba(0xa0b1cc2e))
                                .bg(rgba(0xa0b1cc14))
                                .px_0()
                                .when(self.preferences.scale >= 1.5, |d| d.opacity(0.4))
                                .hover(|d| d.bg(Hsla::from(rgb(colors.accent)).opacity(0.13))),
                        ),
                ),
        );
        panel
            .on_mouse_down_out(cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                if !anchor_contains(s, "quick-settings", e.position)
                    && !(s.chrome_ui.choice.is_some()
                        && s.chrome_ui.submenu_bounds.get().contains(&e.position))
                {
                    s.close_chrome_popup(w, cx);
                }
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    if s.chrome_ui.choice.take().is_none() {
                        s.close_chrome_popup(w, cx);
                    }
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }
}
pub(super) fn anchor_contains(s: &Shell, key: &str, p: Point<Pixels>) -> bool {
    s.hints
        .anchors
        .borrow()
        .get(key)
        .is_some_and(|a| a.bounds.get().contains(&p))
}

fn quick_text_width(w: &Window, text: &str, size: f32, weight: FontWeight) -> f32 {
    let mut font = w.text_style().font();
    font.family = crate::widgets::typography::BODY.into();
    font.weight = weight;
    let run = TextRun {
        len: text.len(),
        font,
        color: gpui::white(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        w.text_system()
            .shape_line(text.to_owned().into(), px(size), &[run], None)
            .width,
    )
    .ceil()
}
