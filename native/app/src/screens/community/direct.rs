//! The conversations between two people. Each one is a private room of the two; who may talk and
//! who asked for it is in `friends`.
use super::{channels::CommunityRoom, gallery::Post, media::post::PostMedia, moving::Moving};
use crate::state::Shell;
use gpui::*;
use peligames_desktop::{
    matrix::{
        ChatMessage, Friend, Stage,
        chat::MediaKind,
        direct::{downloads_folder, safe_name},
    },
    notifications::Notice,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Instant,
};

/// What a notice of a message does when it is pressed.
pub const TALK: &str = "talk";

#[derive(Default)]
pub struct DirectState {
    sending: Option<Sending>,
    keeping: Option<Keeping>,
    /// Where the files that were received are, by the message of each one.
    kept: HashMap<String, PathBuf>,
    erasing: Option<(String, Instant, Task<()>)>,
}

struct Sending {
    user: String,
    since: Instant,
    /// Only a file takes long enough to be measured.
    moving: Option<Moving>,
    _task: Task<()>,
}

struct Keeping {
    message: String,
    moving: Moving,
    _task: Task<()>,
}

/// One message to be sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    File(PathBuf),
}

/// What the person does in a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TalkChange {
    /// Sends each one, in order.
    Say(Vec<Piece>),
    /// Gives up on what is on its way.
    CancelSay,
    /// Takes back an own message.
    Erase(String),
    /// Saves the file of a message where the person says. Asked again, it cancels.
    Keep(String),
    /// Brings the video of a message to be seen, or cancels it.
    Play(String),
    /// Everything up to this message was seen.
    Read(String),
    Older,
}

impl DirectState {
    pub fn sending_since(&self, user: &str) -> Option<Instant> {
        self.sending.as_ref().filter(|sending| sending.user == user).map(|sending| sending.since)
    }

    /// The file that is on its way to `user`.
    pub fn moving(&self, user: &str) -> Option<&Moving> {
        self.sending.as_ref().filter(|sending| sending.user == user)?.moving.as_ref()
    }

    /// The file of `message`, while it comes.
    pub fn keeping(&self, message: &str) -> Option<&Moving> {
        self.keeping.as_ref().filter(|it| it.message == message).map(|it| &it.moving)
    }

    pub fn kept(&self, message: &str) -> Option<&Path> {
        self.kept.get(message).map(PathBuf::as_path)
    }

    pub fn erasing_since(&self, message: &str) -> Option<Instant> {
        self.erasing.as_ref().filter(|(id, ..)| id == message).map(|(_, since, _)| *since)
    }
}

/// The name that the file of `message` has.
pub fn file_name(message: &ChatMessage) -> String {
    safe_name(message.filename.as_deref().unwrap_or(&message.body))
}

impl Shell {
    pub fn friend(&self, user: &str) -> Option<Friend> {
        self.matrix_friends().into_iter().find(|friend| friend.user == user)
    }

    /// The conversation with `user`, once the server said something about it.
    pub fn talk(&self, user: &str) -> Option<&CommunityRoom> {
        self.community.channels.rooms.get(&self.friend(user)?.room)
    }

    fn said(&self, user: &str, message: &str) -> Option<&ChatMessage> {
        self.talk(user)?.messages.iter().find(|said| said.id == message)
    }

    /// How many messages of `friend` were not seen.
    pub fn unread_of(&self, friend: &Friend) -> u32 {
        let room = self.community.channels.rooms.get(&friend.room);
        room.filter(|_| friend.stage == Stage::Friends).map_or(0, |room| room.unread)
    }

