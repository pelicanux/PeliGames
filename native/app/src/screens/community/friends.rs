//! The friends of the account: who they are, how each one is, and what is asked of the server
//! about them. The rules are in the core; the screens only show and ask.
use super::call::VoicePhase;
use crate::state::Shell;
use gpui::*;
use peligames_desktop::matrix::{
    Book, CallInvite, Friend, FriendNews, MatrixPresence, Signal, Stage, chat::now_ms,
};
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

#[derive(Default)]
pub struct FriendsState {
    pub book: Book,
    /// Rooms whose friendship the other person ended, to be left.
    ended: Vec<String>,
    /// Invitations to calls not yet shown.
    calls: Vec<CallInvite>,
    /// Rooms where the friend is already known to be calling.
    ringing: HashSet<String>,
    /// What was asked about each person and has no answer yet.
    waiting: HashMap<String, (Instant, Task<()>)>,
    tell: Option<Task<()>>,
}

/// A change to a friendship, asked for by the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FriendChange {
    Add,
    Accept {
        room: String,
    },
    /// Declines, gives up or ends it.
    Leave {
        room: String,
    },
}

impl FriendsState {
    pub fn apply(&mut self, news: FriendNews) {
        let (ended, calls) = self.book.apply(news, now_ms());
        self.ended.extend(ended);
        self.calls.extend(calls);
    }

    /// Since when the server is being asked about `user`.
    pub fn waiting_since(&self, user: &str) -> Option<Instant> {
        self.waiting.get(user).map(|(since, _)| *since)
    }
}

impl Shell {
    /// Who asks to be a friend, then the friends who are around, the others and who was asked.
    pub fn matrix_friends(&self) -> Vec<Friend> {
        let session = &self.community.session;
        let known = |user: &str| {
            let presence = *session.presence.get(user)?;
            Some((presence, session.presence_msg.get(user).cloned()))
        };
        let mut friends = self.community.friends.book.people(now_ms(), known);
        friends.retain(|friend| !session.ignored.contains(&friend.user));
        friends.sort_by_cached_key(|friend| {
            let place = match friend.stage {
                Stage::Received => 0,
                Stage::Friends if friend.game.is_some() => 1,
                Stage::Friends if friend.presence != MatrixPresence::Offline => 2,
                Stage::Friends => 3,
                Stage::Asked => 4,
            };
            (place, self.community.display_name(&friend.user).to_lowercase())
        });
        friends
    }

    /// Whether the friend is in the call of the friendship and this account is not.
    pub fn friend_is_calling(&self, friend: &Friend) -> bool {
        let here = self.community.call.voice_phase != VoicePhase::Idle
            && self.community.call.voice_room.as_ref() == Some(&friend.room);
        !here
            && friend.stage == Stage::Friends
            && self.community.channels.rooms.get(&friend.room).is_some_and(|room| {
                let now = now_ms();
                room.call_members
                    .iter()
                    .any(|member| member.user_id == friend.user && member.expires_at_ms > now)
            })
    }

    /// The voice channel of the community that `user` has just invited to, and its name.
    pub fn call_invitation(&self, user: &str) -> Option<(String, String)> {
        let room = self.community.friends.book.call_from(user, now_ms())?;
        self.voice_channel(room).map(|name| (room.to_owned(), name))
    }

    /// The voice channel of the community where this account is, and its name.
    pub fn current_voice_channel(&self) -> Option<(String, String)> {
        let room = self.community.call.voice_room.as_ref()?;
        self.voice_channel(room).map(|name| (room.clone(), name))
    }

    /// Only a channel that the community lists or an open temporary room: an invitation cannot
    /// lead to another place.
    fn voice_channel(&self, room: &str) -> Option<String> {
        let list = &self.community.channels.room_list;
        let channel = list.iter().find(|info| info.room_id == room && info.is_voice());
        let temporary =
            || self.community.temporary.book.open().find(|open| open.id == room);
        channel
            .map(|info| info.name.clone())
            .or_else(|| temporary().map(|open| open.name.clone()))
    }

