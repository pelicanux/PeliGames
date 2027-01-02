//! Settings domain state: profile/avatar updates, audio device discovery, mic test meter, and global shortcuts.
use crate::{screens::community::call::state::VoicePhase, state::Shell, widgets::input::TextInput};
use gpui::*;
use peligames_desktop::matrix::{AudioDevices, ShortcutEvent, VoiceMeter};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Profile,
    Look,
    Voice,
    Screen,
    Shortcuts,
    Blocked,
    Account,
}

pub struct SettingsModalState {
    pub tab: SettingsTab,
    pub name_input: Entity<TextInput>,
    pub saving_name: bool,
    pub saving_avatar: bool,
    pub unblocking: Option<String>,
    pub audio_devices: AudioDevices,
    pub loading_devices: bool,
    pub testing_mic: bool,
    pub mic_test_stop: Option<Arc<AtomicBool>>,
    pub mic_meter: VoiceMeter,
    pub recording_shortcut: Option<&'static str>, // "microphone" | "deafen"
    pub shortcut_error: Option<String>,
    pub shortcut_status: Option<String>,
    pub applying_shortcuts: bool,
    pub notice: Option<String>,
    pub scroll: crate::widgets::scrollbar::ScrollbarState,
}

pub struct SettingsState {
    pub settings_modal: Option<SettingsModalState>,
    pub address_copied: crate::widgets::copied::Copied,
    pub devices_task: Option<Task<()>>,
    pub mic_meter_task: Option<Task<()>>,
    pub profile_task: Option<Task<()>>,
    pub avatar_task: Option<Task<()>>,
    pub shortcuts_poll_task: Option<Task<()>>,
}

impl SettingsState {
    pub fn new() -> Self {
        Self {
            settings_modal: None,
            address_copied: Default::default(),
            devices_task: None,
            mic_meter_task: None,
            profile_task: None,
            avatar_task: None,
            shortcuts_poll_task: None,
        }
    }

    pub fn close_modal(&mut self) {
        if let Some(m) = self.settings_modal.take()
            && let Some(stop) = m.mic_test_stop
        {
            stop.store(true, Ordering::Release);
        }
        self.mic_meter_task = None;
        self.devices_task = None;
    }

    pub fn reset(&mut self) {
        self.close_modal();
        self.profile_task = None;
        self.avatar_task = None;
        self.shortcuts_poll_task = None;
    }
}

