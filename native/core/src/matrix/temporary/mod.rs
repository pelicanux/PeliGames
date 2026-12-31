//! Voice rooms that any member opens and that end when everybody leaves.
//!
//! The room belongs to the account of who opened it and is in no list of the server: a notice in
//! the rooms of the community tells about it, and it is over once the notice is taken back or
//! nobody is in the call. `book` keeps which ones there are and `rooms` talks with the server.
mod book;
mod rooms;

pub use book::{TemporaryBook, TemporaryRoom};
pub use rooms::{
    close_temporary_room, find_temporary_rooms, inspect_temporary_room, leave_temporary_room,
    open_temporary_room,
};

use super::chat::{
    VOICE_ROOM_TYPES, channel_name, list, parse_call_member_event, user_valid, valid_id,
};
use serde_json::Value;
use std::collections::BTreeSet;

/// What the creation of a temporary room has, and no other room.
const MARK: &str = "io.github.pelicanux.peligames.temporary";
/// The notice about one, which other programs do not show.
const NOTICE: &str = "io.github.pelicanux.peligames.voice_room";

/// A message in a room of the community.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub place: String,
    pub event: String,
}

/// Someone tells that a room was opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    pub room: String,
    pub owner: String,
    pub notice: Notice,
}

/// The part of a sync that belongs to the temporary rooms.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TemporaryNews {
    pub opened: Vec<Opening>,
    /// What was taken back, which may be any message.
    pub withdrawn: Vec<Notice>,
}

impl TemporaryNews {
    pub fn read(sync: &Value) -> Self {
        let mut news = Self::default();
        for (place, content) in sync["rooms"]["join"].as_object().into_iter().flatten() {
            news.read_events(place, list(&content["timeline"]["events"]));
        }
        news
    }

    fn read_events(&mut self, place: &str, events: &[Value]) {
        for event in events {
            let notice = |id: &Value| {
                let event = id.as_str()?.to_owned();
                Some(Notice { place: place.to_owned(), event })
            };
            match event["type"].as_str() {
                Some(NOTICE) => self.opened.extend(opening(event, notice(&event["event_id"]))),
                Some("m.room.redaction") => {
                    // Newer versions of the rooms have it inside the content.
                    let target = [&event["redacts"], &event["content"]["redacts"]];
                    self.withdrawn.extend(target.into_iter().find_map(notice));
                }
                _ => {}
            }
        }
    }
}

/// `None` for a notice that was taken back, whose content is empty.
fn opening(event: &Value, notice: Option<Notice>) -> Option<Opening> {
    let room = event["content"]["room"].as_str().filter(|room| valid_id(room, '!'))?;
    let owner = event["sender"].as_str().filter(|owner| user_valid(owner))?;
    Some(Opening { room: room.to_owned(), owner: owner.to_owned(), notice: notice? })
}

/// What a room says about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub owner: String,
    /// Who is in the call.
    pub people: Vec<String>,
}

/// Whether the event that created a room says that it is temporary.
pub fn is_temporary(creation: &Value) -> bool {
    creation["content"][MARK] == true
}

/// Reads the state of a room. `None` when it is not a temporary one.
fn found(state: &[Value], now: i64) -> Option<Found> {
    let of = |kind: &'static str| state.iter().filter(move |event| event["type"] == kind);
    let creation = of("m.room.create").next().filter(|event| is_temporary(event))?;
    let kind = creation["content"]["type"].as_str()?;
    let owner = creation["sender"].as_str().filter(|_| VOICE_ROOM_TYPES.contains(&kind))?;
    let name = of("m.room.name").next()?["content"]["name"].as_str()?;
    let inside: BTreeSet<_> = of("m.room.member")
        .filter(|event| event["content"]["membership"] == "join")
        .filter_map(|event| event["state_key"].as_str())
        .collect();
    let calls = state.iter().filter_map(|event| parse_call_member_event(event, now));
    // Who fell and left the room may still be in the call for a while.
    let people: BTreeSet<_> = calls
        .flat_map(|(_, calls)| calls)
        .map(|call| call.user_id)
        .filter(|user| inside.contains(user.as_str()))
        .collect();
    Some(Found {
        name: channel_name(name).ok()?,
        owner: owner.to_owned(),
        people: people.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ANA: &str = "@ana:matrix.org";
    const NOW: i64 = 1_800_000_000_000;

    fn state(mark: bool, membership: &str, sent: i64) -> Vec<Value> {
        let key = format!("_{ANA}_AAA_m.call");
        vec![
            json!({ "type": "m.room.create", "state_key": "", "sender": ANA,
                "content": { "type": "org.matrix.msc3417.call", MARK: mark } }),
            json!({ "type": "m.room.name", "state_key": "", "content": { "name": "Bate-papo" } }),
            json!({ "type": "m.room.member", "state_key": ANA, "sender": ANA,
                "content": { "membership": membership } }),
            json!({ "type": "org.matrix.msc3401.call.member", "state_key": key, "sender": ANA,
                "origin_server_ts": sent, "content": { "application": "m.call", "call_id": "",
                "device_id": "AAA", "expires": 90_000,
                "foci_preferred": [], "focus_active": { "type": "livekit" } } }),
        ]
    }

    #[test]
    fn notices_and_what_was_taken_back_are_read_from_a_sync() {
        let sync = json!({ "rooms": { "join": { "!geral:x": { "timeline": { "events": [
            { "type": NOTICE, "event_id": "$a", "sender": ANA, "content": { "room": "!voz:x" } },
            { "type": NOTICE, "event_id": "$b", "sender": ANA, "content": {} },
            { "type": "m.room.redaction", "event_id": "$c", "redacts": "$old" },
            { "type": "m.room.redaction", "event_id": "$d", "content": { "redacts": "$new" } }
        ] } } } } });
        let news = TemporaryNews::read(&sync);
        let notice = |event: &str| Notice { place: "!geral:x".into(), event: event.into() };
        let opening = Opening { room: "!voz:x".into(), owner: ANA.into(), notice: notice("$a") };
        assert_eq!(news.opened, [opening]);
        assert_eq!(news.withdrawn, [notice("$old"), notice("$new")]);
    }

    #[test]
    fn a_room_tells_who_is_in_its_call() {
        let room = found(&state(true, "join", NOW), NOW).unwrap();
        assert_eq!((room.name.as_str(), room.owner.as_str()), ("Bate-papo", ANA));
        assert_eq!(room.people, [ANA]);
        for (membership, sent) in [("leave", NOW), ("join", NOW - 100_000)] {
            assert!(found(&state(true, membership, sent), NOW).unwrap().people.is_empty());
        }
    }

    #[test]
    fn a_common_voice_channel_is_not_a_temporary_room() {
        assert_eq!(found(&state(false, "join", NOW), NOW), None);
    }
}
