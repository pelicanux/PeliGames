//! Desktop-level coordinator and persistent preferences for Matrix chat, voice calls,
//! screen sharing, audio routing, and XDG GlobalShortcuts.

pub mod direct;
mod friends;
pub mod attachment;
pub mod gallery;
mod pasted;
mod temporary;
mod videos;

use crate::{DesktopServices, proton::runtime};
pub use peligames_core::matrix::{
    audio::{AudioDevice, AudioDevices, audio_devices, audio_route},
    call::{
        CallConnectionState, CallEvent, set_screen_share, set_user_volume, start_room_call,
        stop_call, stop_call_blocking, update_controls, watch_screen,
    },
    channel_settings::{
        ChannelChange, ChannelSettings, get_channel_settings, invite_to_channel,
        update_channel_settings,
    },
    chat::{
        self, CallMemberEntry, ChannelKind, ChatMessage, HistoryPage, MatrixPresence, PREMIUM_ROOM,
        PremiumAccess, ROOM, RoomInfo, RoomStateSummary, RoomSyncDelta, SyncError, SyncResult,
        VOICE_ROOM_TYPES, community_rooms_from_state, create_channel, delete_channel, display_name,
        edit_message, fetch_community_rooms, fetch_media, fetch_profile_name,
        join_room, joined_members,
        moderate_user, parse_game_activity_name, premium_access, react_to_message, redact_event,
        report_event, room_history, room_state_summary, send_message, send_read_receipt,
        send_typing, set_game_activity, set_profile_avatar, set_profile_name, set_user_blocked,
        sync_once, upload_file_message, TimelineItem,
    },
    choose_tls_backend,
    friends::{ROOM_TYPE as FRIENDSHIP_ROOM_TYPE, Book, CallInvite, Friend, FriendNews, Membership, RoomNews, Signal, Stage, is_person},
    gifs::{GifMedia, fetch_external_media_bytes, gif_media},
    rtc::{
        RtcIdentity, clear_call_membership_state_key, current_identity, prepare_credentials,
    },
    screen::{
        self, PREVIEW, ScreenShareState, ScreenStatusEvent, ShareQuality, StageFrame, StageSlot,
        stage,
    },
    screen_audio::{AudioApp, ShareAudio, available as screen_audio_available, screen_audio_apps},
    shortcuts::{
        ShortcutEvent, ShortcutPreferences, configure_voice_shortcuts, stop_shortcuts,
        validate as validate_shortcut,
    },
    temporary::{
        Found, Notice, Opening, TemporaryBook, TemporaryNews, TemporaryRoom, is_temporary,
    },
    voice::{NoiseMode, VoiceMeter, run_mic_test},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, atomic::AtomicBool, mpsc},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserAudioPreference {
    pub volume: u32,
    pub muted: bool,
}

impl Default for UserAudioPreference {
    fn default() -> Self {
        Self {
            volume: 100,
            muted: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub muted: bool,
    pub deafened: bool,
    pub volume: u32,
    pub mic_volume: u32,
    pub noise_mode: String,
    pub agc: bool,
    pub input: Option<String>,
    pub output: Option<String>,
    pub screen_fit: String,
    pub share_audio: ShareAudio,
    pub share_quality: ShareQuality,
    pub call_members_hidden: bool,
    pub dock_right: f32,
    pub dock_bottom: f32,
    pub last_room: Option<String>,
    pub shortcuts: ShortcutPreferences,
    pub presence: BTreeMap<String, String>,
    pub user_volumes: BTreeMap<String, UserAudioPreference>,
    /// How the person appears to others while a member, once it was chosen.
    pub card: Option<chat::CardStyle>,
    /// How wide the panel of the community is, once it was stretched.
    pub panel_width: Option<f32>,
    /// Whether that panel shows only the friends who are online, instead of everyone.
    pub panel_friends: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            muted: true,
            deafened: false,
            volume: 100,
            mic_volume: 100,
            noise_mode: "rnnoise".into(),
            agc: true,
            input: None,
            output: None,
            screen_fit: "contain".into(),
            share_audio: ShareAudio::All,
            share_quality: ShareQuality::default(),
            call_members_hidden: false,
            dock_right: 16.0,
            dock_bottom: 16.0,
            last_room: None,
            shortcuts: ShortcutPreferences::default(),
            presence: BTreeMap::new(),
            user_volumes: BTreeMap::new(),
            card: None,
            panel_width: None,
            panel_friends: false,
        }
    }
}

