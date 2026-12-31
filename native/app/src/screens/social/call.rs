//! The call where the person is, over the posts: who is in it and the same controls as in the chat.
use super::*;
use crate::screens::community::{call::VoicePhase, crt::presence_color, sharing::ScreenSharePhase};
use peligames_desktop::matrix::{MatrixPresence, ShareAudio, ShareQuality, TemporaryRoom};

/// How many people have a line of their own.
const LINES: usize = 8;
const DANGER: u32 = 0xff6b7d;

/// What the panel asks about the call.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CallAsk {
    Microphone,
    Headphones,
    Noise(&'static str),
    /// Chooses the screen and begins to share it, or stops.
    Share,
    ShareAudio(ShareAudio),
    ShareQuality(ShareQuality),
    /// Looks again for what is playing sound.
    AudioApps,
    /// Sees the screen that someone shares, or stops seeing it.
    Watch(Option<String>),
    Settings,
    Leave,
}

/// What is open under the controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CallOptions {
    Share,
    Noise,
}

impl Shell {
    pub(super) fn answer_call(&mut self, ask: CallAsk, cx: &mut Context<Self>) {
        let sharing = &mut self.community.sharing;
        match ask {
            CallAsk::Microphone => self.toggle_matrix_mic(cx),
            CallAsk::Headphones => self.toggle_matrix_deafen(cx),
            CallAsk::Noise(mode) => self.choose_noise_mode(mode, cx),
            CallAsk::Share => self.start_or_stop_matrix_screen_share(cx),
            CallAsk::ShareAudio(audio) => sharing.share_audio = audio,
            CallAsk::ShareQuality(quality) => sharing.share_quality = quality,
            CallAsk::AudioApps => self.refresh_matrix_audio_apps(cx),
            CallAsk::Watch(screen) => self.watch_matrix_screen(screen, cx),
            CallAsk::Settings => {
                self.open_chat_from_social(cx);
                self.open_matrix_settings(cx);
            }
            CallAsk::Leave => {
                self.social.update(cx, |social, _| social.call_options = None);
                self.leave_matrix_voice(None, cx);
            }
        }
        cx.notify();
    }
}

