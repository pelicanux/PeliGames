//! Which temporary rooms there are, from the notices and from what each room says.
use super::{Found, Notice, TemporaryNews};
use std::collections::{BTreeMap, BTreeSet};

/// How long an empty room may take until someone enters it: who opened it is still on the way.
const EMPTY_MS: i64 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemporaryRoom {
    pub id: String,
    pub owner: String,
    /// Empty until the room itself is read.
    pub name: String,
    pub people: Vec<String>,
    pub notices: Vec<Notice>,
    /// When it was last known to have someone, or when it was first heard of.
    alive_ms: i64,
}

#[derive(Default)]
pub struct TemporaryBook {
    rooms: BTreeMap<String, TemporaryRoom>,
    /// They do not come back when a notice of them arrives late.
    over: BTreeSet<String>,
}

impl TemporaryBook {
    /// Returns the rooms that ended.
    pub fn apply(&mut self, news: TemporaryNews, now: i64) -> Vec<TemporaryRoom> {
        for opening in news.opened {
            if self.over.contains(&opening.room) {
                continue;
            }
            let room = self.rooms.entry(opening.room.clone()).or_insert_with(|| TemporaryRoom {
                id: opening.room,
                owner: opening.owner.clone(),
                name: String::new(),
                people: vec![],
                notices: vec![],
                alive_ms: now,
            });
            // Nobody speaks for the room of someone else.
            if room.owner == opening.owner && !room.notices.contains(&opening.notice) {
                room.notices.push(opening.notice);
            }
        }
        let withdrawn = |room: &&TemporaryRoom| {
            room.notices.iter().any(|notice| news.withdrawn.contains(notice))
        };
        let ended: Vec<_> =
            self.rooms.values().filter(withdrawn).map(|room| room.id.clone()).collect();
        ended.iter().filter_map(|room| self.end(room)).collect()
    }

    /// This account has just opened a room.
    pub fn opened(
        &mut self,
        id: String,
        owner: String,
        name: String,
        notices: Vec<Notice>,
        now: i64,
    ) {
        let people = vec![owner.clone()];
        let room = TemporaryRoom { id: id.clone(), owner, name, people, notices, alive_ms: now };
        self.rooms.insert(id, room);
    }

    /// Takes in what the room says, or that it does not exist. Returns it when that ends it.
    pub fn inspected(&mut self, id: &str, found: Option<Found>, now: i64) -> Option<TemporaryRoom> {
        let room = self.rooms.get_mut(id)?;
        let Some(found) = found.filter(|found| found.owner == room.owner) else {
            return self.end(id);
        };
        room.name = found.name;
        room.people = found.people;
        if !room.people.is_empty() {
            room.alive_ms = now;
        }
        if now - room.alive_ms > EMPTY_MS { self.end(id) } else { None }
    }

    /// This account left the call, where `people` still are. Returns the room when that ends it.
    pub fn left(&mut self, id: &str, people: Vec<String>) -> Option<TemporaryRoom> {
        if people.is_empty() {
            return self.end(id);
        }
        self.rooms.get_mut(id)?.people = people;
        None
    }

    pub fn end(&mut self, id: &str) -> Option<TemporaryRoom> {
        let room = self.rooms.remove(id)?;
        self.over.insert(room.id.clone());
        Some(room)
    }

    pub fn get(&self, id: &str) -> Option<&TemporaryRoom> {
        self.rooms.get(id)
    }

    /// The rooms with someone inside.
    pub fn open(&self) -> impl Iterator<Item = &TemporaryRoom> {
        self.rooms.values().filter(|room| !room.name.is_empty() && !room.people.is_empty())
    }

    /// Whether a room was just opened and who opened it is still to enter it.
    pub fn expects_someone(&self, now: i64) -> bool {
        self.rooms
            .values()
            .any(|room| room.people.is_empty() && now - room.alive_ms <= EMPTY_MS)
    }

