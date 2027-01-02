//! Session, presence, sync loop, block-list, and game-activity publishing domain.
use crate::{navigation::Route, screens::community::crt::MenuAnchor, state::Shell};
use gpui::*;
use peligames_desktop::{
    connections::Service,
    matrix::{MatrixPresence, SyncError},
};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

#[derive(Clone, Debug)]
pub struct UserMenuState {
    pub user_id: String,
    pub profile_only: bool,
    pub picture_enlarged: bool,
    pub anchor: Option<MenuAnchor>,
}

pub struct SessionState {
    pub user_id: Option<String>,
    pub device_id: Option<String>,
    pub ready: bool,
    pub syncing: bool,
    pub sync_since: Option<String>,
    pub sync_filter: Option<String>,
    pub sync_error: Option<String>,
    pub ignored: Vec<String>,
    pub names: HashMap<String, String>,
    pub presence: HashMap<String, MatrixPresence>,
    pub presence_msg: HashMap<String, String>,
    pub presence_menu_open: bool,
    pub user_menu: Option<UserMenuState>,
    pub notified_events: HashSet<String>,
    pub last_published_game: Option<String>,
    pub lcd_scroll: ScrollHandle,
    pub lcd_drag: crate::widgets::horizontal_scrollbar::Drag,
    pub sync_task: Option<Task<()>>,
    pub block_task: Option<Task<()>>,
    pub activity_task: Option<Task<()>>,
    pub sound_task: Option<Task<()>>,
}

impl SessionState {
    pub fn new() -> Self {
        Self {
            user_id: None,
            device_id: None,
            ready: false,
            syncing: false,
            sync_since: None,
            sync_filter: None,
            sync_error: None,
            ignored: Vec::new(),
            names: HashMap::new(),
            presence: HashMap::new(),
            presence_msg: HashMap::new(),
            presence_menu_open: false,
            user_menu: None,
            notified_events: HashSet::new(),
            last_published_game: None,
            lcd_scroll: ScrollHandle::new(),
            lcd_drag: Default::default(),
            sync_task: None,
            block_task: None,
            activity_task: None,
            sound_task: None,
        }
    }

    pub fn display_name(&self, user: &str) -> String {
        peligames_desktop::matrix::display_name(user, &self.names).to_string()
    }

    pub fn apply_sync_metadata(
        &mut self,
        me: &str,
        next_batch: String,
        filter_id: Option<String>,
        ignored_users: Option<Vec<String>>,
        presence: HashMap<String, (MatrixPresence, Option<String>)>,
    ) {
        self.user_id = Some(me.to_string());
        self.sync_since = Some(next_batch);
        if filter_id.is_some() {
            self.sync_filter = filter_id;
        }
        self.sync_error = None;
        self.ready = true;
        if let Some(ignored) = ignored_users {
            self.ignored = ignored;
        }
        for (user, (state, msg)) in presence {
            self.presence.insert(user.clone(), state);
            if let Some(text) = msg {
                self.presence_msg.insert(user, text);
            } else {
                self.presence_msg.remove(&user);
            }
        }
    }

    pub fn reset(&mut self) {
        self.sync_task = None;
        self.block_task = None;
        self.activity_task = None;
        self.sound_task = None;
        self.user_id = None;
        self.device_id = None;
        self.ready = false;
        self.syncing = false;
        self.sync_since = None;
        self.sync_filter = None;
        self.sync_error = None;
        self.names.clear();
        self.presence.clear();
        self.presence_msg.clear();
        self.ignored.clear();
        self.presence_menu_open = false;
        self.user_menu = None;
        self.notified_events.clear();
        self.last_published_game = None;
    }
}

impl Shell {
    pub fn open_matrix_chat(&mut self, cx: &mut Context<Self>) {
        self.navigate(Route::Community, cx);
        self.ensure_matrix_active(cx);
        cx.notify();
    }

