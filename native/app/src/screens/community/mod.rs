//! Matrix community coordinator and CRT frame composition across domain modules.
//!
//! Each sub-domain (`session`, `channels`, `chat`, `call`, `sharing`, `settings`, `media`)
//! owns its own state and async `Task<()>` handles. `CommunityState` coordinates navigation,
//! sync distribution, escape handling, and full session/shutdown cleanup.
pub mod call;
pub mod album;
mod card_editor;
mod cartridges;
pub mod cards;
pub mod channels;
pub mod chat;
pub mod crt;
pub mod direct;
pub mod friends;
pub mod gallery;
#[cfg(all(test, feature = "ui-tests"))]
pub(crate) mod made_up;
pub mod media;
pub mod moving;
pub mod session;
pub mod settings;
pub mod sharing;
pub mod skin;
pub mod temporary;

use self::{
    call::CallState, cards::CardsState, channels::ChannelsState, chat::ChatState, crt::*, direct::DirectState, friends::FriendsState,
    gallery::GalleryState, media::MediaState, session::SessionState, settings::SettingsState,
    sharing::SharingState, temporary::TemporaryState,
};
use crate::{
    i18n::Translations,
    navigation::Route,
    state::Shell,
    widgets::{icons::icon_colored, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::{connections::Service, matrix::SyncResult, preferences::Preferences};
use std::{sync::Arc, time::Instant};

pub struct CommunityState {
    pub session: SessionState,
    pub channels: ChannelsState,
    pub chat: ChatState,
    pub call: CallState,
    pub sharing: SharingState,
    pub settings: SettingsState,
    pub media: MediaState,
    pub friends: FriendsState,
    pub temporary: TemporaryState,
    pub direct: DirectState,
    pub gallery: GalleryState,
    pub cards: CardsState,
    pub crt_focus: FocusHandle,
    pub overlay_focus: FocusHandle,
    pub power_on_started: Instant,
    pub power_on_played: bool,
}

impl CommunityState {
    pub fn new(cx: &mut App, prefs: &Preferences, i18n: &Translations) -> Self {
        skin::wear(prefs.matrix.launcher_theme, cx);
        Self {
            session: SessionState::new(),
            channels: ChannelsState::new(cx, prefs),
            chat: ChatState::new(cx, prefs, i18n),
            call: CallState::new(),
            sharing: SharingState::new(prefs),
            settings: SettingsState::new(),
            media: MediaState::new(),
            friends: FriendsState::default(),
            temporary: TemporaryState::default(),
            direct: DirectState::default(),
            gallery: GalleryState::default(),
            cards: CardsState::default(),
            crt_focus: cx.focus_handle(),
            overlay_focus: cx.focus_handle(),
            power_on_started: Instant::now(),
            power_on_played: false,
        }
    }

    /// The name of a person, or the beginning of the account when it has none.
    pub fn short_name(&self, user: &str) -> String {
        let name = self.display_name(user);
        match name.strip_prefix('@') {
            Some(account) if name == user => {
                account.split(':').next().unwrap_or(account).to_owned()
            }
            _ => name,
        }
    }

    pub fn trigger_power_on(&mut self) {
        if !self.power_on_played {
            self.power_on_started = Instant::now();
            self.power_on_played = true;
        }
    }

    pub fn display_name(&self, user: &str) -> String {
        self.session.display_name(user)
    }

    pub fn can_create_channels(&self) -> bool {
        self.channels
            .can_create_channels(self.session.user_id.as_deref())
    }

    pub fn can_edit_channel(&self, room_id: &str) -> bool {
        self.channels
            .can_edit_channel(self.session.user_id.as_deref(), room_id)
    }

    pub fn select_room(&mut self, room_id: &str) {
        self.channels.select_room(room_id);
        self.call.call_chat = false;
        self.chat.clear_interaction();
    }

    pub fn in_selected_call(&self) -> bool {
        self.call.in_selected_call(&self.channels.selected_room)
    }

    pub fn dock_visible(&self, current_route: Route) -> bool {
        self.sharing.dock_visible(
            current_route,
            self.call.voice_phase,
            self.in_selected_call(),
            self.call.call_chat,
        )
    }

    /// Merges one `/sync` response across `session` and `channels`, returning new mention notifications.
    pub fn apply_sync_result(
        &mut self,
        sync: SyncResult,
    ) -> Vec<(String, String, String, String, String)> {
        let initial = self.session.sync_since.is_none();
        let me = sync.me.clone();
        self.friends.apply(sync.friends);
        self.temporary.apply(sync.temporary);
        self.session.apply_sync_metadata(
            &sync.me,
            sync.next_batch,
            sync.filter_id,
            sync.ignored_users,
            sync.presence,
        );
        let (mentions, appended_selected) = self.channels.apply_rooms_sync(
            initial,
            &me,
            sync.left_rooms,
            sync.joined,
            &mut self.session.names,
            &self.session.ignored,
            &mut self.session.notified_events,
        );
        if appended_selected {
            self.chat.scroll_to_bottom = true;
        }
        mentions
    }

    /// Cancels all in-flight async domain tasks and clears Matrix state on logout.
    pub fn reset_session(&mut self, retired_images: &mut Vec<Arc<RenderImage>>) {
        self.session.reset();
        self.channels.reset();
        self.chat.reset();
        self.call.reset(true);
        self.sharing.reset(retired_images);
        self.settings.reset();
        self.media.reset(retired_images);
        self.friends = FriendsState::default();
        self.temporary = TemporaryState::default();
        self.direct = DirectState::default();
        self.gallery = GalleryState::default();
        self.cards = CardsState::default();
    }

    /// Full shutdown cleanup including cancelling any in-flight call leave task.
    pub fn shutdown(&mut self, retired_images: &mut Vec<Arc<RenderImage>>) {
        self.reset_session(retired_images);
        self.call.call_leave_task = None;
    }

    pub fn close_active_popover_on_escape(&mut self) -> bool {
        self.channels.delete_channel_confirm.take().is_some()
            || self.channels.create_channel_kind.take().is_some()
            || std::mem::take(&mut self.channels.naming_temporary)
            || self.chat.pending_action.take().is_some()
            || self.channels.channel_menu.take().is_some()
            || self.chat.message_menu.take().is_some()
            || self.session.user_menu.take().is_some()
            || self.chat.reacting_event.take().is_some()
            || self.chat.editing.take().is_some()
            || self.chat.reply_to.take().is_some()
            || std::mem::take(&mut self.chat.emoji_open)
            || self.sharing.close_share_popovers()
            || std::mem::take(&mut self.call.noise_menu_open)
            || std::mem::take(&mut self.session.presence_menu_open)
    }
}

impl Drop for CommunityState {
    fn drop(&mut self) {
        let mut retired = Vec::new();
        self.shutdown(&mut retired);
    }
}

impl Shell {
    pub fn community_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.community.trigger_power_on();
        let scale = self.preferences.scale * letters();
        let accent = palette(cx).accent;
        let connected = self.community.session.user_id.is_some()
            || self.connections.cards[Service::Matrix.index()].connected;
        self.community.sharing.video_viewport_bounds.set(None);

        let power_elapsed = if self.preferences.reduce_motion || !is_terminal() {
            None
        } else {
            let elapsed = self.community.power_on_started.elapsed().as_secs_f32();
            if elapsed < crt::POWER_ON_SECS + 0.02 && !cfg!(test) {
                window.request_animation_frame();
            }
            Some(elapsed)
        };

        let main_body = if !connected {
            self.matrix_welcome_view(cx)
        } else {
            let right_pane = if self.community.in_selected_call() && !self.community.call.call_chat
            {
                self.matrix_call_stage_view(cx)
            } else {
                self.matrix_chat_view(window, cx)
            };
            div()
                .size_full()
                .flex()
                .overflow_hidden()
                .child(self.matrix_channels_sidebar(cx))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.0))
                        .h_full()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(right_pane),
                )
                .into_any_element()
        };

        let modal_or_fullscreen = (self.community.sharing.call_fullscreen
            && self.community.sharing.watching.is_some())
            || self.community.settings.settings_modal.is_some()
            || self.community.channels.channel_settings_modal.is_some();
        if modal_or_fullscreen {
            if !self.community.overlay_focus.contains_focused(window, cx) {
                self.community.overlay_focus.focus(window);
            }
        } else if window.focused(cx).is_none() {
            self.community.crt_focus.focus(window);
        }

        let crt_screen = div()
            .id("matrix-crt-screen")
            .track_focus(&self.community.crt_focus)
            .debug_selector(|| "matrix-crt-screen".into())
            .flex_1()
            .min_h(px(0.0))
            .relative()
            .when(is_terminal(), |screen| {
                screen.mx(px(CASING.0)).my(px(CASING.1)).rounded(px(24.0))
            })
            .overflow_hidden()
            .font_family(lettering())
            .flex()
            .flex_col()
            .child(self.matrix_status_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .flex()
                    .overflow_hidden()
                    .child(main_body),
            )
            .child(
                div()
                    .h(px(24.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.0))
                    .font_family(code_lettering())
                    .text_size(px(13.5 * scale))
                    .child(
                        icon_colored("matrix", ink(CRT_MINT))
                            .w(px(15.0 * scale))
                            .h(px(15.0 * scale))
                            .flex_shrink_0(),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ink(CRT_MINT))
                            .child("Matrix"),
                    )
                    .child(div().text_color(ink(CRT_FOOTER_TEXT)).child(words("// Pelicanux".into()))),
            )
            .children(self.matrix_settings_modal(cx))
            .children(self.matrix_channel_settings_modal(cx))
            .children(self.matrix_popovers(cx));

        let fullscreen_video =
            self.community.sharing.call_fullscreen && self.community.sharing.watching.is_some();
        let fullscreen_layer = fullscreen_video.then(|| self.matrix_call_fullscreen_overlay(cx));
        let exclude_scanlines = self.community.sharing.video_viewport_bounds.clone();

        div()
            .size_full()
            .p(px(6.0))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_1()
                    .min_h(px(0.0))
                    .relative()
                    .rounded(px(12.0))
                    .overflow_hidden()
                    .bg(ink(if is_terminal() { 0x0c1118 } else { CRT_FRAME_BG }))
                    .border_1()
                    .border_color(ink_a(if is_terminal() { 0x28354699 } else { 0x24473bff }))
                    .flex()
                    .flex_col()
                    .when(is_terminal(), |frame| {
                        frame.child(
                            div().absolute().inset_0().child(crt_moldura_backdrop(accent)),
                        )
                    })
                    .child(crt_screen)
                    .when_some(crt_power_on_overlay(power_elapsed), |d, overlay| {
                        d.child(div().absolute().inset_0().child(overlay))
                    })
                    .children(fullscreen_layer)
                    // Solid moldura corner mask + bezel outline + scanline pass without pointer hitboxes.
                    .when(is_terminal(), |frame| {
                        frame.child(div().absolute().inset_0().child(crt_bezel_overlay(
                            accent,
                            !fullscreen_video,
                            exclude_scanlines,
                        )))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn anchor_contains(&self, key: &str, position: Point<Pixels>) -> bool {
        self.hints
            .anchors
            .borrow()
            .get(key)
            .is_some_and(|anchor| anchor.bounds.get().contains(&position))
    }

    fn matrix_popovers(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut layers = Vec::new();
        self.session_popovers(cx, &mut layers);
        self.push_channel_menu_popover(cx, &mut layers);
        self.chat_popovers(cx, &mut layers);
        layers
    }
}