    /// The rooms to be read: all when the person `sees` them, or else only the ones where nobody
    /// was yet and those of `me`, who takes their notices back.
    pub fn to_inspect(&self, sees: bool, me: &str) -> Vec<String> {
        let rooms = self.rooms.values();
        rooms
            .filter(|room| sees || room.people.is_empty() || room.owner == me)
            .map(|room| room.id.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{super::Opening, *};

    const ANA: &str = "@ana:x";
    const BIA: &str = "@bia:x";
    const ROOM: &str = "!voz:x";

    fn notice(event: &str) -> Notice {
        Notice { place: "!geral:x".into(), event: event.into() }
    }

    fn opened(owner: &str, event: &str) -> TemporaryNews {
        let opening = Opening { room: ROOM.into(), owner: owner.into(), notice: notice(event) };
        TemporaryNews { opened: vec![opening], withdrawn: vec![] }
    }

    fn with(people: &[&str]) -> Option<Found> {
        let people = people.iter().map(|user| user.to_string()).collect();
        Some(Found { name: "Papo".into(), owner: ANA.into(), people })
    }

    #[test]
    fn a_room_is_seen_while_someone_is_inside_and_ends_a_little_after() {
        let mut book = TemporaryBook::default();
        assert!(book.apply(opened(ANA, "$1"), 0).is_empty());
        assert_eq!(book.open().count(), 0, "nobody knows yet what it is");
        assert_eq!(book.to_inspect(false, BIA), [ROOM]);

        // Read before who opened it enters: it is read again soon.
        assert_eq!(book.inspected(ROOM, with(&[]), 500), None);
        assert_eq!(book.to_inspect(false, BIA), [ROOM]);
        assert!(book.expects_someone(500) && !book.expects_someone(90_000));

        assert_eq!(book.inspected(ROOM, with(&[ANA, BIA]), 1_000), None);
        assert_eq!(book.open().next().unwrap().people, [ANA, BIA]);
        assert!(book.to_inspect(false, BIA).is_empty() && !book.expects_someone(1_000));
        assert_eq!(book.to_inspect(false, ANA), [ROOM]);

        assert_eq!(book.inspected(ROOM, with(&[]), 30_000), None);
        assert_eq!(book.open().count(), 0);
        assert_eq!(book.inspected(ROOM, with(&[]), 62_000).unwrap().notices, [notice("$1")]);
        book.apply(opened(ANA, "$2"), 63_000);
        assert!(book.get(ROOM).is_none(), "a late notice does not bring it back");
    }

    #[test]
    fn taking_the_notice_back_closes_the_room() {
        let mut book = TemporaryBook::default();
        book.apply(opened(ANA, "$1"), 0);
        let other = TemporaryNews { withdrawn: vec![notice("$9")], ..Default::default() };
        assert!(book.apply(other, 1).is_empty());
        let news = TemporaryNews { withdrawn: vec![notice("$1")], ..Default::default() };
        assert_eq!(book.apply(news, 1).len(), 1);
    }

    #[test]
    fn nobody_speaks_for_the_room_of_someone_else() {
        let mut book = TemporaryBook::default();
        book.apply(opened(BIA, "$1"), 0);
        assert!(book.inspected(ROOM, with(&[ANA]), 1).is_some());

        let mut book = TemporaryBook::default();
        book.apply(opened(ANA, "$1"), 0);
        book.apply(opened(BIA, "$2"), 0);
        assert_eq!(book.get(ROOM).unwrap().notices, [notice("$1")]);
    }

    #[test]
    fn the_last_one_to_leave_ends_it() {
        let mut book = TemporaryBook::default();
        book.opened(ROOM.into(), ANA.into(), "Papo".into(), vec![], 0);
        assert_eq!(book.open().count(), 1);
        assert_eq!(book.left(ROOM, vec![BIA.into()]), None);
        assert!(book.left(ROOM, vec![]).is_some());
    }
}
