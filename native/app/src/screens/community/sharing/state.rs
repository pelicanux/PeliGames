//! Screen sharing domain state, floating stream dock drag/bounds, fullscreen stage, and video frame polling.
use crate::{navigation::Route, screens::community::{call::state::VoicePhase, media::user_of_identity}, state::Shell};
use gpui::*;
use peligames_desktop::{
    matrix::{AudioApp, ShareAudio, ShareQuality},
    preferences::Preferences,
};
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

/// How soon a new frame of a shared screen is noticed.
const FRAME_CHECK: Duration = Duration::from_millis(8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ScreenSharePhase {
    #[default]
    Off,
    Choosing,
    Live,
}

#[derive(Clone, Debug)]
pub struct DockDrag {
    pub start_mouse_x: f32,
    pub start_mouse_y: f32,
    pub start_right: f32,
    pub start_bottom: f32,
}

pub struct SharingState {
    pub shares: Vec<String>,
    pub watching: Option<String>,
    pub screen_share: ScreenSharePhase,
    pub share_audio: ShareAudio,
    pub share_quality: ShareQuality,
    pub call_fullscreen: bool,
    pub call_controls_hover: bool,
    pub call_controls_last_wake: Instant,
    pub stage_image: Option<Arc<RenderImage>>,
    pub stage_gen: u64,
    /// Waits for the next frame, to draw the window only when there is one.
    stage_wait: Option<Task<()>>,
    pub audio_apps: Vec<AudioApp>,
    pub audio_apps_loading: bool,
    pub share_popover_open: bool,
    pub dock_share_popover_open: bool,
    pub dock_drag: Option<DockDrag>,
    pub dock_bounds: Rc<Cell<Bounds<Pixels>>>,
    pub video_viewport_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub apps_task: Option<Task<()>>,
}

impl SharingState {
    pub fn new(prefs: &Preferences) -> Self {
        Self {
            shares: Vec::new(),
            watching: None,
            screen_share: ScreenSharePhase::Off,
            share_audio: prefs.matrix.share_audio.clone(),
            share_quality: prefs.matrix.share_quality,
            call_fullscreen: false,
            call_controls_hover: false,
            call_controls_last_wake: Instant::now(),
            stage_image: None,
            stage_gen: 0,
            stage_wait: None,
            audio_apps: Vec::new(),
            audio_apps_loading: false,
            share_popover_open: false,
            dock_share_popover_open: false,
            dock_drag: None,
            dock_bounds: Default::default(),
            video_viewport_bounds: Default::default(),
            apps_task: None,
        }
    }

    pub fn dock_visible(
        &self,
        current_route: Route,
        voice_phase: VoicePhase,
        in_selected_call: bool,
        call_chat: bool,
    ) -> bool {
        if self.watching.is_none() {
            return false;
        }
        if !matches!(
            voice_phase,
            VoicePhase::Connected | VoicePhase::Reconnecting
        ) {
            return false;
        }
        let stage_shown = current_route == Route::Community && in_selected_call && !call_chat;
        !stage_shown
    }

    pub fn close_share_popovers(&mut self) -> bool {
        let was_open = self.share_popover_open || self.dock_share_popover_open;
        self.share_popover_open = false;
        self.dock_share_popover_open = false;
        was_open
    }

    pub fn clear_call_state(&mut self, retired_images: &mut Vec<Arc<RenderImage>>) {
        self.shares.clear();
        self.stage_wait = None;
        self.watching = None;
        self.screen_share = ScreenSharePhase::Off;
        self.call_fullscreen = false;
        self.close_share_popovers();
        if let Some(old) = self.stage_image.take() {
            retired_images.push(old);
        }
    }

    pub fn reset(&mut self, retired_images: &mut Vec<Arc<RenderImage>>) {
        self.apps_task = None;
        self.audio_apps.clear();
        self.audio_apps_loading = false;
        self.dock_drag = None;
        self.clear_call_state(retired_images);
    }
}

impl Shell {
    pub fn refresh_matrix_audio_apps(&mut self, cx: &mut Context<Self>) {
        if self.community.sharing.audio_apps_loading || cfg!(test) {
            return;
        }
        self.community.sharing.audio_apps_loading = true;
        let host = self.services.clone();
        cx.notify();
        self.community.sharing.apps_task = Some(cx.spawn(async move |this, cx| {
            let apps = cx
                .background_executor()
                .spawn(async move { host.matrix_screen_audio_apps() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.sharing.apps_task = None;
                s.community.sharing.audio_apps = apps;
                s.community.sharing.audio_apps_loading = false;
                cx.notify();
            });
        }));
    }

    pub fn start_or_stop_matrix_screen_share(&mut self, cx: &mut Context<Self>) {
        self.community.sharing.close_share_popovers();
        let stopping = self.community.sharing.screen_share != ScreenSharePhase::Off;
        if stopping {
            self.community.sharing.screen_share = ScreenSharePhase::Off;
            if self.community.sharing.watching.as_deref() == Some("local") {
                self.watch_matrix_screen(None, cx);
            }
            if !cfg!(test) {
                let _ = self.services.matrix_set_screen_share(false, None, None);
            }
        } else {
            self.community.sharing.screen_share = ScreenSharePhase::Choosing;
            let mut next = self.preferences.clone();
            next.matrix.share_audio = self.community.sharing.share_audio.clone();
            next.matrix.share_quality = self.community.sharing.share_quality;
            let _ = self.services.save_preferences(&next);
            self.preferences = next;
            if !cfg!(test) {
                if let Err(e) = self.services.matrix_set_screen_share(
                    true,
                    Some(self.community.sharing.share_audio.clone()),
                    Some(self.community.sharing.share_quality),
                ) {
                    self.community.sharing.screen_share = ScreenSharePhase::Off;
                    self.message = Some(e);
                }
            } else {
                self.community.sharing.screen_share = ScreenSharePhase::Live;
                self.community.sharing.watching = Some("local".into());
            }
        }
        cx.notify();
    }

    /// The screen that `user` shares in the call of this account.
    pub fn screen_shared_by(&self, user: &str) -> Option<String> {
        let sharing = &self.community.sharing;
        let own = self.community.session.user_id.as_deref() == Some(user);
        if own && sharing.screen_share == ScreenSharePhase::Live {
            return Some("local".into());
        }
        sharing.shares.iter().find(|share| user_of_identity(share) == user).cloned()
    }

    pub fn watch_matrix_screen(&mut self, identity: Option<String>, cx: &mut Context<Self>) {
        self.community.sharing.watching = identity.clone();
        if identity.is_none() {
            self.community.sharing.call_fullscreen = false;
            if let Some(old) = self.community.sharing.stage_image.take() {
                self.retired_images.push(old);
            }
        }
        if !cfg!(test) {
            let _ = self.services.matrix_watch_screen(identity);
        }
        cx.notify();
    }

    pub fn poll_matrix_stage_frame(&mut self, in_dock: bool, cx: &mut Context<Self>) {
        if self.community.sharing.watching.is_none() {
            self.community.sharing.stage_wait = None;
            if let Some(old) = self.community.sharing.stage_image.take() {
                self.retired_images.push(old);
            }
            return;
        }
        let slot = self.services.matrix_stage_slot();
        let (w, h) = if in_dock {
            (640, 360)
        } else if self.community.sharing.call_fullscreen {
            (1920, 1080)
        } else {
            (1280, 720)
        };
        slot.set_target_size(w, h);
        let (cleared, frame) = slot.take_if_newer(self.community.sharing.stage_gen);
        if let Some(frame) = frame {
            self.community.sharing.stage_gen = frame.generation;
            if let Some(img) = image::RgbaImage::from_raw(frame.width, frame.height, frame.bgra) {
                let rendered = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
                    img
                )]));
                if let Some(old) = self.community.sharing.stage_image.replace(rendered) {
                    self.retired_images.push(old);
                }
            }
        } else if cleared {
            self.community.sharing.stage_gen = slot.generation();
            if let Some(old) = self.community.sharing.stage_image.take() {
                self.retired_images.push(old);
            }
        }
        if matches!(
            self.community.call.voice_phase,
            VoicePhase::Connected | VoicePhase::Reconnecting
        ) && self.community.sharing.stage_wait.is_none()
        {
            let seen = self.community.sharing.stage_gen;
            self.community.sharing.stage_wait = Some(cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(FRAME_CHECK).await;
                    if slot.generation() != seen {
                        break;
                    }
                }
                let _ = this.update(cx, |shell, cx| {
                    shell.community.sharing.stage_wait = None;
                    cx.notify();
                });
            }));
        }
    }
}
