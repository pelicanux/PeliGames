//! Voice call domain state, LiveKit/Matrix call lifecycle, poller, and audio controls.
use crate::{
    screens::community::{media::state::user_of_identity, sharing::state::ScreenSharePhase},
    state::Shell,
};
use gpui::*;
use peligames_desktop::achievements::Deed;
use peligames_desktop::matrix::{
    CallConnectionState, CallEvent, ScreenShareState, UserAudioPreference, new_call_id,
};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum VoicePhase {
    #[default]
    Idle,
    Joining,
    Connected,
    Reconnecting,
    Leaving,
}

pub struct CallState {
    pub members_horizontal_drag: std::rc::Rc<std::cell::Cell<Option<(f32, f32)>>>,
    pub members_scroll: crate::widgets::scrollbar::ScrollbarState,
    pub voice_phase: VoicePhase,
    pub voice_room: Option<String>,
    pub voice_call_id: Option<String>,
    pub voice_error: Option<String>,
    pub voice_started_at: Option<Instant>,
    pub speaking: HashSet<String>,
    /// Who has the microphone off, as the voice server tells.
    pub muted: HashSet<String>,
    pub call_chat: bool,
    pub noise_menu_open: bool,
    pub call_join_task: Option<Task<()>>,
    pub call_leave_task: Option<Task<()>>,
    pub call_poll_task: Option<Task<()>>,
    pub audio_route_task: Option<Task<()>>,
}

impl CallState {
    pub fn new() -> Self {
        Self {
            members_scroll: Default::default(),
            members_horizontal_drag: Default::default(),
            voice_phase: VoicePhase::Idle,
            voice_room: None,
            voice_call_id: None,
            voice_error: None,
            voice_started_at: None,
            speaking: HashSet::new(),
            muted: HashSet::new(),
            call_chat: false,
            noise_menu_open: false,
            call_join_task: None,
            call_leave_task: None,
            call_poll_task: None,
            audio_route_task: None,
        }
    }

    pub fn in_selected_call(&self, selected_room: &str) -> bool {
        self.voice_phase != VoicePhase::Idle && self.voice_room.as_deref() == Some(selected_room)
    }

    pub fn reset(&mut self, keep_leave_task: bool) {
        self.call_join_task = None;
        self.call_poll_task = None;
        self.audio_route_task = None;
        if !keep_leave_task {
            self.call_leave_task = None;
        }
        self.voice_phase = VoicePhase::Idle;
        self.voice_room = None;
        self.voice_call_id = None;
        self.voice_error = None;
        self.voice_started_at = None;
        self.speaking.clear();
        self.muted.clear();
        self.call_chat = false;
        self.noise_menu_open = false;
    }
}

