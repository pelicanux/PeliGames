//! Who the friends are and how each one is, from what the syncs bring. It also says who is to be
//! told about the status of this account, and when.
use super::{FriendNews, Membership, RoomNews, Signal};
use crate::matrix::chat::{MatrixPresence, parse_game_activity_name};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// How often friends hear from each other, and for how long what they said is valid.
const BEAT_MS: i64 = 2 * 60_000;
const FRESH_MS: i64 = 5 * 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// This account asked, and waits.
    Asked,
    /// The other one asked.
    Received,
    Friends,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Friend {
    pub user: String,
    pub room: String,
    pub stage: Stage,
    pub presence: MatrixPresence,
    pub game: Option<String>,
}

/// An invitation to a voice channel, received from `user`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallInvite {
    pub user: String,
    pub room: String,
}

/// Who is to be told the status. An answer is asked to the first ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tell {
    pub ask: Vec<String>,
    pub tell: Vec<String>,
}

struct Bond {
    user: String,
    stage: Stage,
}

struct Heard {
    signal: Signal,
    at: i64,
}

#[derive(Default)]
pub struct Book {
    /// By room.
    bonds: BTreeMap<String, Bond>,
    heard: HashMap<String, Heard>,
    calls: HashMap<String, (String, i64)>,
    /// Who still has to be asked for a status, and who asked for the one of this account.
    ask: BTreeSet<String>,
    answer: BTreeSet<String>,
    changed: bool,
    told_at: Option<i64>,
}

impl Book {
    /// Takes the news of a sync. Returns the rooms that the other person left, which are of no
    /// friendship anymore, and the calls that friends have just invited to.
    pub fn apply(&mut self, news: FriendNews, now: i64) -> (Vec<String>, Vec<CallInvite>) {
        for room in news.left {
            self.bonds.remove(&room);
        }
        let ended = news.rooms.into_iter().filter_map(|room| self.settle(room)).collect();
        let mut calls = vec![];
        for (user, signal) in news.signals {
            // Only friends are heard, and not what waited for this launcher to open.
            if !self.is_friend(&user) || now - signal.sent_ms >= FRESH_MS {
                continue;
            }
            if signal.ask {
                self.answer.insert(user.clone());
            }
            if let Some(room) = signal.call.clone() {
                self.calls.insert(user.clone(), (room.clone(), now));
                calls.push(CallInvite { user: user.clone(), room });
            }
            self.heard.insert(user, Heard { signal, at: now });
        }
        (ended, calls)
    }

    /// Returns the room when the friendship in it ended.
    fn settle(&mut self, news: RoomNews) -> Option<String> {
        if !self.bonds.contains_key(&news.room) && news.friendship != Some(true) {
            return None;
        }
        if let Some(user) = news.inviter {
            self.bonds.insert(news.room, Bond { user, stage: Stage::Received });
            return None;
        }
        for (user, membership) in news.members {
            // The room has two people: who came later is not part of the friendship.
            if self.bonds.get(&news.room).is_some_and(|bond| bond.user != user) {
                continue;
            }
            let stage = match membership {
                Membership::Joined => Stage::Friends,
                Membership::Invited => Stage::Asked,
                Membership::Left => {
                    self.bonds.remove(&news.room);
                    self.forget(&user);
                    return Some(news.room);
                }
            };
            if stage == Stage::Friends && !self.is_friend(&user) {
                self.ask.insert(user.clone());
            }
            self.bonds.insert(news.room.clone(), Bond { user, stage });
        }
        None
    }

    fn forget(&mut self, user: &str) {
        if !self.is_friend(user) {
            self.heard.remove(user);
            self.calls.remove(user);
            self.ask.remove(user);
            self.answer.remove(user);
        }
    }

    pub fn is_friend(&self, user: &str) -> bool {
        self.stage(user) == Some(Stage::Friends)
    }

    fn stage(&self, user: &str) -> Option<Stage> {
        self.bonds.values().filter(|bond| bond.user == user).map(|bond| bond.stage).max()
    }

    /// The invitation was sent, which the next sync will also say.
    pub fn asked(&mut self, room: String, user: String) {
        self.bonds.entry(room).or_insert(Bond { user, stage: Stage::Asked });
    }

    pub fn accepted(&mut self, room: &str) {
        if let Some(bond) = self.bonds.get_mut(room) {
            bond.stage = Stage::Friends;
            self.ask.insert(bond.user.clone());
        }
    }

    pub fn ended(&mut self, room: &str) {
        if let Some(bond) = self.bonds.remove(room) {
            self.forget(&bond.user);
        }
    }

