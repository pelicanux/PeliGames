//! Chat domain state, timeline/composer controls, reactions, uploads, and message moderation.
use crate::{
    i18n::Translations, screens::community::crt::MenuAnchor, state::Shell,
    widgets::input::TextInput,
};
use gpui::*;
use peligames_desktop::{
    matrix::{ChatMessage, chat},
    preferences::Preferences,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MessagePendingKind {
    Report,
    Redact,
    Kick,
    Ban,
}

#[derive(Clone, Debug)]
pub struct PendingMessageAction {
    pub event_id: String,
    pub sender: String,
    pub kind: MessagePendingKind,
}

#[derive(Clone, Debug)]
pub struct MessageMenuState {
    pub message: ChatMessage,
    pub anchor: MenuAnchor,
}

pub struct ChatState {
    pub composer: Entity<TextInput>,
    pub reply_to: Option<ChatMessage>,
    pub editing: Option<ChatMessage>,
    pub reacting_event: Option<String>,
    pub emoji_open: bool,
    pub pending_action: Option<PendingMessageAction>,
    pub pending_reason: Entity<TextInput>,
    pub message_menu: Option<MessageMenuState>,
    pub timeline_scroll: ScrollHandle,
    pub scroll_to_bottom: bool,
    pub busy: bool,
    pub last_typing: Option<(String, Instant)>,
    pub typing_task: Option<Task<()>>,
    pub send_task: Option<Task<()>>,
    pub history_task: Option<Task<()>>,
    pub action_task: Option<Task<()>>,
    pub reaction_tasks: HashMap<String, Task<()>>,
}

impl ChatState {
    pub fn new(cx: &mut App, prefs: &Preferences, i18n: &Translations) -> Self {
        let placeholder = i18n.section("ui-matrix-chat-panel", "type_your_message");
        let reason_placeholder = i18n.section("ui-matrix-chat-panel", "reason_optional");
        let scale = prefs.scale;
        let composer = cx.new(|cx| {
            let mut input = TextInput::new(placeholder, cx);
            input.compact_chrome = true;
            input.compact_font_family = super::super::crt::CRT_FONT.into();
            input.compact_font_size = 16.0 * scale;
            input.set_max_len(Some(8000));
            input
        });
        let pending_reason = cx.new(|cx| {
            let mut input = TextInput::new(reason_placeholder, cx);
            input.compact_chrome = true;
            input.compact_font_family = super::super::crt::CRT_FONT.into();
            input.compact_font_size = 14.0 * scale;
            input.set_max_len(Some(500));
            input
        });
        Self {
            composer,
            reply_to: None,
            editing: None,
            reacting_event: None,
            emoji_open: false,
            pending_action: None,
            pending_reason,
            message_menu: None,
            timeline_scroll: ScrollHandle::new(),
            scroll_to_bottom: true,
            busy: false,
            last_typing: None,
            typing_task: None,
            send_task: None,
            history_task: None,
            action_task: None,
            reaction_tasks: HashMap::new(),
        }
    }

    pub fn clear_interaction(&mut self) {
        self.reply_to = None;
        self.editing = None;
        self.reacting_event = None;
        self.pending_action = None;
        self.message_menu = None;
        self.scroll_to_bottom = true;
    }

    pub fn reset(&mut self) {
        self.typing_task = None;
        self.send_task = None;
        self.history_task = None;
        self.action_task = None;
        self.reaction_tasks.clear();
        self.clear_interaction();
        self.emoji_open = false;
        self.busy = false;
        self.last_typing = None;
    }
}

pub fn message_mentions_me(body: &str, me: &str, display_name: Option<&str>) -> bool {
    let lower = body.to_lowercase();
    if lower.contains(&me.to_lowercase()) {
        return true;
    }
    if let Some(local) = me.strip_prefix('@').and_then(|s| s.split(':').next())
        && !local.is_empty()
        && lower.contains(&local.to_lowercase())
    {
        return true;
    }
    if let Some(name) = display_name
        && name.len() >= 2
        && lower.contains(&name.to_lowercase())
    {
        return true;
    }
    false
}

fn chrono_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Shell {
    pub fn send_matrix_typing(&mut self, active: bool, cx: &mut Context<Self>) {
        if cfg!(test) {
            return;
        }
        let room_id = self.community.channels.selected_room.clone();
        let joined = self
            .community
            .channels
            .rooms
            .get(&room_id)
            .is_some_and(|r| r.info.joined);
        if !joined {
            return;
        }
        if active {
            if let Some((last_room, at)) = &self.community.chat.last_typing
                && last_room == &room_id
                && at.elapsed() < Duration::from_secs(4)
            {
                return;
            }
            self.community.chat.last_typing = Some((room_id.clone(), Instant::now()));
        } else if self.community.chat.last_typing.take().is_none() {
            return;
        }
        let host = self.services.clone();
        self.community.chat.typing_task = Some(cx.background_executor().spawn(async move {
            let _ = host.matrix_send_typing(&room_id, active);
        }));
    }

    pub fn submit_matrix_composer(&mut self, cx: &mut Context<Self>) {
        let raw = self.community.chat.composer.read(cx).content.to_string();
        let value = raw.trim().to_string();
        if value.is_empty() || self.community.chat.busy {
            return;
        }
        let room_id = self.community.channels.selected_room.clone();
        let encrypted = self
            .community
            .channels
            .rooms
            .get(&room_id)
            .is_some_and(|r| r.info.encrypted);
        if encrypted {
            return;
        }
        self.send_matrix_typing(false, cx);
        if let Some(target) = self.community.chat.editing.take() {
            self.community.chat.composer.update(cx, |i, cx| i.clear(cx));
            if value == target.body {
                cx.notify();
                return;
            }
            if cfg!(test) {
                if let Some(room) = self.community.channels.rooms.get_mut(&room_id)
                    && let Some(msg) = room.messages.iter_mut().find(|m| m.id == target.id)
                {
                    msg.body = value;
                    msg.edited = true;
                }
                cx.notify();
                return;
            }
            self.community.chat.busy = true;
            let host = self.services.clone();
            let target_id = target.id.clone();
            self.community.chat.send_task = Some(cx.spawn(async move |this, cx| {
                let res =
                    cx.background_executor()
                        .spawn(async move {
                            host.matrix_edit_message(&room_id, &target_id, &value, false)
                        })
                        .await;
                let _ = this.update(cx, |s, cx| {
                    s.community.chat.busy = false;
                    s.community.chat.send_task = None;
                    if let Err(e) = res {
                        s.message = Some(e);
                        s.community.chat.editing = Some(target);
                        s.community
                            .chat
                            .composer
                            .update(cx, |i, cx| i.set_content(raw, cx));
                    }
                    cx.notify();
                });
            }));
            return;
        }

        let reply = self.community.chat.reply_to.take();
        self.community.chat.composer.update(cx, |i, cx| i.clear(cx));
        self.community.chat.scroll_to_bottom = true;
        let (emote, body) = if let Some(rest) = value
            .strip_prefix("/me ")
            .or_else(|| value.strip_prefix("/ME "))
        {
            (true, rest.to_string())
        } else {
            (false, value)
        };
        if cfg!(test) {
            let sender = self
                .community
                .session
                .user_id
                .clone()
                .unwrap_or_else(|| "@test:matrix.org".into());
            let new_id = format!("$local-{}", chrono_millis());
            if let Some(room) = self.community.channels.rooms.get_mut(&room_id) {
                room.messages.push(chat::ChatMessage {
                    id: new_id,
                    sender,
                    ts: chrono_millis(),
                    msgtype: if emote { "m.emote" } else { "m.text" }.into(),
                    body,
                    edited: false,
                    reply_to: reply.map(|r| r.id),
                    url: None,
                    thumbnail_url: None,
                    mimetype: None,
                    filename: None,
                    size: None,
                    reactions: Default::default(),
                });
            }
            cx.notify();
            return;
        }
        self.community.chat.busy = true;
        let host = self.services.clone();
        let reply_id = reply.as_ref().map(|r| r.id.clone());
        self.community.chat.send_task = Some(cx.spawn(async move |this, cx| {
            let res =
                cx.background_executor()
                    .spawn(async move {
                        host.matrix_send_message(&room_id, &body, reply_id, emote, false)
                    })
                    .await;
            let _ = this.update(cx, |s, cx| {
                s.community.chat.busy = false;
                s.community.chat.send_task = None;
                if let Err(e) = res {
                    s.message = Some(e);
                    s.community.chat.reply_to = reply;
                    s.community
                        .chat
                        .composer
                        .update(cx, |i, cx| i.set_content(raw, cx));
                }
                cx.notify();
            });
        }));
    }

    pub fn load_older_matrix_messages(&mut self, cx: &mut Context<Self>) {
        let room_id = self.community.channels.selected_room.clone();
        let Some(room) = self.community.channels.rooms.get_mut(&room_id) else {
            return;
        };
        if room.loading_older {
            return;
        }
        let Some(from) = room.prev_batch.clone() else {
            return;
        };
        room.loading_older = true;
        let host = self.services.clone();
        cx.notify();
        self.community.chat.history_task = Some(cx.spawn(async move |this, cx| {
            let room_bg = room_id.clone();
            let res = cx
                .background_executor()
                .spawn(async move { host.matrix_room_history(&room_bg, Some(from), 30) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.chat.history_task = None;
                if let Some(r) = s.community.channels.rooms.get_mut(&room_id) {
                    r.loading_older = false;
                    if let Ok(page) = res {
                        r.prev_batch = page.end;
                        for (u, n) in page.names {
                            s.community.session.names.insert(u, n);
                        }
                        let mut older = Vec::new();
                        for item in page.items {
                            if let peligames_desktop::matrix::TimelineItem::Message(msg) = item
                                && !r.messages.iter().any(|m| m.id == msg.id)
                            {
                                older.push(msg);
                            }
                        }
                        older.extend(std::mem::take(&mut r.messages));
                        r.messages = older;
                        s.ensure_matrix_avatars_and_media(cx);
                    } else if let Err(e) = res {
                        s.message = Some(e);
                    }
                }
                cx.notify();
            });
        }));
    }

    pub fn toggle_matrix_reaction(
        &mut self,
        target_id: String,
        key: String,
        cx: &mut Context<Self>,
    ) {
        self.community.chat.reacting_event = None;
        let room_id = self.community.channels.selected_room.clone();
        let me = self.community.session.user_id.clone().unwrap_or_default();
        if cfg!(test) {
            if let Some(room) = self.community.channels.rooms.get_mut(&room_id)
                && let Some(msg) = room.messages.iter_mut().find(|m| m.id == target_id)
            {
                let list = msg.reactions.entry(key).or_default();
                if let Some(pos) = list.iter().position(|(u, _)| u == &me) {
                    list.remove(pos);
                } else {
                    list.push((me, format!("$react-{}", chrono_millis())));
                }
            }
            cx.notify();
            return;
        }
        let mine_event = self
            .community
            .channels
            .rooms
            .get(&room_id)
            .and_then(|r| r.messages.iter().find(|m| m.id == target_id))
            .and_then(|m| m.reactions.get(&key))
            .and_then(|list| {
                list.iter()
                    .find(|(u, _)| u == &me)
                    .map(|(_, eid)| eid.clone())
            });

        let host = self.services.clone();
        let op_key = format!("{target_id}:{key}");
        let op_done = op_key.clone();
        let task = cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if let Some(eid) = mine_event {
                        host.matrix_redact_event(&room_id, &eid, None).map(|_| ())
                    } else {
                        host.matrix_react(&room_id, &target_id, &key).map(|_| ())
                    }
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.chat.reaction_tasks.remove(&op_done);
                if let Err(e) = res {
                    s.message = Some(e);
                    cx.notify();
                }
            });
        });
        self.community.chat.reaction_tasks.insert(op_key, task);
    }

    pub fn pick_and_upload_matrix_file(&mut self, cx: &mut Context<Self>) {
        if self.community.chat.busy {
            return;
        }
        let room_id = self.community.channels.selected_room.clone();
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: true,
            directories: false,
            multiple: false,
            accept_label: None,
            title: Some(
                self.i18n
                    .section("ui-matrix-chat-panel", "send_image_or_log")
                    .into(),
            ),
        });
        let host = self.services.clone();
        self.community.chat.send_task = Some(cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                let _ = this.update(cx, |s, _| {
                    s.community.chat.send_task = None;
                });
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                let _ = this.update(cx, |s, _| {
                    s.community.chat.send_task = None;
                });
                return;
            };
            let filename = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("arquivo")
                .to_string();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            let mime = match ext.as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "txt" | "log" => "text/plain",
                _ => "application/octet-stream",
            }
            .to_string();
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    let _ = this.update(cx, |s, cx| {
                        s.community.chat.send_task = None;
                        s.message = Some(e.to_string());
                        cx.notify();
                    });
                    return;
                }
            };
            if bytes.len() > 5 * 1024 * 1024 {
                let _ = this.update(cx, |s, cx| {
                    s.community.chat.send_task = None;
                    s.message = Some(
                        s.i18n
                            .section("ui-matrix-chat-panel", "file_must_be_at_most_5_mb"),
                    );
                    cx.notify();
                });
                return;
            }
            let _ = this.update(cx, |s, cx| {
                s.community.chat.busy = true;
                cx.notify();
            });
            let res =
                cx.background_executor()
                    .spawn(async move {
                        host.matrix_upload_file(&room_id, &filename, &mime, bytes, false)
                    })
                    .await;
            let _ = this.update(cx, |s, cx| {
                s.community.chat.busy = false;
                s.community.chat.send_task = None;
                if let Err(e) = res {
                    s.message = Some(e);
                }
                cx.notify();
            });
        }));
    }

    pub fn confirm_pending_message_action(&mut self, cx: &mut Context<Self>) {
        let Some(pending) = self.community.chat.pending_action.take() else {
            return;
        };
        let reason = self
            .community
            .chat
            .pending_reason
            .read(cx)
            .content
            .trim()
            .to_string();
        self.community
            .chat
            .pending_reason
            .update(cx, |i, cx| i.clear(cx));
        let room_id = self.community.channels.selected_room.clone();
        let host = self.services.clone();
        self.community.chat.busy = true;
        cx.notify();
        self.community.chat.action_task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    match pending.kind {
                        MessagePendingKind::Report => {
                            let r = if reason.is_empty() {
                                "Relato de mensagem".into()
                            } else {
                                reason
                            };
                            host.matrix_report_event(&room_id, &pending.event_id, &r)
                        }
                        MessagePendingKind::Redact => host.matrix_redact_event(
                            &room_id,
                            &pending.event_id,
                            (!reason.is_empty()).then_some(reason),
                        ),
                        MessagePendingKind::Kick => host.matrix_moderate_user(
                            &room_id,
                            &pending.sender,
                            false,
                            (!reason.is_empty()).then_some(reason),
                        ),
                        MessagePendingKind::Ban => host.matrix_moderate_user(
                            &room_id,
                            &pending.sender,
                            true,
                            (!reason.is_empty()).then_some(reason),
                        ),
                    }
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.community.chat.busy = false;
                s.community.chat.action_task = None;
                if let Err(e) = res {
                    s.message = Some(e);
                }
                cx.notify();
            });
        }));
    }
}