    pub fn ensure_matrix_active(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let matrix_card = &self.connections.cards[Service::Matrix.index()];
        if matrix_card.connected {
            if self.community.session.user_id.is_none() {
                self.community.session.user_id = matrix_card.name.clone();
            }
            if self.community.session.sync_task.is_none() {
                self.start_matrix_sync(cx);
            }
            if self.community.settings.shortcuts_poll_task.is_none() {
                self.apply_matrix_shortcuts_background(cx);
            }
        } else if !self.connections.loaded {
            self.load_connections(cx);
        }
    }

    pub fn on_matrix_connection_changed(&mut self, cx: &mut Context<Self>) {
        let card = &self.connections.cards[Service::Matrix.index()];
        if card.connected {
            self.community.session.user_id = card.name.clone();
            if !cfg!(test) && self.community.session.sync_task.is_none() {
                self.start_matrix_sync(cx);
            }
            self.sync_matrix_game_activity(cx);
        } else if !card.busy && !card.pending {
            if self.community.call.voice_phase != super::super::call::VoicePhase::Idle {
                self.leave_matrix_voice(None, cx);
            }
            self.community.reset_session(&mut self.retired_images);
            self.services.matrix_stop_shortcuts();
        }
    }

    pub fn start_matrix_sync(&mut self, cx: &mut Context<Self>) {
        if self.community.session.sync_task.is_some() || cfg!(test) {
            return;
        }
        self.community.session.syncing = true;
        // The sidebar shows the person before the server answers.
        let me = self.community.session.user_id.clone();
        self.fetch_matrix_avatars(me.into_iter().collect(), cx);
        let host = self.services.clone();
        self.community.session.sync_task = Some(cx.spawn(async move |this, cx| {
            let mut backoff_secs = 2_u64;
            loop {
                // Read again for each request: a new choice applies from the next one on.
                let Some((since, filter, presence, connected, need_device)) = this
                    .update(cx, |s, _| {
                        (
                            s.community.session.sync_since.clone(),
                            s.community.session.sync_filter.clone(),
                            s.matrix_presence_choice(),
                            s.connections.cards[Service::Matrix.index()].connected,
                            s.community.session.device_id.is_none(),
                        )
                    })
                    .ok()
                else {
                    break;
                };
                if !connected {
                    break;
                }
                let timeout = if since.is_some() { 20_000 } else { 0 };
                let sync_res = cx
                    .background_executor()
                    .spawn({
                        let host = host.clone();
                        let since = since.clone();
                        let filter = filter.clone();
                        async move {
                            let device_id = if need_device {
                                host.matrix_rtc_identity().ok().map(|id| id.device_id)
                            } else {
                                None
                            };
                            host.matrix_sync_once(since, timeout, filter, presence)
                                .map(|sync| (sync, device_id))
                        }
                    })
                    .await;

                match sync_res {
                    Ok((sync, fetched_device_id)) => {
                        backoff_secs = 2;
                        let is_initial = since.is_none();
                        let should_continue = this
                            .update(cx, |s, cx| {
                                if let Some(dev) = fetched_device_id {
                                    s.community.session.device_id = Some(dev);
                                }
                                let mentions = s.community.apply_sync_result(sync);
                                s.clear_stale_own_call_memberships(cx);
                                s.settle_friends(cx);
                                s.settle_temporary_rooms(cx);
                                s.settle_gallery();
                                for (room, message) in
                                    std::mem::take(&mut s.community.channels.friend_messages)
                                {
                                    s.tell_message(&room, &message, cx);
                                }
                                for (room_id, room_name, sender, event_id, body) in mentions {
                                    s.notify_matrix_mention(
                                        room_id, event_id, room_name, sender, body, cx,
                                    );
                                }
                                s.ensure_matrix_avatars_and_media(cx);
                                if is_initial {
                                    s.refresh_matrix_rooms(cx);
                                    s.sync_matrix_game_activity(cx);
                                    s.meet_community(cx);
                                }
                                cx.notify();
                                true
                            })
                            .unwrap_or(false);
                        if !should_continue {
                            break;
                        }
                    }
                    Err(SyncError::ExpiredSession(msg)) => {
                        let _ = this.update(cx, |s, cx| {
                            s.community.session.sync_error = Some(msg);
                            s.community.session.syncing = false;
                            s.community.session.sync_task = None;
                            s.connections.cards[Service::Matrix.index()].connected = false;
                            s.connections.cards[Service::Matrix.index()].name = None;
                            cx.notify();
                        });
                        break;
                    }
                    Err(SyncError::RateLimited(wait)) => {
                        let _ = this.update(cx, |s, cx| {
                            s.community.session.sync_error = None;
                            cx.notify();
                        });
                        cx.background_executor()
                            .timer(wait.clamp(Duration::from_secs(1), Duration::from_secs(30)))
                            .await;
                    }
                    Err(SyncError::Network(msg) | SyncError::Server(msg)) => {
                        let _ = this.update(cx, |s, cx| {
                            s.community.session.sync_error = Some(msg);
                            cx.notify();
                        });
                        cx.background_executor()
                            .timer(Duration::from_secs(backoff_secs))
                            .await;
                        backoff_secs = (backoff_secs * 2).min(30);
                    }
                }
            }
            let _ = this.update(cx, |s, _| {
                s.community.session.syncing = false;
                s.community.session.sync_task = None;
            });
        }));
    }