impl Preferences {
    fn parse_noise_mode(value: &str) -> Option<NoiseMode> {
        match value {
            "off" => Some(NoiseMode::Off),
            "standard" => Some(NoiseMode::Standard),
            "rnnoise" => Some(NoiseMode::Rnnoise),
            _ => None,
        }
    }

    pub fn noise_mode(&self) -> NoiseMode {
        Self::parse_noise_mode(&self.noise_mode).unwrap_or(NoiseMode::Rnnoise)
    }

    pub fn validate(&self) -> Result<(), String> {
        if Self::parse_noise_mode(&self.noise_mode).is_none() {
            return Err("Modo de ruído inválido.".into());
        }
        if !["contain", "fill"].contains(&self.screen_fit.as_str()) {
            return Err("Enquadramento de transmissão inválido.".into());
        }
        if self.volume > 200 || self.mic_volume > 200 {
            return Err("Volume inválido.".into());
        }
        if !self.dock_right.is_finite()
            || self.dock_right < 0.0
            || !self.dock_bottom.is_finite()
            || self.dock_bottom < 0.0
        {
            return Err("Posição do mini player inválida.".into());
        }
        validate_shortcut(&self.shortcuts.microphone)?;
        validate_shortcut(&self.shortcuts.deafen)?;
        for (user, pref) in &self.user_volumes {
            if !chat::user_valid(user) || pref.volume > 200 {
                return Err("Preferência de áudio de usuário inválida.".into());
            }
        }
        Ok(())
    }

    pub fn presence_for(&self, user: &str) -> MatrixPresence {
        match self.presence.get(user).map(String::as_str) {
            Some("online") => MatrixPresence::Online,
            Some("unavailable" | "idle") => MatrixPresence::Idle,
            Some("dnd") => MatrixPresence::Dnd,
            Some("offline" | "invisible") => MatrixPresence::Offline,
            _ => MatrixPresence::Online,
        }
    }
}

impl DesktopServices {
    pub fn matrix_sync_once(
        &self,
        since: Option<String>,
        timeout_ms: u64,
        filter_id: Option<String>,
        presence: MatrixPresence,
    ) -> Result<SyncResult, SyncError> {
        let rt = runtime().map_err(SyncError::Server)?;
        rt.block_on(sync_once(since.as_deref(), timeout_ms, filter_id, presence))
    }

    pub fn matrix_room_state(&self, room_id: &str) -> Result<RoomStateSummary, String> {
        runtime()?.block_on(room_state_summary(room_id))
    }

    pub fn matrix_community_rooms(&self) -> Result<Vec<RoomInfo>, String> {
        runtime()?.block_on(fetch_community_rooms())
    }

    pub fn matrix_rtc_identity(&self) -> Result<RtcIdentity, String> {
        runtime()?.block_on(current_identity())
    }

    pub fn matrix_clear_call_membership_state_key(
        &self,
        room_id: &str,
        state_key: &str,
    ) -> Result<(), String> {
        runtime()?.block_on(clear_call_membership_state_key(room_id, state_key))
    }

    pub fn matrix_room_history(
        &self,
        room_id: &str,
        from: Option<String>,
        limit: usize,
    ) -> Result<HistoryPage, String> {
        runtime()?.block_on(room_history(room_id, from.as_deref(), limit))
    }

    pub fn matrix_send_message(
        &self,
        room_id: &str,
        text: &str,
        reply_to: Option<String>,
        emote: bool,
        room_encrypted: bool,
    ) -> Result<String, String> {
        runtime()?.block_on(send_message(
            room_id,
            text,
            reply_to.as_deref(),
            emote,
            room_encrypted,
        ))
    }

