//! Friends over Matrix: a friendship is a private room of two people that both accepted.
//!
//! `book` keeps who is who from what each sync brings, `signal` is what friends tell each other
//! about their status, and `rooms` asks, accepts and ends friendships on the server.
mod book;
mod rooms;
mod signal;

pub use book::{Book, CallInvite, Friend, Stage, Tell};
pub use rooms::{add_friend, leave_friend};
pub use signal::{Signal, tell_status};

use super::chat::{list, user_valid};
use serde_json::Value;

/// The type of the room of a friendship, which the invitation already shows.
pub const ROOM_TYPE: &str = "io.github.pelicanux.peligames.friendship";

/// Whether an account has someone behind it. The bridges to other networks make accounts for the
/// people there, which never answer an invitation: their names begin with the sign that servers
/// keep for that, and one server has nothing else.
pub fn is_person(user: &str) -> bool {
    let Some((name, server)) = user.trim_start_matches('@').split_once(':') else {
        return false;
    };
    !name.starts_with('_') && server != "t2bot.io"
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Membership {
    Joined,
    Invited,
    Left,
}

/// What a sync says about a room that may be of a friendship.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomNews {
    pub room: String,
    /// Whether it is one, when the sync says so.
    pub friendship: Option<bool>,
    /// Who invites this account to it.
    pub inviter: Option<String>,
    /// The other people.
    pub members: Vec<(String, Membership)>,
}

/// The part of a sync that belongs to the friends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FriendNews {
    pub rooms: Vec<RoomNews>,
    pub left: Vec<String>,
    pub signals: Vec<(String, Signal)>,
}

impl FriendNews {
    pub fn read(sync: &Value, me: &str) -> Self {
        let rooms = |kind: &str| sync["rooms"][kind].as_object().into_iter().flatten();
        let joined = rooms("join").map(|(room, content)| {
            let state = list(&content["state"]["events"]).iter();
            let changes = list(&content["timeline"]["events"])
                .iter()
                .filter(|event| event.get("state_key").is_some());
            room_news(room, state.chain(changes), me, false)
        });
        let invited = rooms("invite").map(|(room, content)| {
            room_news(room, list(&content["invite_state"]["events"]).iter(), me, true)
        });
        Self {
            rooms: joined.chain(invited).collect(),
            left: rooms("leave").map(|(room, _)| room.clone()).collect(),
            signals: list(&sync["to_device"]["events"]).iter().filter_map(Signal::read).collect(),
        }
    }
}

fn room_news<'a>(
    room: &str,
    events: impl Iterator<Item = &'a Value>,
    me: &str,
    invitation: bool,
) -> RoomNews {
    let mut news =
        RoomNews { room: room.to_owned(), friendship: None, inviter: None, members: vec![] };
    for event in events {
        let key = event["state_key"].as_str().unwrap_or_default();
        match event["type"].as_str() {
            Some("m.room.create") => {
                news.friendship = Some(event["content"]["type"] == ROOM_TYPE);
            }
            Some("m.room.member") if key == me => {
                let sender = event["sender"].as_str().filter(|sender| user_valid(sender));
                if invitation && event["content"]["membership"] == "invite" {
                    news.inviter = sender.map(str::to_owned);
                }
            }
            Some("m.room.member") if user_valid(key) => {
                let membership = match event["content"]["membership"].as_str() {
                    Some("join") => Membership::Joined,
                    Some("invite") => Membership::Invited,
                    _ => Membership::Left,
                };
                news.members.push((key.to_owned(), membership));
            }
            _ => {}
        }
    }
    news
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ME: &str = "@me:matrix.org";
    const ANA: &str = "@ana:matrix.org";

    #[test]
    fn an_invitation_says_who_sent_it_and_that_it_is_of_a_friendship() {
        let sync = json!({ "rooms": { "invite": { "!a:x": { "invite_state": { "events": [
            { "type": "m.room.create", "state_key": "", "sender": ANA, "content": { "type": ROOM_TYPE } },
            { "type": "m.room.member", "state_key": ANA, "sender": ANA, "content": { "membership": "join" } },
            { "type": "m.room.member", "state_key": ME, "sender": ANA, "content": { "membership": "invite" } }
        ] } } } } });
        let news = FriendNews::read(&sync, ME);
        assert_eq!(news.rooms.len(), 1);
        assert_eq!(news.rooms[0].friendship, Some(true));
        assert_eq!(news.rooms[0].inviter.as_deref(), Some(ANA));
    }

    #[test]
    fn who_is_only_in_another_network_cannot_be_a_friend() {
        assert!(is_person(ANA) && is_person("@ana_b:casa.example"));
        for other in ["@_discord_123:t2bot.io", "@telegram_9:t2bot.io", "@_irc_ana:casa.example"] {
            assert!(!is_person(other), "{other}");
        }
    }

    #[test]
    fn a_change_in_the_timeline_comes_after_the_state() {
        let member = |membership: &str| json!({ "type": "m.room.member", "state_key": ANA, "sender": ANA, "content": { "membership": membership } });
        let sync = json!({ "rooms": { "join": { "!a:x": {
            "state": { "events": [member("invite")] },
            "timeline": { "events": [member("join")] }
        } }, "leave": { "!b:x": {} } } });
        let news = FriendNews::read(&sync, ME);
        assert_eq!(news.rooms[0].friendship, None);
        assert_eq!(news.rooms[0].members.last(), Some(&(ANA.into(), Membership::Joined)));
        assert_eq!(news.left, ["!b:x"]);
    }
}