    /// Everyone, once each. What a friend says comes before `presence`, the one of the server.
    pub fn people(
        &self,
        now: i64,
        presence: impl Fn(&str) -> Option<(MatrixPresence, Option<String>)>,
    ) -> Vec<Friend> {
        let mut people: BTreeMap<&str, (&String, Stage)> = BTreeMap::new();
        for (room, bond) in &self.bonds {
            let known = people.entry(&bond.user).or_insert((room, bond.stage));
            if bond.stage > known.1 {
                *known = (room, bond.stage);
            }
        }
        let person = |(user, (room, stage)): (&str, (&String, Stage))| {
            let (presence, game) = if stage == Stage::Friends {
                self.status(user, now, &presence)
            } else {
                Default::default()
            };
            Friend { user: user.to_owned(), room: room.clone(), stage, presence, game }
        };
        people.into_iter().map(person).collect()
    }

    fn status(
        &self,
        user: &str,
        now: i64,
        presence: impl Fn(&str) -> Option<(MatrixPresence, Option<String>)>,
    ) -> (MatrixPresence, Option<String>) {
        let (presence, game) = match self.heard.get(user).filter(|heard| now - heard.at < FRESH_MS)
        {
            Some(heard) => (heard.signal.presence, heard.signal.game.clone()),
            None => {
                let (presence, message) = presence(user).unwrap_or_default();
                (presence, message.as_deref().and_then(parse_game_activity_name))
            }
        };
        (presence, game.filter(|_| presence != MatrixPresence::Offline))
    }

    /// The voice channel that `user` invited to, while the invitation is recent.
    pub fn call_from(&self, user: &str, now: i64) -> Option<&str> {
        let (room, at) = self.calls.get(user)?;
        (now - at < FRESH_MS).then_some(room.as_str())
    }

    pub fn answered_call(&mut self, room: &str) {
        self.calls.retain(|_, (invited, _)| invited != room);
    }

    /// The status of this account is another one now.
    pub fn status_changed(&mut self) {
        self.changed = true;
    }

    /// Who is to be told now. After a long silence, as when the computer slept, everyone is
    /// asked again.
    pub fn due(&mut self, now: i64) -> Tell {
        let silence = self.told_at.map(|at| now - at);
        if silence.is_none_or(|silence| silence >= FRESH_MS) {
            let friends = self.bonds.values().filter(|bond| bond.stage == Stage::Friends);
            self.ask.extend(friends.map(|bond| bond.user.clone()));
        }
        let beat = silence.is_none_or(|silence| silence >= BEAT_MS);
        let mut tell = std::mem::take(&mut self.answer);
        if beat || std::mem::take(&mut self.changed) {
            let near = self.heard.iter().filter(|(_, heard)| now - heard.at < FRESH_MS);
            tell.extend(near.map(|(user, _)| user.clone()));
        }
        if beat {
            self.told_at = Some(now);
        }
        let ask = std::mem::take(&mut self.ask);
        Tell { tell: tell.difference(&ask).cloned().collect(), ask: ask.into_iter().collect() }
    }

