use super::*;
use crate::widgets::theme_sample::Lettering;
use peligames_desktop::interface::InterfaceTheme;
impl Shell {
    pub(super) fn interface_themes(&self, width: f32, scale: f32, cx: &mut Context<Self>) -> Div {
        let entitled = self.discord_entitled();
        let transitioning = self.theme_transitioning(cx);
        let active_theme = self.active_theme();
        let columns = if width <= 560. { 1. } else { 2. };
        let gap = if width <= 760. { 10. } else { 14. };
        let card_width = (width - gap * (columns - 1.)) / columns;
        div()
            .debug_selector(|| "interface-themes".into())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        self.section_heading(
                            cx,
                            "interface-image",
                            self.interface_text("interface_themes"),
                            self.interface_text("a_visual_identity_for_your_entire_library"),
                            scale,
                        )
                        .flex_1(),
                    )
                    .child(badge(
                        cx,
                        self.theme_name(active_theme),
                    )),
            )
            .when(!entitled, |s| s.child(self.exclusive_notice("exclusiveThemes", "themes", cx)))
            .child(
                div().flex().flex_wrap().gap(px(gap)).children(
                    [
                        (
                            "standard",
                            InterfaceTheme::Standard,
                            "original_interface_with_your_preferred_colors_and_appearance",
                        ),
                        (
                            "hackerman",
                            InterfaceTheme::Hackerman,
                            "black_and_terminal_green_digital_rain_and_a_retro_screen",
                        ),
                        (
                            "neon-wave",
                            InterfaceTheme::NeonWave,
                            "neon_lava_pulsing_with_music_and_game_audio",
                        ),
                        (
                            "pixel-valley",
                            InterfaceTheme::PixelValley,
                            "a_little_farm_in_pixel_art_that_follows_the_time_of_day",
                        ),
                        (
                            "cartridge",
                            InterfaceTheme::Cartridge,
                            "colored_bands_and_plastic_of_the_old_cartridges",
                        ),
                        (
                            "sixteen-bits",
                            InterfaceTheme::SixteenBits,
                            "light_gray_and_purple_of_the_consoles_of_the_nineties",
                        ),
                    ]
                    .map(|(id, theme, hint)| {
                        let locked = theme != InterfaceTheme::Standard && !entitled;
                        let selected = active_theme == theme;
                        div()
                            .id(SharedString::from(format!("interface-theme-{id}")))
                            .debug_selector(move || format!("interface-theme-{id}"))
                            .w(px(card_width))
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .rounded(px(16.))
                            .overflow_hidden()
                            .border_1()
                            .border_color(if selected {
                                Hsla::from(rgb(palette(cx).accent)).opacity(0.6)
                            } else {
                                palette(cx).line.into()
                            })
                            .bg(if selected {
                                Hsla::from(rgb(palette(cx).accent)).opacity(0.12)
                            } else {
                                palette(cx).card.into()
                            })
                            .backdrop_blur(px(palette(cx).page_blur))
                            .when(locked || transitioning, |s| s.opacity(0.65))
                            .when(!locked && !transitioning, |s| {
                                s.cursor_pointer().hover(|s| {
                                    s.border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.55))
                                })
                            })
                            .when(locked, |s| {
                                self.locked_theme_hint(s, format!("theme-lock-{id}"), cx)
                            })
                            .on_click(cx.listener(move |s, _, window, cx| {
                                s.choose_theme(theme, window, cx)
                            }))
                            .child(
                                div()
                                    .relative()
                                    .mx(px(8.))
                                    .mt(px(8.))
                                    .h(px(if width <= 760. { 90. } else { 112. }))
                                    .rounded(px(10.))
                                    .overflow_hidden()
                                    .child(self.interface_samples.face(
                                        theme,
                                        Lettering {
                                            small: width <= 760.,
                                            scale,
                                            logo: if width <= 760. { 26. } else { 34. },
                                        },
                                        cx,
                                    )),
                            )
                            .child(
                                div()
                                    .px(px(16.))
                                    .pt(px(16.))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.))
                                            .text_size(px(15. * scale))
                                            .font_weight(FontWeight::BOLD)
                                            .child(self.theme_name(theme))
                                            .when(locked, |s| {
                                                s.child(icon(cx, "interface-lock").size(px(14.)))
                                            }),
                                    )
                                    .child(radio(cx, selected)),
                            )
                            .child(
                                div()
                                    .px(px(16.))
                                    .pt(px(8.))
                                    .pb(px(17.))
                                    .min_h(px(44.))
                                    .child(copy(cx, self.interface_text(hint), 12. * scale)),
                            )
                    }),
                ),
            )
            .when(active_theme == InterfaceTheme::NeonWave, |s| {
                s.child(self.neon_wave_preferences(scale, cx))
            })
            .when(active_theme == InterfaceTheme::Hackerman, |s| {
                s.child(
                    div()
                        .debug_selector(|| "hackerman-palette-note".into())
                        .mt(px(16.))
                        .child(copy(
                            cx,
                            self.interface_text(
                                "hackerman_uses_its_own_dark_palette_your_previous_colors_and_appearance_are_preserved_in",
                            ),
                            13. * scale,
                        )),
                )
            })
    }

    pub(crate) fn theme_name(&self, theme: InterfaceTheme) -> String {
        match theme {
            InterfaceTheme::Standard => self.interface_text("standard"),
            InterfaceTheme::Hackerman => "Hackerman".into(),
            InterfaceTheme::NeonWave => "Neon Wave".into(),
            InterfaceTheme::PixelValley => self.interface_text("pixel_valley"),
            InterfaceTheme::Cartridge => self.interface_text("cartridge"),
            InterfaceTheme::SixteenBits => "16 Bits".into(),
        }
    }

    /// Says why the card cannot be chosen, as the title of the disabled button does.
    fn locked_theme_hint(
        &self,
        card: Stateful<Div>,
        key: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let anchor = self
            .hints
            .register(key.clone(), self.pref_text("exclusiveThemesHint"));
        card.child(crate::widgets::hint::anchor(anchor))
            .on_hover(cx.listener(move |s, over, _, cx| {
                if *over {
                    s.begin_hint(&key, false, cx);
                } else {
                    s.hints.leave(&key);
                }
                cx.notify();
            }))
    }
}
