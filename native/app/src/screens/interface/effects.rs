use super::*;
use peligames_desktop::interface::LaunchEffect;
impl Shell {
    pub(super) fn interface_effects(&self, width: f32, scale: f32, cx: &mut Context<Self>) -> Div {
        let entitled = self.discord_entitled();
        let columns = if width <= 400. {
            1.
        } else if width <= 760. {
            2.
        } else {
            3.
        };
        let card_width = (width - 12. * (columns - 1.)) / columns;
        let mods = toggle::row(
            cx,
            "interface-cover-mods",
            self.pref_text("coverMods"),
            self.pref_text("coverModsHint"),
            self.preferences.interface.cover_mods,
        );
        div()
            .debug_selector(|| "interface-effects".into())
            .child(
                div()
                    .mb(px(16.))
                    .child(mods.on_click(cx.listener(|s, _, _, cx| s.toggle_cover_mods(cx)))),
            )
            .child(self.section_heading(
                cx,
                "interface-bolt",
                self.pref_text("launchEffect"),
                self.pref_text("launchEffectHint"),
                scale,
            ))
            .when(!entitled, |s| s.child(self.exclusive_notice("exclusiveEffects", "effects", cx)))
            .child(
                div().flex().flex_wrap().gap(px(12.)).children(
                    [
                        ("smooth", "smoothEffect", "smoothHint"),
                        ("shrink", "shrinkEffect", "shrinkHint"),
                        ("shatter", "shatterEffect", "shatterHint"),
                        ("particles", "particlesEffect", "particlesHint"),
                        ("freeze", "freezeEffect", "freezeHint"),
                        ("aquarium", "aquariumEffect", "aquariumHint"),
                        ("penguin", "penguinEffect", "penguinHint"),
                        ("disabled", "noLaunchEffect", "noLaunchEffectHint"),
                    ]
                    .map(|(id, name, hint)| {
                        let effect = match id {
                            "shrink" => LaunchEffect::Shrink,
                            "shatter" => LaunchEffect::Shatter,
                            "particles" => LaunchEffect::Particles,
                            "freeze" => LaunchEffect::Freeze,
                            "aquarium" => LaunchEffect::Aquarium,
                            "penguin" => LaunchEffect::Penguin,
                            "disabled" => LaunchEffect::Disabled,
                            _ => LaunchEffect::Smooth,
                        };
                        let locked = !effect.free() && !entitled;
                        let selected = self.preferences.interface.effective_effect(entitled) == effect;
                        div()
                            .id(SharedString::from(format!("interface-effect-{id}")))
                            .debug_selector(move || format!("interface-effect-{id}"))
                            .w(px(card_width))
                            .min_h(px(118.))
                            .p(px(16.))
                            .rounded(px(14.))
                            .border_1()
                            .border_color(if selected {
                                Hsla::from(rgb(palette(cx).accent))
                            } else {
                                palette(cx).line.into()
                            })
                            .bg(if selected {
                                Hsla::from(rgb(palette(cx).accent)).opacity(0.10)
                            } else {
                                palette(cx).card.into()
                            })
                            .backdrop_blur(px(palette(cx).page_blur))
                            .when(locked, |s| s.opacity(0.65))
                            .cursor_pointer()
                            .on_click(
                                cx.listener(move |s, _, _, cx| s.choose_launch_effect(effect, cx)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        div()
                                            .size(px(34.))
                                            .rounded(px(9.))
                                            .bg(palette(cx).line)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(if id == "penguin" {
                                                crate::widgets::artwork::artwork("effect-penguin.svg")
                                                .size(px(20.))
                                                .into_any_element()
                                            } else {
                                                icon(cx, &format!("effect-{id}"))
                                                    .size(px(20.))
                                                    .into_any_element()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_size(px(14. * scale))
                                            .font_weight(FontWeight::BOLD)
                                            .child(self.pref_text(name)),
                                    )
                                    .when(locked, |s| {
                                        s.child(icon(cx, "interface-lock").size(px(14.)))
                                    })
                                    .child(radio(cx, selected).size(px(14.))),
                            )
                            .child(div().mt(px(7.)).child(copy(
                                cx,
                                self.pref_text(hint),
                                12. * scale,
                            )))
                    }),
                ),
            )
    }
}