    /// Ends a call membership of this very device when the launcher is not in that call
    /// (same as the original `endStaleOwnMembership`).
    pub fn clear_stale_own_call_memberships(&mut self, cx: &mut Context<Self>) {
        let (Some(me), Some(device)) = (
            self.community.session.user_id.clone(),
            self.community.session.device_id.clone(),
        ) else {
            return;
        };
        let active_room = (self.community.call.voice_phase != super::super::call::VoicePhase::Idle)
            .then(|| self.community.call.voice_room.clone())
            .flatten();
        let stale: Vec<(String, String)> = self
            .community
            .channels
            .rooms
            .iter()
            .filter(|(id, _)| active_room.as_deref() != Some(id.as_str()))
            .flat_map(|(id, r)| {
                r.call_members
                    .iter()
                    .filter(|m| m.user_id == me && m.device_id == device)
                    .map(|m| (id.clone(), m.state_key.clone()))
            })
            .collect();
        if stale.is_empty() || cfg!(test) {
            return;
        }
        for (room, _) in &stale {
            if let Some(r) = self.community.channels.rooms.get_mut(room) {
                r.call_members
                    .retain(|m| !(m.user_id == me && m.device_id == device));
            }
        }
        let host = self.services.clone();
        cx.background_executor()
            .spawn(async move {
                for (room, key) in stale {
                    let _ = host.matrix_clear_call_membership_state_key(&room, &key);
                }
            })
            .detach();
    }

    pub fn notify_matrix_mention(
        &mut self,
        room_id: String,
        event_id: String,
        room_name: String,
        sender: String,
        body: String,
        cx: &mut Context<Self>,
    ) {
        let notice = peligames_desktop::notifications::Notice {
            id: format!("matrix:{event_id}"),
            target: "matrix".into(),
            source: Some(format!("{room_name} · {sender}")),
            message: Some(body),
            version: String::new(),
            room_id: Some(room_id),
            event_id: Some(event_id),
            action: None,
            unread: true,
        };
        self.announce(notice, cx);
    }