    pub fn matrix_edit_message(
        &self,
        room_id: &str,
        target_event_id: &str,
        text: &str,
        room_encrypted: bool,
    ) -> Result<String, String> {
        runtime()?.block_on(edit_message(
            room_id,
            target_event_id,
            text,
            room_encrypted,
        ))
    }

    pub fn matrix_redact_event(
        &self,
        room_id: &str,
        target_event_id: &str,
        reason: Option<String>,
    ) -> Result<(), String> {
        runtime()?.block_on(redact_event(room_id, target_event_id, reason.as_deref()))
    }

    pub fn matrix_react(
        &self,
        room_id: &str,
        target_event_id: &str,
        key: &str,
    ) -> Result<String, String> {
        runtime()?.block_on(react_to_message(room_id, target_event_id, key))
    }

    pub fn matrix_upload_file(
        &self,
        room_id: &str,
        filename: &str,
        mime: &str,
        bytes: Vec<u8>,
        room_encrypted: bool,
    ) -> Result<String, String> {
        runtime()?.block_on(upload_file_message(
            room_id,
            filename,
            mime,
            bytes,
            room_encrypted,
        ))
    }

    pub fn matrix_fetch_media(
        &self,
        mxc: &str,
        thumbnail: Option<(u32, u32)>,
        max_bytes: usize,
    ) -> Result<Option<(String, Vec<u8>)>, String> {
        runtime()?.block_on(fetch_media(mxc, thumbnail, max_bytes))
    }

    fn avatars_folder(&self) -> std::path::PathBuf {
        peligames_core::paths::layout::join(self.root(), "cache/community/avatars")
    }

    /// The picture of `user` that is kept in this computer.
    pub fn matrix_kept_avatar(&self, user: &str) -> Option<Vec<u8>> {
        chat::kept_avatar(&self.avatars_folder(), user)
    }

    pub fn matrix_refresh_avatar(&self, user: &str) -> Result<chat::AvatarNews, String> {
        runtime()?.block_on(chat::refresh_avatar(&self.avatars_folder(), user))
    }

    pub(crate) fn forget_matrix_avatars(&self) {
        if let Err(error) = chat::forget_avatars(&self.avatars_folder()) {
            self.log_launcher("ERROR", &format!("Fotos da comunidade não removidas: {error}"));
        }
    }

    pub fn matrix_gif_media(&self, url: &str) -> Result<Option<GifMedia>, String> {
        runtime()?.block_on(gif_media(url))
    }

    pub fn matrix_set_profile_name(&self, name: &str) -> Result<(), String> {
        runtime()?.block_on(set_profile_name(name))
    }

    pub fn matrix_set_profile_avatar(&self, bytes: Vec<u8>, mime: &str) -> Result<String, String> {
        runtime()?.block_on(set_profile_avatar(bytes, mime))
    }

    pub fn matrix_set_user_blocked(
        &self,
        user: &str,
        blocked: bool,
        current_ignored: &[String],
    ) -> Result<(), String> {
        runtime()?.block_on(set_user_blocked(user, blocked, current_ignored))
    }

    pub fn matrix_send_typing(&self, room_id: &str, typing: bool) -> Result<(), String> {
        runtime()?.block_on(send_typing(room_id, typing))
    }

    pub fn matrix_send_read_receipt(&self, room_id: &str, event_id: &str) -> Result<(), String> {
        runtime()?.block_on(send_read_receipt(room_id, event_id))
    }

    pub fn matrix_join_room(&self, room_id: &str) -> Result<(), String> {
        runtime()?.block_on(join_room(room_id))
    }

    pub fn matrix_moderate_user(
        &self,
        room_id: &str,
        user: &str,
        ban: bool,
        reason: Option<String>,
    ) -> Result<(), String> {
        runtime()?.block_on(moderate_user(room_id, user, ban, reason.as_deref()))
    }

    pub fn matrix_report_event(
        &self,
        room_id: &str,
        event_id: &str,
        reason: &str,
    ) -> Result<(), String> {
        runtime()?.block_on(report_event(room_id, event_id, reason))
    }