impl Shell {
    pub fn join_matrix_voice(&mut self, room_id: String, cx: &mut Context<Self>) {
        if matches!(
            self.community.call.voice_phase,
            VoicePhase::Joining | VoicePhase::Leaving
        ) {
            return;
        }
        if self.community.call.voice_room.as_deref() == Some(room_id.as_str())
            && self.community.call.voice_phase != VoicePhase::Idle
        {
            return;
        }
        let encrypted = self
            .community
            .channels
            .rooms
            .get(&room_id)
            .is_some_and(|r| r.info.encrypted);
        if encrypted {
            self.message = Some("Canais de voz criptografados ainda requerem Element.".into());
            cx.notify();
            return;
        }
        let switching_from_active = self.community.call.voice_phase != VoicePhase::Idle;
        if switching_from_active {
            // Stop stale poller/screen state first without dropping voice_phase to Idle so the
            // dock and titlebar indicator remain visible while switching channels.
            self.community.call.call_poll_task = None;
            self.community.call.audio_route_task = None;
            self.community.call.speaking.clear();
            self.community.call.muted.clear();
            self.community.call.voice_started_at = None;
            self.community
                .sharing
                .clear_call_state(&mut self.retired_images);
        }
        let call_id = new_call_id();
        self.community.call.voice_phase = VoicePhase::Joining;
        self.community.call.voice_room = Some(room_id.clone());
        self.community.call.voice_call_id = Some(call_id.clone());
        self.community.call.voice_error = None;
        self.community.select_room(&room_id);

        if cfg!(test) {
            self.community.call.voice_phase = VoicePhase::Connected;
            self.community.call.voice_started_at = Some(Instant::now());
            cx.notify();
            return;
        }

        let host = self.services.clone();
        let prefs = self.preferences.matrix.clone();
        let (muted, vol, mic_vol, agc, noise, input, output) = (
            prefs.muted || prefs.deafened,
            if prefs.deafened { 0 } else { prefs.volume },
            prefs.mic_volume,
            prefs.agc,
            prefs.noise_mode(),
            prefs.input.clone(),
            prefs.output.clone(),
        );
        // Apply saved per-user volumes before call starts
        for (user, pref) in &prefs.user_volumes {
            let target = if pref.muted { 0 } else { pref.volume };
            let _ = host.matrix_set_user_volume(user, target);
        }

        let already_joined = self
            .community
            .channels
            .rooms
            .get(&room_id)
            .is_some_and(|r| r.info.joined);
        let expected_call_id = call_id.clone();
        let join_room_id = room_id.clone();
        let failed_room_id = room_id.clone();
        self.community.call.call_join_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if switching_from_active {
                        let _ = host.matrix_stop_call();
                    }
                    if !already_joined {
                        host.matrix_join_room(&room_id)?;
                    }
                    host.matrix_prepare_call(&room_id)?;
                    host.matrix_start_call(
                        room_id, call_id, noise, muted, vol, mic_vol, agc, false, input, output,
                    )
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.call.call_join_task = None;
                if s.community.call.voice_call_id.as_deref() != Some(&expected_call_id) {
                    return;
                }
                match res {
                    Ok((_, ev_rx, _meter_rx)) => {
                        let room_entry =
                            s.community.channels.rooms.entry(join_room_id).or_default();
                        room_entry.info.joined = true;
                        s.community.call.voice_started_at = Some(Instant::now());
                        s.spawn_call_event_poller(ev_rx, expected_call_id, cx);
                        cx.notify();
                    }
                    Err(e) => {
                        s.community.call.voice_phase = VoicePhase::Idle;
                        s.leave_temporary_room(&failed_room_id, cx);
                        s.community.call.voice_room = None;
                        s.community.call.voice_call_id = None;
                        s.community.call.voice_error = Some(e.clone());
                        s.message = Some(e);
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }

    fn spawn_call_event_poller(
        &mut self,
        ev_rx: std::sync::mpsc::Receiver<CallEvent>,
        expected_call_id: String,
        cx: &mut Context<Self>,
    ) {
        self.community.call.call_poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(60))
                    .await;
                let mut events = Vec::new();
                let mut disconnected = false;
                loop {
                    match ev_rx.try_recv() {
                        Ok(ev) => events.push(ev),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            disconnected = true;
                            break;
                        }
                    }
                }
                if !events.is_empty() || disconnected {
                    let keep = this
                        .update(cx, |s, cx| {
                            for ev in events {
                                match ev {
                                    CallEvent::Status { call_id, state, .. } => {
                                        if s.community.call.voice_call_id.as_deref()
                                            == Some(&call_id)
                                            && s.community.call.voice_phase != VoicePhase::Leaving
                                        {
                                            if state == CallConnectionState::Connected {
                                                s.achieve(Deed::Call, cx);
                                            }
                                            s.community.call.voice_phase = match state {
                                                CallConnectionState::Connected => {
                                                    VoicePhase::Connected
                                                }
                                                CallConnectionState::Reconnecting => {
                                                    VoicePhase::Reconnecting
                                                }
                                            };
                                        }
                                    }
                                    CallEvent::Speaking {
                                        call_id,
                                        identities,
                                    } => {
                                        if s.community.call.voice_call_id.as_deref()
                                            == Some(&call_id)
                                        {
                                            s.community.call.speaking = identities
                                                .into_iter()
                                                .map(|id| user_of_identity(&id).to_string())
                                                .collect();
                                        }
                                    }
                                    CallEvent::Muted { call_id, identities } => {
                                        if s.community.call.voice_call_id.as_deref()
                                            == Some(&call_id)
                                        {
                                            s.community.call.muted = identities
                                                .iter()
                                                .map(|id| user_of_identity(id).to_string())
                                                .collect();
                                        }
                                    }
                                    CallEvent::Screens {
                                        call_id,
                                        identities,
                                    } => {
                                        if s.community.call.voice_call_id.as_deref()
                                            == Some(&call_id)
                                        {
                                            s.community.sharing.shares = identities.clone();
                                            if let Some(w) = s.community.sharing.watching.as_deref()
                                                && w != "local"
                                                && !identities.iter().any(|x| x == w)
                                            {
                                                s.community.sharing.watching = None;
                                                s.community.sharing.call_fullscreen = false;
                                            }
                                        }
                                    }
                                    CallEvent::ScreenStatus(ev) => {
                                        s.community.sharing.screen_share = match ev.state {
                                            ScreenShareState::Choosing => {
                                                ScreenSharePhase::Choosing
                                            }
                                            ScreenShareState::Live => ScreenSharePhase::Live,
                                            ScreenShareState::Off => ScreenSharePhase::Off,
                                        };
                                        if let Some(err) = ev.error {
                                            s.message = Some(err);
                                        }
                                        if ev.state == ScreenShareState::Live
                                            && s.community.sharing.watching.is_none()
                                        {
                                            s.watch_matrix_screen(Some("local".into()), cx);
                                        } else if ev.state == ScreenShareState::Off
                                            && s.community.sharing.watching.as_deref()
                                                == Some("local")
                                        {
                                            s.watch_matrix_screen(None, cx);
                                        }
                                    }
                                    CallEvent::Ended { call_id, error } => {
                                        if s.community.call.voice_call_id.as_deref()
                                            == Some(&call_id)
                                        {
                                            s.finish_matrix_call_cleanup(error, cx);
                                        }
                                    }
                                }
                            }
                            if disconnected
                                && s.community.call.voice_phase != VoicePhase::Idle
                                && s.community.call.voice_call_id.as_deref()
                                    == Some(expected_call_id.as_str())
                            {
                                s.finish_matrix_call_cleanup(None, cx);
                            }
                            cx.notify();
                            s.community.call.voice_phase != VoicePhase::Idle
                                && s.community.call.voice_call_id.as_deref()
                                    == Some(expected_call_id.as_str())
                        })
                        .unwrap_or(false);
                    if !keep || disconnected {
                        break;
                    }
                }
            }
        }));
    }

    pub fn leave_matrix_voice(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        if self.community.call.voice_phase == VoicePhase::Idle {
            return;
        }
        self.community.call.voice_phase = VoicePhase::Leaving;
        self.community.call.call_join_task = None;
        self.community.sharing.close_share_popovers();
        if cfg!(test) {
            self.finish_matrix_call_cleanup(error, cx);
            return;
        }
        let host = self.services.clone();
        self.community.call.call_leave_task = Some(cx.spawn(async move |this, cx| {
            let _ = cx
                .background_executor()
                .spawn(async move { host.matrix_stop_call() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.call.call_leave_task = None;
                s.finish_matrix_call_cleanup(error, cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn finish_matrix_call_cleanup(&mut self, error: Option<String>, cx: &mut Context<Self>) {
        self.community.call.call_poll_task = None;
        self.community.call.voice_phase = VoicePhase::Idle;
        if let Some(room) = self.community.call.voice_room.take() {
            self.leave_temporary_room(&room, cx);
        }
        self.community.call.voice_call_id = None;
        self.community.call.voice_started_at = None;
        self.community.call.speaking.clear();
        self.community.call.muted.clear();
        self.community
            .sharing
            .clear_call_state(&mut self.retired_images);
        if let Some(err) = error.filter(|e| !e.is_empty()) {
            self.community.call.voice_error = Some(err.clone());
            self.message = Some(err);
        }
        cx.notify();
    }

    /// Shows the call of this account whole in the chat, or only the chat without one.
    pub fn open_current_call(&mut self, cx: &mut Context<Self>) {
        if let Some(room) = self.community.call.voice_room.clone() {
            self.community.select_room(&room);
        }
        self.community.call.call_chat = false;
        self.open_matrix_chat(cx);
    }

    /// Whether `user` has the microphone off in the call of this account.
    pub fn is_muted_in_call(&self, user: &str) -> bool {
        if self.community.session.user_id.as_deref() == Some(user) {
            // The own microphone answers at once, without the way to the server.
            self.preferences.matrix.muted || self.preferences.matrix.deafened
        } else {
            self.community.call.muted.contains(user)
        }
    }

    pub fn choose_noise_mode(&mut self, mode: &str, cx: &mut Context<Self>) {
        let voice = &self.preferences.matrix;
        self.apply_voice_prefs(
            voice.muted,
            voice.deafened,
            voice.volume,
            voice.mic_volume,
            mode.to_owned(),
            voice.agc,
            cx,
        );
    }

    pub fn toggle_matrix_mic(&mut self, cx: &mut Context<Self>) {
        let m = &self.preferences.matrix;
        if m.deafened {
            self.apply_voice_prefs(
                false,
                false,
                m.volume,
                m.mic_volume,
                m.noise_mode.clone(),
                m.agc,
                cx,
            );
        } else {
            self.apply_voice_prefs(
                !m.muted,
                false,
                m.volume,
                m.mic_volume,
                m.noise_mode.clone(),
                m.agc,
                cx,
            );
        }
    }

    pub fn toggle_matrix_deafen(&mut self, cx: &mut Context<Self>) {
        let m = &self.preferences.matrix;
        self.apply_voice_prefs(
            m.muted,
            !m.deafened,
            m.volume,
            m.mic_volume,
            m.noise_mode.clone(),
            m.agc,
            cx,
        );
    }

    pub fn apply_voice_prefs(
        &mut self,
        muted: bool,
        deafened: bool,
        volume: u32,
        mic_volume: u32,
        noise_mode: String,
        agc: bool,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.preferences.clone();
        next.matrix.muted = muted;
        next.matrix.deafened = deafened;
        next.matrix.volume = volume.min(200);
        next.matrix.mic_volume = mic_volume.min(200);
        next.matrix.noise_mode = noise_mode;
        next.matrix.agc = agc;
        if let Err(e) = self.services.save_preferences(&next) {
            self.message = Some(e);
            cx.notify();
            return;
        }
        self.preferences = next;
        let parsed_noise = self.preferences.matrix.noise_mode();
        if self.community.call.voice_phase != VoicePhase::Idle && !cfg!(test) {
            let effective_muted = muted || deafened;
            let effective_vol = if deafened { 0 } else { volume.min(200) };
            let _ = self.services.matrix_update_call_controls(
                effective_muted,
                effective_vol,
                Some(parsed_noise),
                Some(mic_volume.min(200)),
                Some(agc),
            );
        }
        cx.notify();
    }

    pub fn set_matrix_user_volume(
        &mut self,
        user: String,
        volume: u32,
        muted: bool,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.preferences.clone();
        next.matrix.user_volumes.insert(
            user.clone(),
            UserAudioPreference {
                volume: volume.min(200),
                muted,
            },
        );
        if let Err(e) = self.services.save_preferences(&next) {
            self.message = Some(e);
            cx.notify();
            return;
        }
        self.preferences = next;
        if !cfg!(test) {
            let effective = if muted { 0 } else { volume.min(200) };
            let _ = self.services.matrix_set_user_volume(&user, effective);
        }
        cx.notify();
    }

    pub fn set_matrix_audio_device(
        &mut self,
        input: Option<String>,
        output: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let mut next = self.preferences.clone();
        next.matrix.input = input.clone();
        next.matrix.output = output.clone();
        if let Err(e) = self.services.save_preferences(&next) {
            self.message = Some(e);
            cx.notify();
            return;
        }
        self.preferences = next;
        if !cfg!(test) {
            let host = self.services.clone();
            self.community.call.audio_route_task =
                Some(cx.background_executor().spawn(async move {
                    let _ = host.matrix_audio_route(input, output);
                }));
        }
        cx.notify();
    }
}
