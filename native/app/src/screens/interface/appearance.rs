use super::{picker::Target, slider::Slider, *};
use peligames_desktop::interface::{Accent, Appearance, InterfaceTheme};
impl Shell {
    pub(super) fn interface_appearance(
        &self,
        width: f32,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.active_theme();
        let exclusive = theme != InterfaceTheme::Standard;
        let locked = exclusive || self.theme_transitioning(cx);
        let synced =
            self.preferences.interface.openrgb.enabled && !theme.has_fixed_colors();
        let own = self.preferences.interface.own_accent;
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
                            .when(locked, |s| s.opacity(0.5))
                            .when(!locked, |s| s.cursor_pointer())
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
        let personalization = card(cx)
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
                    .items_center()
                    .children(Accent::ALL.into_iter().map(|accent| {
                        let id = accent.id();
                        let color = accent.color();
                        let selected = !synced && !own.on && accent == self.preferences.interface.accent;
                        div()
                            .id(SharedString::from(format!("interface-accent-{id}")))
                            .debug_selector(move || format!("interface-accent-{id}"))
                            .size(px(28.))
                            .rounded(px(if selected { 7. } else { 14. }))
                            .bg(rgb(color))
                            .border_1()
                            .border_color(rgba(0xffffff22))
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(locked || synced, |s| s.opacity(0.5))
                            .when(!locked && !synced, |s| s.cursor_pointer())
                            .when(selected, |s| {
                                s.child(icon(cx, "interface-check").size(px(19.)))
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.choose_accent(accent, cx);
                            }))
                    }))
                    .child(self.own_accent(!locked && !synced, scale, cx)),
            )
            .when(own.on && !locked && !synced, |d| {
                d.child(self.color_picker(Target::Accent, scale, cx))
            })
            .when(synced, |s| {
                s.child(div().mt(px(20.)).child(copy(
                    cx,
                    self.interface_text(
                        "color_controlled_by_openrgb_disable_sync_below_to_choose_a_color_manually",
                    ),
                    12. * scale,
                )))
            })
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
                            .child(if self.preferences.interface.windows == 100 {
                                self.pref_text("opaque")
                            } else {
                                format!("{}%", self.preferences.interface.windows)
                            }),
                    )
                    .child(copy(cx, self.pref_text("glassHint"), 12. * scale))
                    .child(copy(
                        cx,
                        self.interface_text("native_blur_pending"),
                        12. * scale,
                    ))
                    .child(self.slider(Slider::Glass, self.preferences.interface.windows, cx))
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
            .when(exclusive, |s| {
                s.child(
                    div()
                        .debug_selector(|| "interface-palette-note".into())
                        .flex()
                        .gap(px(9.))
                        .px(px(14.))
                        .py(px(12.))
                        .mb(px(16.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(palette(cx).line)
                        .child(
                            icon_colored("info-title", rgb(palette(cx).muted))
                                .size(px(18.))
                                .flex_shrink_0()
                                .mt(px(2.)),
                        )
                        .child(
                            copy(
                                cx,
                                self.interface_text(
                                    "uses_its_own_palette_select_standard_to_choose_colors_or_light_mode",
                                )
                                .replace("{{currenttheme}}", &self.theme_name(theme)),
                                13. * scale,
                            )
                            .flex_1()
                            .min_w_0(),
                        ),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(16.))
                    .child(mode)
                    .child(personalization),
            )
            .child(self.interface_scenery(scale, cx))
            .child(self.openrgb_preferences(scale, cx))
    }

    /// The way to the palette, with the color that was chosen there.
    fn own_accent(&self, open: bool, scale: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        const ID: &str = "interface-accent-own";
        let colors = palette(cx);
        let own = self.preferences.interface.own_accent;
        let chosen = own.on && open;
        let accent = Hsla::from(rgb(colors.accent));
        div()
            .id(ID)
            .debug_selector(|| ID.into())
            .h(px(32.))
            .pl(px(6.))
            .pr(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded_full()
            .border_1()
            .border_color(if chosen { accent.opacity(0.7) } else { colors.line.into() })
            .bg(if chosen { accent.opacity(0.16) } else { colors.card.into() })
            .text_size(px(13. * scale))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().size(px(20.)).rounded_full().bg(rgb(own.color)))
            .child(self.interface_text("your_color"))
            .when(!open, |d| d.opacity(0.5))
            .when(open, |d| d.cursor_pointer().hover(move |d| d.border_color(accent)))
            .on_click(cx.listener(|s, _, _, cx| s.choose_own_accent(cx)))
    }
}