    /// Shows something that arrived from Matrix, once for each id.
    pub fn announce(
        &mut self,
        mut notice: peligames_desktop::notifications::Notice,
        cx: &mut Context<Self>,
    ) {
        let id = notice.id.clone();
        if self.chrome_ui.store.seen.contains(&id)
            || self.chrome_ui.store.items.iter().any(|notice| notice.id == id)
        {
            return;
        }
        let open = self.chrome_ui.popup == Some(crate::screens::chrome::Popup::Bell);
        // "Do not disturb": it only waits in the bell, without a toast or sound.
        let silent = self.matrix_presence_choice() == MatrixPresence::Dnd;
        let seen = &mut self.chrome_ui.store.seen;
        seen.push(id);
        if seen.len() > 100 {
            seen.drain(..seen.len() - 100);
        }
        notice.unread = !open;
        self.chrome_ui.store.feedback(notice.clone());
        if !open && !silent {
            self.chrome_ui.toasts.push(notice);
        }
        self.save_notices();
        self.chrome_toast_timer(cx);
        if self.preferences.connections.sound_enabled && !silent {
            let host = self.services.clone();
            let vol = self.preferences.connections.sound_volume;
            self.community.session.sound_task = Some(cx.background_executor().spawn(async move {
                let _ = host.notification_sound(vol, false);
            }));
        }
        cx.notify();
    }

    pub fn set_matrix_user_blocked(&mut self, user: String, blocked: bool, cx: &mut Context<Self>) {
        let ignored = self.community.session.ignored.clone();
        let host = self.services.clone();
        self.community.session.block_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    host.matrix_set_user_blocked(&user, blocked, &ignored)
                        .map(|_| (user, blocked))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.session.block_task = None;
                match res {
                    Ok((u, b)) => {
                        if b {
                            if !s.community.session.ignored.contains(&u) {
                                s.community.session.ignored.push(u);
                            }
                        } else {
                            s.community.session.ignored.retain(|x| x != &u);
                        }
                        if let Some(m) = &mut s.community.settings.settings_modal {
                            m.unblocking = None;
                        }
                    }
                    Err(e) => s.message = Some(e),
                }
                cx.notify();
            });
        }));
    }

    /// Presence chosen by the signed-in account.
    pub fn matrix_presence_choice(&self) -> MatrixPresence {
        let me = self.community.session.user_id.as_deref().unwrap_or_default();
        self.preferences.matrix.presence_for(me)
    }

    pub fn set_matrix_presence(&mut self, value: &'static str, cx: &mut Context<Self>) {
        let Some(me) = self.community.session.user_id.clone() else {
            return;
        };
        let mut next = self.preferences.clone();
        next.matrix.presence.insert(me, value.to_string());
        if let Err(e) = self.services.save_preferences(&next) {
            self.message = Some(e);
            cx.notify();
            return;
        }
        self.preferences = next;
        self.community.session.presence_menu_open = false;
        self.sync_matrix_game_activity(cx);
        cx.notify();
    }

    /// Synchronizes Matrix user presence and current running game activity (`"Jogando <name> · PeliGames"`).
    pub fn sync_matrix_game_activity(&mut self, cx: &mut Context<Self>) {
        let Some(me) = self.community.session.user_id.clone() else {
            return;
        };
        if !self.connections.cards[Service::Matrix.index()].connected {
            return;
        }
        let running_game = if self.preferences.connections.matrix_sharing {
            self.library_execution
                .statuses
                .iter()
                .find(|s| s.state == "running")
                .and_then(|s| self.games.iter().find(|g| g.info.path == s.path))
                .map(|g| g.info.name.clone())
        } else {
            None
        };
        if self.community.session.last_published_game == running_game && running_game.is_none() {
            // Still update if user just changed presence preference.
        }
        self.community.session.last_published_game = running_game.clone();
        let presence = self.matrix_presence_choice();
        self.community.friends.book.status_changed();
        self.tell_friends(cx);
        if cfg!(test) {
            self.community.session.presence.insert(me.clone(), presence);
            if let Some(name) = running_game
                && presence != MatrixPresence::Offline
            {
                self.community
                    .session
                    .presence_msg
                    .insert(me, format!("Jogando {name} · PeliGames"));
            } else {
                self.community.session.presence_msg.remove(&me);
            }
            return;
        }
        let host = self.services.clone();
        self.community.session.activity_task = Some(cx.background_executor().spawn(async move {
            let _ = host.matrix_set_game_activity(running_game, presence);
        }));
    }
}