impl Social {
    /// A click that asks for `ask`.
    pub(super) fn asks_call(
        button: Stateful<Div>,
        ask: CallAsk,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        button.on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Call(ask.clone()))))
    }

    /// The room where the person is. `close` ends it for everybody.
    pub(super) fn current_room(
        &self,
        s: &Shell,
        room: &TemporaryRoom,
        close: Option<Stateful<Div>>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let status = match s.community.call.voice_phase {
            VoicePhase::Connected => "connected",
            VoicePhase::Reconnecting => "reconnecting",
            VoicePhase::Leaving => "leaving",
            VoicePhase::Joining | VoicePhase::Idle => "connecting",
        };
        let more = room.people.len().saturating_sub(LINES);
        let people = room.people.iter().take(LINES);
        let options = self.call_options.map(|options| match options {
            CallOptions::Share => self.share_options(s, look, cx),
            CallOptions::Noise => self.noise_options(s, look, cx),
        });
        div()
            .debug_selector(|| "social-call".into())
            .flex()
            .flex_col()
            .gap(look.px(10.))
            .p(look.px(12.))
            .rounded(look.px(14.))
            .border_1()
            .border_color(look.accent)
            .bg(look.surface)
            .child(
                look.row(10.)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(room.name.clone()),
                            )
                            .child(look.note(s.i18n.section("ui-matrix-call-indicator", status))),
                    )
                    .children(close),
            )
            .children(people.map(|user| self.in_the_call(s, user, look, cx)))
            .children((more > 0).then(|| look.note(format!("+{more}"))))
            .child(self.call_controls(s, look, cx))
            .children(options)
    }

    fn in_the_call(&self, s: &Shell, user: &str, look: Look, cx: &Context<Self>) -> Div {
        let speaking = s.community.call.speaking.contains(user);
        let green = Hsla::from(rgb(presence_color(MatrixPresence::Online)));
        let muted = s.is_muted_in_call(user);
        let screen = s.screen_shared_by(user);
        let watched = screen.is_some() && s.community.sharing.watching == screen;
        let watch = screen.map(|screen| {
            let label = if watched { "stop_watching" } else { "watch" };
            let button = look.button(
                format!("social-watch-{user}"),
                "matrix-screen",
                look.text(s, label),
                !watched,
            );
            Self::asks_call(button, CallAsk::Watch((!watched).then_some(screen)), cx)
        });
        look.row(9.)
            .child(
                div()
                    .rounded_full()
                    .keep_corners()
                    .border_2()
                    .border_color(if speaking { green } else { transparent_black() })
                    .child(look.avatar(s, user, 26.)),
            )
            .child(div().flex_1().min_w_0().truncate().child(s.community.short_name(user)))
            .children(muted.then(|| {
                icon_colored("matrix-mic-off", rgb(DANGER)).size(look.px(15.)).flex_shrink_0()
            }))
            .children(watch)
    }

    fn call_controls(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Div {
        let voice = &s.preferences.matrix;
        let phase = s.community.call.voice_phase;
        let busy = matches!(phase, VoicePhase::Joining | VoicePhase::Leaving);
        let share = s.community.sharing.screen_share;
        let panel = |key| s.i18n.section("ui-matrix-user-panel", key);
        let mic_off = voice.muted || voice.deafened;
        let microphone = look.control(
            "social-call-mic",
            if mic_off { "matrix-mic-off" } else { "matrix-mic" },
            panel(if mic_off { "unmute" } else { "mute" }),
            mic_off,
            !busy,
        );
        let headphones = look.control(
            "social-call-deafen",
            if voice.deafened { "matrix-headphones-off" } else { "matrix-headphones" },
            panel(if voice.deafened { "undeafen" } else { "deafen" }),
            voice.deafened,
            !busy,
        );
        let live = share == ScreenSharePhase::Live;
        let can_share = live || phase == VoicePhase::Connected && share == ScreenSharePhase::Off;
        let screen = look.control(
            "social-call-share",
            if live { "matrix-screen-off" } else { "matrix-screen" },
            look.text(
                s,
                match share {
                    ScreenSharePhase::Off => "share_screen",
                    ScreenSharePhase::Choosing => "choosing_screen",
                    ScreenSharePhase::Live => "stop_sharing",
                },
            ),
            live,
            can_share,
        );
        let screen = match (can_share, live) {
            (false, _) => screen,
            (true, true) => Self::asks_call(screen, CallAsk::Share, cx),
            (true, false) => self.opens(screen, CallOptions::Share, look, cx),
        };
        let noise = look.control(
            "social-call-noise",
            "matrix-noise",
            panel("noise_suppression"),
            false,
            true,
        );
        let settings = look.control(
            "social-call-settings",
            "settings",
            panel("profile_and_audio_settings"),
            false,
            true,
        );
        let leave = look
            .button("social-leave-room", "matrix-leave", look.text(s, "leave_room"), false)
            .when(phase == VoicePhase::Leaving, |d| d.opacity(0.45));
        let when_ready = |button: Stateful<Div>, ask| {
            if busy { button } else { Self::asks_call(button, ask, cx) }
        };
        look.row(6.)
            .child(when_ready(microphone, CallAsk::Microphone))
            .child(when_ready(headphones, CallAsk::Headphones))
            .child(screen)
            .child(self.opens(noise, CallOptions::Noise, look, cx))
            .child(Self::asks_call(settings, CallAsk::Settings, cx))
            .child(div().flex_1())
            .child(Self::asks_call(leave, CallAsk::Leave, cx))
    }

    /// A control that opens and closes what it has under all of them.
    fn opens(
        &self,
        control: Stateful<Div>,
        options: CallOptions,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let open = self.call_options == Some(options);
        control.when(open, |d| d.bg(look.accent.opacity(0.3))).on_click(cx.listener(
            move |s, _, _, cx| {
                s.call_options = (!open).then_some(options);
                if s.call_options == Some(CallOptions::Share) {
                    cx.emit(Event::Call(CallAsk::AudioApps));
                }
                cx.notify();
            },
        ))
    }

    fn noise_options(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Div {
        let panel = |key| s.i18n.section("ui-matrix-user-panel", key);
        let chosen = s.preferences.matrix.noise_mode.as_str();
        let modes =
            [("off", "off"), ("standard", "standard_webrtc"), ("rnnoise", "rnnoise_recommended")];
        div()
            .flex()
            .flex_col()
            .gap(look.px(3.))
            .child(look.note(panel("noise_suppression")))
            .children(modes.map(|(mode, key)| {
                let id = format!("social-noise-{mode}");
                Self::asks_call(
                    look.option(id, panel(key), chosen == mode),
                    CallAsk::Noise(mode),
                    cx,
                )
            }))
    }
}