    pub fn change_friendship(
        &mut self,
        user: String,
        change: FriendChange,
        cx: &mut Context<Self>,
    ) {
        if self.community.friends.waiting.contains_key(&user) {
            return;
        }
        // Who already asked is accepted, instead of being asked back.
        let received = self
            .matrix_friends()
            .into_iter()
            .find(|friend| friend.user == user && friend.stage == Stage::Received);
        let change = match (change, received) {
            (FriendChange::Add, Some(friend)) => FriendChange::Accept { room: friend.room },
            (change, _) => change,
        };
        if cfg!(test) {
            let room = format!("!{}", user.trim_start_matches('@'));
            self.friendship_changed(&user, change, Ok(room), cx);
            return;
        }
        let host = self.services.clone();
        let (asked, about, key) = (change.clone(), user.clone(), user.clone());
        let task = cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match asked {
                        FriendChange::Add => host.matrix_add_friend(&about),
                        FriendChange::Accept { room } => {
                            host.matrix_join_room(&room).map(|()| room)
                        }
                        FriendChange::Leave { room } => {
                            host.matrix_leave_friend(&room).map(|()| room)
                        }
                    }
                })
                .await;
            let _ =
                this.update(cx, |shell, cx| shell.friendship_changed(&user, change, result, cx));
        });
        self.community.friends.waiting.insert(key, (Instant::now(), task));
        cx.notify();
    }

    fn friendship_changed(
        &mut self,
        user: &str,
        change: FriendChange,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        self.community.friends.waiting.remove(user);
        let book = &mut self.community.friends.book;
        match (result, change) {
            (Ok(room), FriendChange::Add) => book.asked(room, user.to_owned()),
            (Ok(_), FriendChange::Accept { room }) => {
                book.accepted(&room);
                self.tell_friends(cx);
            }
            (Ok(_), FriendChange::Leave { room }) => {
                book.ended(&room);
                if self.community.call.voice_room.as_ref() == Some(&room) {
                    self.leave_matrix_voice(None, cx);
                }
            }
            (Err(error), _) => {
                let name = self.community.display_name(user);
                self.push_notice("error", Some(&name), error, None, cx);
            }
        }
        cx.notify();
    }

    /// Does what the last sync left to be done: rooms without a friendship are left, and the
    /// person is told about who asks and who calls.
    pub fn settle_friends(&mut self, cx: &mut Context<Self>) {
        for room in std::mem::take(&mut self.community.friends.ended) {
            let host = self.services.clone();
            cx.background_executor()
                .spawn(async move {
                    let _ = host.matrix_leave_friend(&room);
                })
                .detach();
        }
        let friends = self.matrix_friends();
        let calling: HashSet<_> = friends
            .iter()
            .filter(|friend| self.friend_is_calling(friend))
            .map(|friend| friend.room.clone())
            .collect();
        let before = std::mem::replace(&mut self.community.friends.ringing, calling.clone());
        let invited: Vec<_> = std::mem::take(&mut self.community.friends.calls)
            .into_iter()
            .filter(|call| self.voice_channel(&call.room).is_some())
            .map(|call| call.user)
            .collect();
        for friend in &friends {
            let name = self.community.display_name(&friend.user);
            if friend.stage == Stage::Friends
                && let Some(room) = self.community.channels.rooms.get_mut(&friend.room)
            {
                // The room has no name of its own, and the call shows the one of the room.
                room.info.name.clone_from(&name);
            }
            if friend.stage == Stage::Received {
                self.tell_person(format!("friend:{}", friend.room), &name, "friend_asks", cx);
            }
            if calling.contains(&friend.room) && !before.contains(&friend.room)
                || invited.contains(&friend.user)
            {
                self.tell_person(
                    format!("call:{}:{}", friend.room, now_ms()),
                    &name,
                    "friend_calls",
                    cx,
                );
            }
        }
        let users = friends.into_iter().map(|friend| friend.user).collect();
        self.fetch_matrix_avatars(users, cx);
        self.tell_friends(cx);
    }

    fn tell_person(&mut self, id: String, name: &str, text: &str, cx: &mut Context<Self>) {
        let title = self.i18n.section("full-screen", text).replace("{name}", name);
        let message = self.i18n.section("full-screen", "answer_in_community");
        self.announce(
            peligames_desktop::notifications::Notice {
                id,
                target: "info".into(),
                source: Some(title),
                message: Some(message),
                version: String::new(),
                room_id: None,
                event_id: None,
                action: None,
                unread: true,
            },
            cx,
        );
    }

    /// Tells the friends the status of this account, those who are to hear it now.
    pub fn tell_friends(&mut self, cx: &mut Context<Self>) {
        if cfg!(test) || !self.community.session.ready {
            return;
        }
        let due = self.community.friends.book.due(now_ms());
        if due.ask.is_empty() && due.tell.is_empty() {
            return;
        }
        let signal = self.own_signal();
        let host = self.services.clone();
        let before = self.community.friends.tell.take();
        self.community.friends.tell = Some(cx.spawn(async move |this, cx| {
            // In order: the last status is the one that stays.
            if let Some(before) = before {
                before.await;
            }
            let told = cx
                .background_executor()
                .spawn(async move {
                    host.matrix_tell_friends(&due.ask, Signal { ask: true, ..signal.clone() })?;
                    host.matrix_tell_friends(&due.tell, signal)
                })
                .await;
            if told.is_err() {
                let _ = this.update(cx, |shell, _| shell.community.friends.book.not_told());
            }
        }));
    }

    fn own_signal(&self) -> Signal {
        Signal {
            presence: self.matrix_presence_choice(),
            game: self.community.session.last_published_game.clone(),
            ..Default::default()
        }
    }

    /// Invites a friend to the voice channel where this account is.
    pub fn invite_to_current_call(&mut self, user: String, cx: &mut Context<Self>) {
        let Some((room, _)) = self.current_voice_channel() else {
            return;
        };
        let name = self.community.display_name(&user);
        let signal = Signal { call: Some(room), ..self.own_signal() };
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let sent = cx
                .background_executor()
                .spawn(async move { host.matrix_tell_friends(&[user], signal) })
                .await;
            let _ = this.update(cx, |shell, cx| match sent {
                Ok(()) => {
                    let message = shell.i18n.section("full-screen", "call_invited");
                    shell.push_notice("info", Some(&name), message, None, cx);
                }
                Err(error) => shell.push_notice("error", Some(&name), error, None, cx),
            });
        })
        .detach();
    }

    /// Enters the call of a friendship, or the channel that a friend invited to.
    pub fn enter_friend_call(&mut self, room: String, cx: &mut Context<Self>) {
        self.community.friends.book.answered_call(&room);
        if self.community.temporary.book.get(&room).is_some() {
            self.enter_temporary_room(room, cx);
        } else {
            self.join_matrix_voice(room, cx);
        }
    }
}