impl Shell {
    pub fn open_matrix_settings(&mut self, cx: &mut Context<Self>) {
        let name = self
            .community
            .session
            .user_id
            .as_deref()
            .map(|me| self.community.session.display_name(me))
            .unwrap_or_default();
        let scale = self.preferences.scale * super::super::crt::letters();
        let name_input = cx.new(|cx| {
            let mut input = TextInput::new("", cx);
            input.compact_chrome = true;
            input.compact_font_family = super::super::crt::lettering().into();
            input.compact_font_size = 15.0 * scale;
            input.set_max_len(Some(64));
            input.set_content(name, cx);
            input
        });
        self.community.settings.settings_modal = Some(SettingsModalState {
            tab: SettingsTab::Profile,
            name_input,
            saving_name: false,
            saving_avatar: false,
            unblocking: None,
            audio_devices: Default::default(),
            loading_devices: !cfg!(test),
            testing_mic: false,
            mic_test_stop: None,
            mic_meter: VoiceMeter {
                input: 0.0,
                output: 0.0,
                mode: self.preferences.matrix.noise_mode(),
            },
            recording_shortcut: None,
            shortcut_error: None,
            shortcut_status: None,
            applying_shortcuts: false,
            notice: None,
            scroll: Default::default(),
        });
        if !cfg!(test) {
            let host = self.services.clone();
            self.community.settings.devices_task = Some(cx.spawn(async move |this, cx| {
                let devs = cx
                    .background_executor()
                    .spawn(async move { host.matrix_audio_devices() })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.community.settings.devices_task = None;
                    if let Some(m) = &mut s.community.settings.settings_modal {
                        m.audio_devices = devs;
                        m.loading_devices = false;
                    }
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    pub fn close_matrix_settings(&mut self, cx: &mut Context<Self>) {
        self.community.settings.close_modal();
        cx.notify();
    }

    pub fn toggle_matrix_mic_test(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &mut self.community.settings.settings_modal else {
            return;
        };
        if m.testing_mic {
            m.testing_mic = false;
            if let Some(stop) = m.mic_test_stop.take() {
                stop.store(true, Ordering::Release);
            }
            self.community.settings.mic_meter_task = None;
            cx.notify();
            return;
        }
        if cfg!(test) {
            m.testing_mic = true;
            cx.notify();
            return;
        }
        let noise = self.preferences.matrix.noise_mode();
        let mic_vol = self.preferences.matrix.mic_volume;
        let agc = self.preferences.matrix.agc;
        match self.services.matrix_start_mic_test(noise, mic_vol, agc) {
            Ok((stop, rx)) => {
                m.testing_mic = true;
                m.mic_test_stop = Some(stop.clone());
                self.community.settings.mic_meter_task = Some(cx.spawn(async move |this, cx| {
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_millis(50))
                            .await;
                        let mut latest = None;
                        let mut closed = false;
                        loop {
                            match rx.try_recv() {
                                Ok(v) => latest = Some(v),
                                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                    closed = true;
                                    break;
                                }
                            }
                        }
                        let keep = this
                            .update(cx, |s, cx| {
                                let Some(m) = &mut s.community.settings.settings_modal else {
                                    stop.store(true, Ordering::Release);
                                    return false;
                                };
                                if !m.testing_mic {
                                    return false;
                                }
                                if let Some(v) = latest {
                                    m.mic_meter = v;
                                    cx.notify();
                                }
                                !closed
                            })
                            .unwrap_or(false);
                        if !keep {
                            break;
                        }
                    }
                }));
            }
            Err(e) => {
                m.notice = Some(e);
            }
        }
        cx.notify();
    }

    pub fn save_matrix_profile_name(&mut self, cx: &mut Context<Self>) {
        let Some(m) = &mut self.community.settings.settings_modal else {
            return;
        };
        let new_name = m.name_input.read(cx).content.trim().to_string();
        if new_name.is_empty() || m.saving_name {
            return;
        }
        m.saving_name = true;
        m.notice = None;
        let me = self.community.session.user_id.clone().unwrap_or_default();
        if cfg!(test) {
            if !me.is_empty() {
                self.community.session.names.insert(me, new_name);
            }
            m.saving_name = false;
            m.notice = Some("Nome salvo.".into());
            cx.notify();
            return;
        }
        let host = self.services.clone();
        self.community.settings.profile_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_set_profile_name(&new_name).map(|_| new_name) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.settings.profile_task = None;
                if let Some(m) = &mut s.community.settings.settings_modal {
                    m.saving_name = false;
                    match res {
                        Ok(n) => {
                            if !me.is_empty() {
                                s.community.session.names.insert(me.clone(), n);
                            }
                            m.notice = Some(super::super::crt::words(s.i18n.section("ui-matrix-settings", "name_updated_in_every_room")));
                        }
                        Err(e) => m.notice = Some(e),
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub fn pick_and_save_matrix_avatar(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: true,
            directories: false,
            multiple: false,
            accept_label: None,
            title: Some(
                self.i18n
                    .section("ui-matrix-settings", "change_picture")
                    .into(),
            ),
        });
        let host = self.services.clone();
        self.community.settings.avatar_task = Some(cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                let _ = this.update(cx, |s, _| {
                    s.community.settings.avatar_task = None;
                });
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                let _ = this.update(cx, |s, _| {
                    s.community.settings.avatar_task = None;
                });
                return;
            };
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "webp" => "image/webp",
                "gif" => "image/gif",
                _ => "image/png",
            }
            .to_string();
            let Ok(bytes) = std::fs::read(&path) else {
                let _ = this.update(cx, |s, _| {
                    s.community.settings.avatar_task = None;
                });
                return;
            };
            let _ = this.update(cx, |s, cx| {
                if let Some(m) = &mut s.community.settings.settings_modal {
                    m.saving_avatar = true;
                }
                cx.notify();
            });
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_set_profile_avatar(bytes, &mime) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.settings.avatar_task = None;
                if let Some(m) = &mut s.community.settings.settings_modal {
                    m.saving_avatar = false;
                    match &res {
                        Ok(_) => {
                            if let Some(me) = s.community.session.user_id.clone() {
                                s.community.media.invalidate_user_avatar(&me);
                            }
                            s.ensure_matrix_avatars_and_media(cx);
                        }
                        Err(e) => m.notice = Some(e.clone()),
                    }
                }
                cx.notify();
            });
        }));
    }

    pub fn apply_matrix_shortcuts_background(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let prefs = self.preferences.matrix.shortcuts.clone();
        if prefs.microphone.is_empty() && prefs.deafen.is_empty() {
            self.services.matrix_stop_shortcuts();
            self.community.settings.shortcuts_poll_task = None;
            return;
        }
        let host = self.services.clone();
        self.community.settings.shortcuts_poll_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_configure_shortcuts(prefs) })
                .await;
            let Ok((active, rx)) = res else {
                return;
            };
            let _ = this.update(cx, |s, cx| {
                if let Some(m) = &mut s.community.settings.settings_modal {
                    m.applying_shortcuts = false;
                    if !active.is_empty() {
                        m.shortcut_status = Some(s.i18n.section(
                            "ui-matrix-shortcut-settings",
                            "global_shortcuts_active_including_while_gaming",
                        ));
                    }
                    cx.notify();
                }
            });
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let mut events = Vec::new();
                let mut closed = false;
                loop {
                    match rx.try_recv() {
                        Ok(ev) => events.push(ev),
                        Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                            closed = true;
                            break;
                        }
                    }
                }
                if !events.is_empty() {
                    let ok = this
                        .update(cx, |s, cx| {
                            for ev in events {
                                if let ShortcutEvent::Activated(id) = ev
                                    && s.community.call.voice_phase != VoicePhase::Idle
                                {
                                    if id == "microphone" {
                                        s.toggle_matrix_mic(cx);
                                    } else if id == "deafen" {
                                        s.toggle_matrix_deafen(cx);
                                    }
                                }
                            }
                        })
                        .is_ok();
                    if !ok {
                        break;
                    }
                }
                if closed {
                    break;
                }
            }
        }));
    }
}