    pub fn matrix_joined_members(&self, room_id: &str) -> Result<HashMap<String, String>, String> {
        runtime()?.block_on(joined_members(room_id))
    }

    pub fn matrix_fetch_profile_name(&self, user: &str) -> Result<Option<String>, String> {
        runtime()?.block_on(fetch_profile_name(user))
    }

    pub fn matrix_create_channel(&self, name: &str, kind: ChannelKind) -> Result<String, String> {
        runtime()?.block_on(create_channel(name, kind))
    }

    pub fn matrix_delete_channel(&self, room_id: &str) -> Result<(), String> {
        runtime()?.block_on(delete_channel(room_id))
    }

    pub fn matrix_set_game_activity(
        &self,
        game_name: Option<String>,
        presence: MatrixPresence,
    ) -> Result<(), String> {
        runtime()?.block_on(set_game_activity(game_name.as_deref(), presence))
    }

    pub fn matrix_member_card(&self, user: &str) -> Result<Option<chat::MemberCard>, String> {
        runtime()?.block_on(chat::fetch_member_card(user))
    }

    pub fn matrix_publish_member_card(&self, style: chat::CardStyle) -> Result<bool, String> {
        runtime()?.block_on(chat::publish_member_card(style))
    }

    pub fn matrix_premium_access(&self) -> Result<PremiumAccess, String> {
        runtime()?.block_on(premium_access())
    }

    pub fn matrix_get_channel_settings(&self, room_id: &str) -> Result<ChannelSettings, String> {
        runtime()?.block_on(get_channel_settings(room_id))
    }

    pub fn matrix_update_channel_settings(
        &self,
        room_id: &str,
        change: ChannelChange,
    ) -> Result<ChannelSettings, String> {
        runtime()?.block_on(update_channel_settings(room_id, change))
    }

    pub fn matrix_invite_to_channel(&self, room_id: &str, user: &str) -> Result<(), String> {
        runtime()?.block_on(invite_to_channel(room_id, user))
    }

    pub fn matrix_audio_devices(&self) -> AudioDevices {
        match runtime() {
            Ok(rt) => rt.block_on(audio_devices()),
            Err(_) => AudioDevices::default(),
        }
    }

    pub fn matrix_audio_route(
        &self,
        input: Option<String>,
        output: Option<String>,
    ) -> Result<(), String> {
        runtime()?.block_on(audio_route(input, output))
    }

    pub fn matrix_screen_audio_apps(&self) -> Vec<AudioApp> {
        match runtime() {
            Ok(rt) => rt.block_on(screen_audio_apps()),
            Err(_) => Vec::new(),
        }
    }

    pub fn matrix_screen_audio_available(&self) -> bool {
        screen_audio_available()
    }

    pub fn matrix_start_mic_test(
        &self,
        mode: NoiseMode,
        mic_volume: u32,
        agc: bool,
    ) -> Result<(Arc<AtomicBool>, mpsc::Receiver<VoiceMeter>), String> {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_bg = stop.clone();
        let (tx, rx) = mpsc::channel();
        let sink = Arc::new(move |meter: VoiceMeter| {
            let _ = tx.send(meter);
        });
        let handle = runtime()?.handle().clone();
        std::thread::spawn(move || {
            let _ = handle.block_on(run_mic_test(mode, mic_volume, agc, stop_bg, sink));
        });
        Ok((stop, rx))
    }

