//! The voice rooms that anyone of the community opens and that end when everybody leaves. The
//! rules are in the core; the screens only show and ask.
use super::{call::VoicePhase, channels::CommunityRoom};
use crate::{navigation::Route, state::Shell};
use gpui::*;
use peligames_desktop::matrix::{
    Notice, PREMIUM_ROOM, ROOM, RoomInfo, TemporaryBook, TemporaryNews, TemporaryRoom,
    VOICE_ROOM_TYPES, chat::now_ms,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// How often the rooms in sight are read again.
const AGAIN: Duration = Duration::from_secs(15);
/// The same while someone is about to enter a new one.
const SOON: Duration = Duration::from_secs(4);
/// How long until the server is asked again about what it did not answer.
const RETRY: Duration = Duration::from_secs(10);
/// In how many rooms of the community a new one is told.
const PLACES: usize = 4;

#[derive(Default)]
pub struct TemporaryState {
    pub book: TemporaryBook,
    opening: Option<(Instant, Task<()>)>,
    closing: HashMap<String, (Instant, Task<()>)>,
    /// Rooms that ended and are still to be dealt with.
    ended: Vec<TemporaryRoom>,
    reading: Option<Task<()>>,
    read_at: Option<Instant>,
    /// Reads again soon the rooms where nobody was yet.
    expecting: Option<Task<()>>,
    /// Looks for what was told before this session.
    looking: Option<Task<()>>,
}

impl TemporaryState {
    pub fn apply(&mut self, news: TemporaryNews) {
        self.ended.extend(self.book.apply(news, now_ms()));
    }

    /// Since when a new room is being opened.
    pub fn opening_since(&self) -> Option<Instant> {
        self.opening.as_ref().map(|(since, _)| *since)
    }

    pub fn closing_since(&self, room: &str) -> Option<Instant> {
        self.closing.get(room).map(|(since, _)| *since)
    }
}

impl Shell {
    /// The temporary rooms with someone inside, the one where this account is among them.
    pub fn temporary_rooms(&self) -> Vec<TemporaryRoom> {
        let session = &self.community.session;
        let me = session.user_id.as_deref();
        let mut rooms: Vec<_> = self
            .community
            .temporary
            .book
            .open()
            .filter(|room| !session.ignored.contains(&room.owner))
            .cloned()
            .collect();
        for room in &mut rooms {
            let here = self.in_voice_of(&room.id);
            if here {
                // The sync tells who is in it sooner.
                room.people = self.others_in_call(&room.id);
            }
            room.people.retain(|user| Some(user.as_str()) != me);
            if here {
                room.people.splice(0..0, me.map(str::to_owned));
            }
        }
        rooms.retain(|room| !room.people.is_empty());
        rooms.sort_by_cached_key(|room| (!self.in_voice_of(&room.id), room.name.to_lowercase()));
        rooms
    }

    /// Whether the call of `room` is the one of this account.
    pub fn in_voice_of(&self, room: &str) -> bool {
        let call = &self.community.call;
        call.voice_phase != VoicePhase::Idle && call.voice_room.as_deref() == Some(room)
    }

    /// Only one room for each person, who is in the community.
    pub fn can_open_temporary_room(&self) -> bool {
        let me = self.community.session.user_id.as_deref();
        let joined = self.community.channels.rooms.get(ROOM).is_some_and(|room| room.info.joined);
        joined && !self.temporary_rooms().iter().any(|room| Some(room.owner.as_str()) == me)
    }

    pub fn can_close_temporary_room(&self, room: &TemporaryRoom) -> bool {
        self.community.session.user_id.as_ref() == Some(&room.owner)
            || self.community.can_create_channels()
    }

    /// Opens a room with this name and enters it.
    pub fn open_temporary_room(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim().to_owned();
        if name.is_empty() || self.community.temporary.opening.is_some() {
            return;
        }
        if cfg!(test) {
            self.temporary_room_opened(name, Ok(("!papo:example.org".into(), vec![])), cx);
            return;
        }
        let host = self.services.clone();
        let (places, called) = (self.places_to_tell(), name.clone());
        let task = cx.spawn(async move |this, cx| {
            let opened = cx
                .background_executor()
                .spawn(async move { host.matrix_open_temporary_room(&called, &places) })
                .await;
            let _ = this.update(cx, |shell, cx| shell.temporary_room_opened(name, opened, cx));
        });
        self.community.temporary.opening = Some((Instant::now(), task));
        cx.notify();
    }

    fn temporary_room_opened(
        &mut self,
        name: String,
        opened: Result<(String, Vec<Notice>), String>,
        cx: &mut Context<Self>,
    ) {
        self.community.temporary.opening = None;
        match opened {
            Ok((room, notices)) => {
                let me = self.community.session.user_id.clone().unwrap_or_default();
                let book = &mut self.community.temporary.book;
                book.opened(room.clone(), me, name, notices, now_ms());
                self.community.channels.naming_temporary = false;
                self.social.update(cx, |social, cx| social.room_opened(cx));
                self.enter_temporary_room(room, cx);
            }
            Err(error) => self.push_notice("error", Some(&name), error, None, cx),
        }
        cx.notify();
    }

    pub fn enter_temporary_room(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(room) = self.community.temporary.book.get(&id) else {
            return;
        };
        let info = RoomInfo {
            room_id: id.clone(),
            name: room.name.clone(),
            room_type: Some(VOICE_ROOM_TYPES[0].into()),
            ..Default::default()
        };
        let entry = self.community.channels.rooms.entry(id.clone()).or_default();
        *entry = CommunityRoom {
            info: RoomInfo { joined: entry.info.joined, ..info },
            temporary: true,
            ..std::mem::take(entry)
        };
        self.join_matrix_voice(id, cx);
    }

    /// Closes the room for everybody.
    pub fn close_temporary_room(&mut self, id: &str, cx: &mut Context<Self>) {
        let temporary = &mut self.community.temporary;
        let Some(room) = temporary.book.get(id).filter(|_| !temporary.closing.contains_key(id))
        else {
            return;
        };
        let (id, name, notices) = (id.to_owned(), room.name.clone(), room.notices.clone());
        if cfg!(test) {
            self.temporary_room_closed(&id, &name, Ok(()), cx);
            return;
        }
        let host = self.services.clone();
        let closing = id.clone();
        let task = cx.spawn(async move |this, cx| {
            let closed = cx
                .background_executor()
                .spawn(async move { host.matrix_close_temporary_room(&notices) })
                .await;
            let _ = this
                .update(cx, |shell, cx| shell.temporary_room_closed(&closing, &name, closed, cx));
        });
        self.community.temporary.closing.insert(id, (Instant::now(), task));
        cx.notify();
    }

    fn temporary_room_closed(
        &mut self,
        id: &str,
        name: &str,
        closed: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        self.community.temporary.closing.remove(id);
        match closed {
            Ok(()) => {
                self.community.temporary.book.end(id);
                if self.in_voice_of(id) {
                    self.leave_matrix_voice(None, cx);
                }
            }
            Err(error) => self.push_notice("error", Some(name), error, None, cx),
        }
        cx.notify();
    }

    /// Does what the last sync left to be done with the temporary rooms.
    pub fn settle_temporary_rooms(&mut self, cx: &mut Context<Self>) {
        for room in std::mem::take(&mut self.community.temporary.ended) {
            if self.in_voice_of(&room.id) {
                let message = self.i18n.section("social", "room_closed");
                self.push_notice("info", Some(&room.name), message, None, cx);
                self.leave_matrix_voice(None, cx);
            }
        }
        self.leave_forgotten_rooms(cx);
        if cfg!(test) {
            return;
        }
        self.look_for_temporary_rooms(cx);
        self.read_temporary_rooms(false, cx);
    }

    /// Reads again who is in the rooms. The ones that the person is about to see are read `now`.
    pub fn read_temporary_rooms(&mut self, now: bool, cx: &mut Context<Self>) {
        let sees = now || self.social.read(cx).is_open() || self.route == Route::Community;
        let me = self.community.session.user_id.clone().unwrap_or_default();
        if !cfg!(test) {
            self.expect_someone(cx);
        }
        let temporary = &self.community.temporary;
        let pause = if temporary.expecting.is_some() { SOON / 2 } else { AGAIN };
        let recent = temporary.read_at.is_some_and(|at| at.elapsed() < pause);
        if cfg!(test) || temporary.reading.is_some() || recent && !now {
            return;
        }
        let mut rooms = temporary.book.to_inspect(sees, &me);
        // The sync already tells about the one where this account is.
        rooms.retain(|room| !self.in_voice_of(room));
        if rooms.is_empty() {
            return;
        }
        let host = self.services.clone();
        self.community.temporary.read_at = Some(Instant::now());
        self.community.temporary.reading = Some(cx.spawn(async move |this, cx| {
            let read = cx
                .background_executor()
                .spawn(async move {
                    let read = |room: String| {
                        // Without an answer the room stays as it was.
                        let found = host.matrix_inspect_temporary_room(&room).ok()?;
                        Some((room, found))
                    };
                    rooms.into_iter().filter_map(read).collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.community.temporary.reading = None;
                for (room, found) in read {
                    if shell.in_voice_of(&room) {
                        continue;
                    }
                    let ended = shell.community.temporary.book.inspected(&room, found, now_ms());
                    shell.withdraw_notices(ended, cx);
                }
                shell.ensure_matrix_avatars_and_media(cx);
                cx.notify();
            });
        }));
    }

    /// A room is told before who opened it enters, so it is read until someone is there.
    fn expect_someone(&mut self, cx: &mut Context<Self>) {
        let temporary = &mut self.community.temporary;
        if temporary.expecting.is_some() || !temporary.book.expects_someone(now_ms()) {
            return;
        }
        temporary.expecting = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SOON).await;
            let _ = this.update(cx, |shell, cx| {
                shell.community.temporary.expecting = None;
                shell.read_temporary_rooms(false, cx);
            });
        }));
    }

    /// Finds the rooms that were opened before this session.
    fn look_for_temporary_rooms(&mut self, cx: &mut Context<Self>) {
        let known = !self.community.channels.hierarchy_rooms.is_empty();
        if !known || self.community.temporary.looking.is_some() {
            return;
        }
        let host = self.services.clone();
        let mut places = self.places_to_tell();
        self.community.temporary.looking = Some(cx.spawn(async move |this, cx| {
            while !places.is_empty() {
                let host = host.clone();
                let (news, silent) = cx
                    .background_executor()
                    .spawn(async move { host.matrix_find_temporary_rooms(&places) })
                    .await;
                let applied = this.update(cx, |shell, cx| {
                    shell.community.temporary.apply(news);
                    shell.community.temporary.read_at = None;
                    shell.settle_temporary_rooms(cx);
                });
                if applied.is_err() {
                    return;
                }
                places = silent;
                if !places.is_empty() {
                    cx.background_executor().timer(RETRY).await;
                }
            }
        }));
    }

    /// Where the community is told about a room: where more people are comes first.
    fn places_to_tell(&self) -> Vec<String> {
        let rooms = &self.community.channels.room_list;
        let mut rooms: Vec<_> = rooms
            .iter()
            .filter(|room| {
                room.joined && !room.is_voice() && !room.encrypted && room.room_id != PREMIUM_ROOM
            })
            .collect();
        rooms.sort_by_key(|room| !room.is_gallery());
        let rooms = rooms.into_iter().map(|room| room.room_id.clone());
        std::iter::once(ROOM.to_owned()).chain(rooms).take(PLACES).collect()
    }

    /// The call in `room` ended for this account, which also leaves a temporary room.
    pub(super) fn leave_temporary_room(&mut self, room: &str, cx: &mut Context<Self>) {
        let known = self.community.channels.rooms.get(room);
        if !known.is_some_and(|known| known.temporary) {
            return;
        }
        let others = self.others_in_call(room);
        self.community.channels.rooms.remove(room);
        self.community.channels.rebuild_room_list();
        let ended = self.community.temporary.book.left(room, others);
        self.withdraw_notices(ended, cx);
        if cfg!(test) {
            return;
        }
        let (host, room) = (self.services.clone(), room.to_owned());
        cx.background_executor()
            .spawn(async move {
                let _ = host.matrix_leave_temporary_room(&room);
            })
            .detach();
    }

    /// Leaves the rooms where this account stayed after the launcher fell or went to another call.
    fn leave_forgotten_rooms(&mut self, cx: &mut Context<Self>) {
        if self.community.temporary.opening.is_some() {
            return;
        }
        let Some(me) = self.community.session.user_id.clone() else {
            return;
        };
        let rooms = self.community.channels.rooms.values();
        let forgotten: Vec<_> = rooms
            .filter(|room| room.temporary && room.info.joined)
            .map(|room| room.info.room_id.clone())
            // The account may be in the call from another computer.
            .filter(|id| !self.in_voice_of(id) && !self.is_in_call(id, &me))
            .collect();
        for room in forgotten {
            self.leave_temporary_room(&room, cx);
        }
    }

    fn is_in_call(&self, room: &str, user: &str) -> bool {
        let now = now_ms();
        self.community.channels.rooms.get(room).is_some_and(|room| {
            room.call_members.iter().any(|call| call.user_id == user && call.expires_at_ms > now)
        })
    }

    /// Who is in the call of `id` besides this account.
    fn others_in_call(&self, id: &str) -> Vec<String> {
        let me = self.community.session.user_id.as_ref();
        // Until the first sync of the room only what was read of it is known.
        let synced = self.community.channels.rooms.get(id).filter(|room| !room.members.is_empty());
        let mut others: Vec<_> = match synced {
            Some(room) => {
                let now = now_ms();
                let calls = room.call_members.iter().filter(|call| call.expires_at_ms > now);
                calls.map(|call| call.user_id.clone()).collect()
            }
            None => {
                let room = self.community.temporary.book.get(id);
                room.map(|room| room.people.clone()).unwrap_or_default()
            }
        };
        others.retain(|user| Some(user) != me);
        others.sort_unstable();
        others.dedup();
        others
    }

    /// Who opened a room takes its notices back when it ends.
    fn withdraw_notices(&mut self, ended: Option<TemporaryRoom>, cx: &mut Context<Self>) {
        let me = self.community.session.user_id.as_ref();
        let Some(room) = ended.filter(|room| Some(&room.owner) == me) else {
            return;
        };
        if cfg!(test) || room.notices.is_empty() {
            return;
        }
        let host = self.services.clone();
        cx.background_executor()
            .spawn(async move {
                let _ = host.matrix_close_temporary_room(&room.notices);
            })
            .detach();
    }
}