    /// `done` is called for each piece that arrived.
    pub fn change_talk(
        &mut self,
        user: String,
        change: TalkChange,
        done: impl Fn(&mut Self, &Piece, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        match change {
            TalkChange::Say(pieces) => self.say(user, pieces, done, cx),
            TalkChange::CancelSay => self.community.direct.sending = None,
            TalkChange::Erase(message) => self.erase(&user, message, cx),
            TalkChange::Keep(message) => self.keep(&user, message, cx),
            TalkChange::Play(message) => {
                if let Some(post) = self.said(&user, &message).map(Post::of) {
                    self.play(post, cx);
                }
            }
            TalkChange::Read(message) => {
                if let Some(friend) = self.friend(&user) {
                    self.mark_matrix_room_read(friend.room, message, cx);
                }
            }
            TalkChange::Older => {
                if let Some(friend) = self.friend(&user) {
                    self.load_older_matrix_messages(friend.room, cx);
                }
            }
        }
        cx.notify();
    }

    fn say(
        &mut self,
        user: String,
        pieces: Vec<Piece>,
        done: impl Fn(&mut Self, &Piece, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(friend) = self.friend(&user).filter(|_| self.community.direct.sending.is_none())
        else {
            return;
        };
        if cfg!(test) {
            pieces.iter().for_each(|piece| done(self, piece, cx));
            return;
        }
        let moving = pieces.iter().any(|piece| matches!(piece, Piece::File(_))).then(|| {
            let phase = self.i18n.section("social", "sending");
            Moving::begin(phase, |community| community.direct.sending.as_mut()?.moving.as_mut(), cx)
        });
        let transfer = moving.as_ref().map(Moving::transfer).unwrap_or_default();
        let host = self.services.clone();
        let about = user.clone();
        let task = cx.spawn(async move |this, cx| {
            let mut failed = None;
            for piece in pieces {
                let (host, transfer) = (host.clone(), transfer.clone());
                let (room, sent) = (friend.room.clone(), piece.clone());
                let sending = cx.background_executor().spawn(async move {
                    match sent {
                        Piece::Text(text) => {
                            host.matrix_send_message(&room, &text, None, false, false)
                        }
                        Piece::File(path) => host.matrix_say_file(&room, &path, transfer),
                    }
                });
                match sending.await {
                    Ok(_) => drop(this.update(cx, |shell, cx| done(shell, &piece, cx))),
                    Err(error) => {
                        failed = Some(error);
                        break;
                    }
                }
            }
            let _ = this.update(cx, |shell, cx| {
                shell.community.direct.sending = None;
                if let Some(error) = failed {
                    shell.talk_failed(&about, error, cx);
                }
                cx.notify();
            });
        });
        let sending = Sending { user, since: Instant::now(), moving, _task: task };
        self.community.direct.sending = Some(sending);
    }

    fn talk_failed(&mut self, user: &str, error: String, cx: &mut Context<Self>) {
        let name = self.community.short_name(user);
        self.push_notice("error", Some(&name), error, None, cx);
    }

    fn erase(&mut self, user: &str, message: String, cx: &mut Context<Self>) {
        let Some(friend) = self.friend(user).filter(|_| self.community.direct.erasing.is_none())
        else {
            return;
        };
        let forget = |shell: &mut Self, room: &str, message: &str| {
            if let Some(room) = shell.community.channels.rooms.get_mut(room) {
                room.messages.retain(|said| said.id != message);
            }
        };
        if cfg!(test) {
            forget(self, &friend.room, &message);
            return;
        }
        let (host, user, id) = (self.services.clone(), user.to_owned(), message.clone());
        let task = cx.spawn(async move |this, cx| {
            let (room, target) = (friend.room.clone(), message.clone());
            let erasing = async move { host.matrix_redact_event(&room, &target, None) };
            let result = cx.background_executor().spawn(erasing).await;
            let _ = this.update(cx, |shell, cx| {
                shell.community.direct.erasing = None;
                match result {
                    Ok(()) => forget(shell, &friend.room, &message),
                    Err(error) => shell.talk_failed(&user, error, cx),
                }
                cx.notify();
            });
        });
        self.community.direct.erasing = Some((id, Instant::now(), task));
    }

    fn keep(&mut self, user: &str, message: String, cx: &mut Context<Self>) {
        if self.community.direct.keeping.take().is_some_and(|it| it.message == message) {
            return;
        }
        let Some(said) = self.said(user, &message) else {
            return;
        };
        let (Some(url), name) = (said.url.clone(), file_name(said)) else {
            return;
        };
        let folder = downloads_folder(&self.library_sources.home);
        let chosen = cx.prompt_for_new_path(&folder, Some(&name));
        let (user, host) = (user.to_owned(), self.services.clone());
        cx.spawn(async move |this, cx| {
            let path = match chosen.await {
                Ok(Ok(Some(path))) => path,
                Ok(Err(error)) => {
                    let _ = this.update(cx, |shell, cx| {
                        shell.talk_failed(&user, error.to_string(), cx);
                    });
                    return;
                }
                _ => return,
            };
            let _ = this.update(cx, |shell, cx| {
                let phase = shell.i18n.section("social", "saving");
                let moving = Moving::begin(
                    phase,
                    |community| Some(&mut community.direct.keeping.as_mut()?.moving),
                    cx,
                );
                let transfer = moving.transfer();
                let id = message.clone();
                let task = cx.spawn(async move |this, cx| {
                    let place = path.clone();
                    let bringing = async move { host.matrix_keep_file(&url, &place, &transfer) };
                    let result = cx.background_executor().spawn(bringing).await;
                    let _ = this.update(cx, |shell, cx| {
                        shell.community.direct.keeping = None;
                        match result {
                            Ok(()) => drop(shell.community.direct.kept.insert(id, path)),
                            Err(error) => shell.talk_failed(&user, error, cx),
                        }
                        cx.notify();
                    });
                });
                shell.community.direct.keeping = Some(Keeping { message, moving, _task: task });
                cx.notify();
            });
        })
        .detach();
    }

    /// Tells about a message that arrived, unless the person is looking at the conversation.
    pub fn tell_message(&mut self, room: &str, message: &str, cx: &mut Context<Self>) {
        let friend = self.matrix_friends().into_iter().find(|friend| friend.room == room);
        let Some(friend) = friend.filter(|friend| friend.stage == Stage::Friends) else {
            return;
        };
        let looking = self.social.read(cx).looks_at(&friend.user);
        let Some(said) = self.said(&friend.user, message).filter(|_| !looking) else {
            return;
        };
        let notice = Notice {
            id: format!("matrix:{message}"),
            target: "matrix".into(),
            source: Some(self.community.short_name(&friend.user)),
            message: Some(self.gist(said)),
            version: String::new(),
            room_id: Some(room.to_owned()),
            event_id: Some(message.to_owned()),
            action: Some(TALK.into()),
            unread: true,
        };
        self.announce(notice, cx);
    }

    /// `message` in a line.
    fn gist(&self, message: &ChatMessage) -> String {
        if let Some(text) = message.caption() {
            return text.to_owned();
        }
        let key = match message.media() {
            Some(MediaKind::Picture) => "sent_picture",
            Some(MediaKind::Gif) => "sent_gif",
            Some(MediaKind::Video) => "sent_video",
            None => "sent_file",
        };
        self.i18n.section("social", key).replace("{name}", &file_name(message))
    }

    /// Opens the conversation that is in `room`.
    pub fn open_talk_of(&mut self, room: &str, cx: &mut Context<Self>) {
        let friend = self.matrix_friends().into_iter().find(|friend| friend.room == room);
        if let Some(friend) = friend {
            self.social.update(cx, |social, cx| social.visit(friend.user, cx));
        }
    }
}

/// What `message` shows, when it is a picture, a GIF or a video.
pub fn media_of(message: &ChatMessage) -> Option<PostMedia> {
    super::album::files_of(message).into_iter().next()
}
