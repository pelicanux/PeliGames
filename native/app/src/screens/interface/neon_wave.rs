//! Settings of the Neon Wave theme, from NeonWavePreferences.tsx.
use super::{slider::Slider, *};
use crate::theme_effects::Audio;

impl Shell {
    fn neon_wave_text(&self, key: &str) -> String {
        self.i18n.section("ui-neon-wave-preferences", key)
    }

    pub(super) fn neon_wave_preferences(&self, scale: f32, cx: &mut Context<Self>) -> Div {
        let options = &self.preferences.interface.neon_wave;
        let (status, error) = match self.theme_effects.read(cx).audio() {
            Audio::Off => ("audio_reaction_off", None),
            Audio::Paused => ("effect_paused_to_save_resources", None),
            Audio::Connecting => ("connecting_to_audio", None),
            Audio::Listening => ("reacting_to_audio_output", None),
            Audio::Unavailable(error) => {
                ("audio_unavailable_ambient_motion_active", Some(error.clone()))
            }
        };
        let audio = options.audio;
        let small = |cx: &App, key: &str| copy(cx, self.neon_wave_text(key), 13. * scale);
        let label = |key: &str, value: u8| {
            div()
                .flex()
                .justify_between()
                .mt(px(20.))
                .mb(px(8.))
                .text_size(px(16. * scale))
                .child(self.neon_wave_text(key))
                .child(format!("{value}%"))
        };
        card(cx)
            .debug_selector(|| "neon-wave-preferences".into())
            .mt(px(18.))
            .child(
                div()
                    .text_size(px(18. * scale))
                    .font_weight(FontWeight::BOLD)
                    .child("Neon Wave"),
            )
            .child(div().mt(px(6.)).child(copy(
                cx,
                self.neon_wave_text(
                    "soft_lava_synth_colors_and_audio_pulses_your_previous_palette_is_preserved_in_standard",
                ),
                14. * scale,
            )))
            .child(
                div()
                    .id("neon-wave-audio")
                    .debug_selector(|| "neon-wave-audio".into())
                    .focusable()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .mt(px(14.))
                    .mb(px(8.))
                    .cursor_pointer()
                    .text_size(px(16. * scale))
                    .child(checkbox(cx, audio))
                    .child(self.neon_wave_text("react_to_computer_audio"))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.update_interface(|p| p.neon_wave.audio = !audio, cx);
                    })),
            )
            .child(small(
                cx,
                "uses_the_default_audio_output_without_microphone_access_or_recordings_pauses_while_hidde",
            ))
            .child(label("intensity", options.intensity))
            .child(self.slider(Slider::NeonIntensity, options.intensity, cx))
            .child(label("music_response", options.reaction))
            .child(self.slider(Slider::NeonReaction, options.reaction, cx))
            .child(small(
                cx,
                "controls_beat_strength_without_changing_background_brightness",
            ))
            .child(
                div()
                    .mt(px(12.))
                    .text_size(px(12. * scale))
                    .text_color(rgb(palette(cx).tones.soft))
                    .child(self.neon_wave_text(status)),
            )
            .children(error.map(|error| copy(cx, error, 13. * scale)))
    }
}

fn checkbox(cx: &App, on: bool) -> Div {
    let colors = palette(cx);
    div()
        .size(px(17.))
        .flex_shrink_0()
        .rounded(px(3.))
        .border_1()
        .border_color(if on { rgb(colors.accent) } else { rgb(colors.muted) })
        .flex()
        .items_center()
        .justify_center()
        .when(on, |square| {
            square.bg(rgb(colors.accent)).child(
                icon_colored("interface-check", rgb(colors.tones.foreground)).size(px(13.)),
            )
        })
}