    pub fn matrix_prepare_call(&self, room_id: &str) -> Result<(), String> {
        runtime()?.block_on(prepare_credentials(room_id))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn matrix_start_call(
        &self,
        room_id: String,
        call_id: String,
        mode: NoiseMode,
        muted: bool,
        volume: u32,
        mic_volume: u32,
        agc: bool,
        encrypted: bool,
        input: Option<String>,
        output: Option<String>,
    ) -> Result<(String, mpsc::Receiver<CallEvent>, mpsc::Receiver<VoiceMeter>), String> {
        let rt = runtime()?;
        let _ = rt.block_on(audio_route(input, output));
        let (ev_tx, ev_rx) = mpsc::channel();
        let (meter_tx, meter_rx) = mpsc::channel();
        let on_event = Arc::new(move |event: CallEvent| {
            let _ = ev_tx.send(event);
        });
        let on_meter = Arc::new(move |meter: VoiceMeter| {
            let _ = meter_tx.send(meter);
        });
        let identity = rt.block_on(start_room_call(
            room_id,
            mode,
            muted,
            volume,
            mic_volume,
            agc,
            Vec::new(),
            call_id,
            encrypted,
            on_event,
            Some(on_meter),
        ))?;
        Ok((identity, ev_rx, meter_rx))
    }

    pub fn matrix_stop_call(&self) -> Result<(), String> {
        runtime()?.block_on(stop_call());
        Ok(())
    }

    pub fn matrix_stop_call_blocking(&self) {
        stop_call_blocking();
    }

    pub fn matrix_update_call_controls(
        &self,
        muted: bool,
        volume: u32,
        noise: Option<NoiseMode>,
        mic_volume: Option<u32>,
        agc: Option<bool>,
    ) -> Result<(), String> {
        update_controls(muted, volume, noise, mic_volume, agc)
    }

    pub fn matrix_set_user_volume(&self, user: &str, volume: u32) -> Result<(), String> {
        set_user_volume(user, volume)
    }

    pub fn matrix_set_screen_share(
        &self,
        on: bool,
        audio: Option<ShareAudio>,
        quality: Option<ShareQuality>,
    ) -> Result<(), String> {
        set_screen_share(on, audio, quality)
    }

    pub fn matrix_watch_screen(&self, identity: Option<String>) -> Result<(), String> {
        watch_screen(identity)
    }

    pub fn matrix_stage_slot(&self) -> &'static StageSlot {
        stage()
    }

    pub fn matrix_configure_shortcuts(
        &self,
        prefs: ShortcutPreferences,
    ) -> Result<(HashMap<String, String>, mpsc::Receiver<ShortcutEvent>), String> {
        let (tx, rx) = mpsc::channel();
        let sink = Arc::new(move |ev: ShortcutEvent| {
            let _ = tx.send(ev);
        });
        let active = runtime()?.block_on(configure_voice_shortcuts(prefs, sink))?;
        Ok((active, rx))
    }

    pub fn matrix_stop_shortcuts(&self) {
        if let Ok(rt) = runtime() {
            rt.block_on(stop_shortcuts());
        }
    }

    pub fn matrix_fetch_external_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        runtime()?.block_on(fetch_external_media_bytes(url))
    }
}

pub fn new_call_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("pg{nanos:x}{n:x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_preferences_validate_bounds_and_shortcuts() {
        let mut prefs = Preferences::default();
        assert!(prefs.validate().is_ok());

        prefs.volume = 201;
        assert!(prefs.validate().is_err());

        prefs.volume = 100;
        prefs.noise_mode = "invalid".into();
        assert!(prefs.validate().is_err());

        prefs.noise_mode = "standard".into();
        prefs.screen_fit = "fill".into();
        assert!(prefs.validate().is_ok());

        prefs.shortcuts.microphone = "CTRL+M".into();
        assert!(prefs.validate().is_ok());

        prefs.shortcuts.microphone = "M".into();
        assert!(prefs.validate().is_err());
    }

    #[test]
    fn presence_choice_is_kept_per_account() {
        let mut prefs = Preferences::default();
        for (saved, expected) in [
            ("online", MatrixPresence::Online),
            ("unavailable", MatrixPresence::Idle),
            ("idle", MatrixPresence::Idle),
            ("dnd", MatrixPresence::Dnd),
            ("offline", MatrixPresence::Offline),
            ("invisible", MatrixPresence::Offline),
        ] {
            prefs.presence.insert("@one:test".into(), saved.into());
            assert_eq!(prefs.presence_for("@one:test"), expected, "{saved}");
            assert_eq!(prefs.presence_for("@two:test"), MatrixPresence::Online);
        }
    }
}