    /// Nobody was reached: everyone is asked again when there is a connection.
    pub fn not_told(&mut self) {
        self.told_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANA: &str = "@ana:x";
    const BIA: &str = "@bia:x";
    const NOW: i64 = 10_000_000;

    fn room(name: &str, friendship: Option<bool>, members: &[(&str, Membership)]) -> FriendNews {
        let members = members.iter().map(|(user, stage)| (user.to_string(), *stage)).collect();
        let news = RoomNews { room: name.into(), friendship, inviter: None, members };
        FriendNews { rooms: vec![news], ..Default::default() }
    }

    fn says(user: &str, signal: Signal) -> FriendNews {
        FriendNews { signals: vec![(user.into(), signal)], ..Default::default() }
    }

    fn online(game: Option<&str>, sent_ms: i64) -> Signal {
        let game = game.map(str::to_owned);
        Signal { presence: MatrixPresence::Online, game, sent_ms, ..Default::default() }
    }

    fn with(friends: &[&str]) -> Book {
        let mut book = Book::default();
        for user in friends {
            let members = [(*user, Membership::Joined)];
            book.apply(room(&format!("!{user}"), Some(true), &members), NOW);
        }
        book
    }

    fn stages(book: &Book) -> Vec<(String, Stage)> {
        book.people(NOW, |_| None).into_iter().map(|friend| (friend.user, friend.stage)).collect()
    }

    #[test]
    fn a_friendship_goes_from_the_invitation_to_its_end() {
        let mut book = Book::default();
        book.apply(room("!other", Some(false), &[(BIA, Membership::Joined)]), NOW);
        book.apply(room("!unknown", None, &[(BIA, Membership::Joined)]), NOW);
        assert!(stages(&book).is_empty(), "the other rooms are not friendships");

        book.apply(room("!a", Some(true), &[(ANA, Membership::Invited)]), NOW);
        assert_eq!(stages(&book), [(ANA.into(), Stage::Asked)]);
        book.apply(room("!a", None, &[(ANA, Membership::Joined)]), NOW);
        assert_eq!(stages(&book), [(ANA.into(), Stage::Friends)]);
        book.apply(room("!a", None, &[(BIA, Membership::Joined)]), NOW);
        assert_eq!(stages(&book), [(ANA.into(), Stage::Friends)], "nobody else enters it");
        let (ended, _) = book.apply(room("!a", None, &[(ANA, Membership::Left)]), NOW);
        assert_eq!(ended, ["!a"]);
        assert!(stages(&book).is_empty());
    }

    #[test]
    fn an_invitation_received_is_accepted_or_leaves() {
        let mut news = room("!a", Some(true), &[(ANA, Membership::Joined)]);
        news.rooms[0].inviter = Some(ANA.into());
        let mut book = Book::default();
        book.apply(news.clone(), NOW);
        assert_eq!(stages(&book), [(ANA.into(), Stage::Received)]);
        book.accepted("!a");
        assert!(book.is_friend(ANA));
        assert_eq!(book.due(NOW).ask, [ANA]);

        let mut book = Book::default();
        book.apply(news, NOW);
        book.apply(FriendNews { left: vec!["!a".into()], ..Default::default() }, NOW);
        assert!(stages(&book).is_empty());
    }

    #[test]
    fn what_a_friend_says_is_valid_for_a_while_and_only_if_it_is_a_friend() {
        let mut book = with(&[ANA]);
        book.apply(says(ANA, online(Some("Hades"), NOW)), NOW);
        book.apply(says(BIA, online(None, NOW)), NOW);
        assert!(!book.heard.contains_key(BIA));
        let ana = |book: &Book, now| book.people(now, |_| None).remove(0);
        assert_eq!(ana(&book, NOW).game.as_deref(), Some("Hades"));
        assert_eq!(ana(&book, NOW + FRESH_MS).presence, MatrixPresence::Offline);
        assert_eq!(ana(&book, NOW + FRESH_MS).game, None);

        let server =
            |_: &str| Some((MatrixPresence::Idle, Some("Jogando Celeste · PeliGames".to_owned())));
        let friend = book.people(NOW + FRESH_MS, server).remove(0);
        assert_eq!(
            (friend.presence, friend.game.as_deref()),
            (MatrixPresence::Idle, Some("Celeste"))
        );

        let mut book = with(&[ANA]);
        book.apply(says(ANA, online(None, NOW - FRESH_MS)), NOW);
        assert_eq!(ana(&book, NOW).presence, MatrixPresence::Offline, "it waited for too long");
    }

    #[test]
    fn everyone_is_asked_at_first_and_then_only_who_is_there_is_told() {
        let mut book = with(&[ANA, BIA]);
        assert_eq!(book.due(NOW), Tell { ask: vec![ANA.into(), BIA.into()], tell: vec![] });
        assert_eq!(book.due(NOW + 1), Tell::default());
        book.apply(says(ANA, Signal { ask: true, ..online(None, NOW) }), NOW);
        assert_eq!(book.due(NOW + 2).tell, [ANA], "it asked");
        assert_eq!(book.due(NOW + 3), Tell::default());
        book.status_changed();
        assert_eq!(book.due(NOW + 4).tell, [ANA]);
        assert_eq!(book.due(NOW + BEAT_MS), Tell { ask: vec![], tell: vec![ANA.into()] });

        let later = NOW + BEAT_MS + FRESH_MS;
        assert_eq!(book.due(later).ask.len(), 2, "the computer slept");
        book.not_told();
        assert_eq!(book.due(later + 1).ask.len(), 2, "nothing arrived");
    }

    #[test]
    fn an_invitation_to_a_call_lasts_until_it_is_answered_or_old() {
        let mut book = with(&[ANA]);
        let call = Signal { call: Some("!voice".into()), ..online(None, NOW) };
        let (_, calls) = book.apply(says(ANA, call), NOW);
        assert_eq!(calls, [CallInvite { user: ANA.into(), room: "!voice".into() }]);
        assert_eq!(book.call_from(ANA, NOW), Some("!voice"));
        assert_eq!(book.call_from(ANA, NOW + FRESH_MS), None);
        book.answered_call("!voice");
        assert_eq!(book.call_from(ANA, NOW), None);
    }
}
