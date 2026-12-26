use super::*;
use peligames_desktop::interface::{Accent, Appearance};
impl Shell {
    pub(super) fn interface_appearance(
        &self,
        width: f32,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let single = width <= 560.;
        let available = width - 16.;
        let left = if single { width } else { available * 0.45 };
        let right = if single { width } else { available * 0.55 };
        let mode = card(cx)
            .w(px(left))
            .child(self.section_heading(
                cx,
                "interface-eye",
                self.interface_text("color_mode"),
                self.interface_text("a_comfortable_appearance_for_your_surroundings"),
                scale,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(["dark", "light"].map(|id| {
                        div()
                            .id(SharedString::from(format!("interface-mode-{id}")))
                            .debug_selector(move || format!("interface-mode-{id}"))
                            .min_h(px(76.))
                            .p(px(13.))
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(
                                if (id == "dark")
                                    == (self.preferences.interface.appearance == Appearance::Dark)
                                {
                                    Hsla::from(rgb(palette(cx).accent)).opacity(0.6)
                                } else {
                                    palette(cx).line.into()
                                },
                            )
                            .bg(
                                if (id == "dark")
                                    == (self.preferences.interface.appearance == Appearance::Dark)
                                {
                                    Hsla::from(rgb(palette(cx).accent)).opacity(0.12)
                                } else {
                                    palette(cx).card.into()
                                },
                            )
                            .cursor_pointer()
                            .child(icon(cx, &format!("interface-{id}")).size(px(22.)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(14. * scale))
                                            .font_weight(FontWeight::BOLD)
                                            .child(self.i18n.section("theme", id)),
                                    )
                                    .child(copy(
                                        cx,
                                        self.pref_text(if id == "dark" {
                                            "darkHint"
                                        } else {
                                            "lightHint"
                                        }),
                                        12. * scale,
                                    )),
                            )
                            .child(radio(
                                cx,
                                (id == "dark")
                                    == (self.preferences.interface.appearance == Appearance::Dark),
                            ))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.choose_appearance(
                                    if id == "light" {
                                        Appearance::Light
                                    } else {
                                        Appearance::Dark
                                    },
                                    cx,
                                );
                            }))
                    })),
            );
        let palette = card(cx)
            .w(px(right))
            .child(self.section_heading(
                cx,
                "sliders",
                self.pref_text("accentAndBlur"),
                self.interface_text("adjust_the_accent_color_and_panel_finish"),
                scale,
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(Accent::ALL.into_iter().map(|accent| {
                        let id = accent.id();
                        let color = accent.color();
                        div()
                            .id(SharedString::from(format!("interface-accent-{id}")))
                            .debug_selector(move || format!("interface-accent-{id}"))
                            .size(px(28.))
                            .rounded(px(if accent == self.preferences.interface.accent {
                                7.
                            } else {
                                14.
                            }))
                            .bg(rgb(color))
                            .border_1()
                            .border_color(rgba(0xffffff22))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .when(accent == self.preferences.interface.accent, |s| {
                                s.child(icon(cx, "interface-check").size(px(19.)))
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.choose_accent(accent, cx);
                            }))
                    })),
            )
            .child(
                div()
                    .mt(px(20.))
                    .pt(px(18.))
                    .border_t_1()
                    .border_color(palette(cx).line)
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(13. * scale))
                            .child(self.pref_text("windowsEffect"))
                            .child(format!("{}%", self.preferences.interface.windows)),
                    )
                    .child(copy(cx, self.pref_text("glassHint"), 12. * scale))
                    .child(copy(
                        cx,
                        self.interface_text("native_blur_pending"),
                        12. * scale,
                    ))
                    .child(
                        div()
                            .id("interface-blur")
                            .debug_selector(|| "interface-blur".into())
                            .h(px(28.))
                            .flex()
                            .items_center()
                            .child(
                                div()
                                    .relative()
                                    .h(px(14.))
                                    .w_full()
                                    .rounded_full()
                                    .bg(rgba(0xffffff20))
                                    .child(
                                        div()
                                            .absolute()
                                            .left_0()
                                            .top_0()
                                            .h_full()
                                            .w(relative(
                                                self.preferences.interface.windows as f32 / 100.,
                                            ))
                                            .rounded_l(px(7.))
                                            .bg(rgb(palette(cx).accent)),
                                    )
                                    .child(
                                        div()
                                            .absolute()
                                            .left(relative(
                                                self.preferences.interface.windows as f32 / 100.,
                                            ))
                                            .ml(px(-13.))
                                            .top(px(-6.))
                                            .size(px(26.))
                                            .rounded_full()
                                            .border_3()
                                            .border_color(rgb(palette(cx).accent))
                                            .bg(rgb(0xffffff)),
                                    ),
                            )
                            .child(crate::widgets::hint::anchor(
                                self.interface_runtime.glass_bounds.clone(),
                            ))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                                    s.interface_runtime.glass_dragging = true;
                                    s.preview_glass(e.position, cx);
                                }),
                            )
                            .track_focus(&self.interface_runtime.glass_focus)
                            .focusable()
                            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                let value = s.preferences.interface.windows;
                                let next = match e.keystroke.key.as_str() {
                                    "left" | "down" => Some(value.saturating_sub(1)),
                                    "right" | "up" => Some(value.saturating_add(1).min(100)),
                                    "home" => Some(0),
                                    "end" => Some(100),
                                    _ => None,
                                };
                                if let Some(value) = next {
                                    s.choose_glass(value, cx);
                                    cx.stop_propagation();
                                }
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(copy(cx, self.pref_text("transparent"), 12. * scale))
                            .child(copy(cx, self.pref_text("opaque"), 12. * scale)),
                    ),
            );
        div()
            .debug_selector(|| "interface-appearance".into())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(16.))
                    .child(mode)
                    .child(palette),
            )
            .child(self.openrgb_preferences(scale, cx))
    }
}
