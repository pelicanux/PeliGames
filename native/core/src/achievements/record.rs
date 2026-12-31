//! What was already done, as it is kept in the disk.
use super::{ALL, Achievement, Deed};
use crate::paths::layout;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const FILE: &str = "library/achievements.json";
/// Days without the launcher after which who opens it is coming back.
const AWAY: i64 = 30;

/// A day in the calendar of the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    /// Days since 1970, where the person is.
    pub number: i64,
    pub first_of_year: bool,
    pub hour: u8,
}

impl Day {
    pub fn now() -> Self {
        let seconds = now() as i64;
        let mut time = unsafe { std::mem::zeroed::<libc::tm>() };
        // SAFETY: both pointers are to values of this function.
        if unsafe { libc::localtime_r(&seconds, &mut time) }.is_null() {
            return Self { number: seconds / 86_400, first_of_year: false, hour: 12 };
        }
        Self {
            number: (seconds + time.tm_gmtoff).div_euclid(86_400),
            first_of_year: time.tm_yday == 0,
            hour: time.tm_hour as u8,
        }
    }

    pub fn dawn(&self) -> bool {
        self.hour < 5
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// The names are texts so that what a newer launcher wrote is not lost by an older one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    counts: BTreeMap<String, u64>,
    /// The things that count only once each.
    seen: BTreeMap<String, BTreeSet<String>>,
    /// When each trophy was won, in seconds since 1970.
    earned: BTreeMap<String, u64>,
    last_day: Option<i64>,
    streak: u64,
}

impl Record {
    /// A file that cannot be understood is kept aside, and the record begins again.
    pub fn read(root: &Path) -> Result<Self, String> {
        let path = layout::join(root, FILE);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default());
            }
            Err(error) => return Err(error.to_string()),
        };
        match serde_json::from_slice(&bytes) {
            Ok(record) => Ok(record),
            Err(_) => {
                std::fs::rename(&path, aside(&path)).map_err(|error| error.to_string())?;
                Ok(Self::default())
            }
        }
    }

    pub fn save(&self, root: &Path) -> Result<(), String> {
        let path = layout::join(root, FILE);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|error| error.to_string())?;
        peligames_mod_config::write_atomic(&path, &text)
    }

    pub fn count(&self, deed: Deed) -> u64 {
        match deed {
            Deed::Trophies => {
                ALL.iter().filter(|other| other.deed != Deed::Trophies && self.has(other)).count()
                    as u64
            }
            _ => self.counts.get(deed.key()).copied().unwrap_or(0),
        }
    }

    pub fn has(&self, achievement: &Achievement) -> bool {
        self.earned.contains_key(achievement.id)
    }

    /// When it was won, in seconds since 1970.
    pub fn earned_at(&self, achievement: &Achievement) -> Option<u64> {
        self.earned.get(achievement.id).copied()
    }

    /// From 0 to 1.
    pub fn progress(&self, achievement: &Achievement) -> f32 {
        if self.has(achievement) {
            return 1.;
        }
        (self.count(achievement.deed) as f32 / achievement.goal as f32).min(1.)
    }

    /// One more time. Returns what was won with it.
    pub fn add(&mut self, deed: Deed) -> Vec<&'static Achievement> {
        *self.counts.entry(deed.key().into()).or_default() += 1;
        self.settle()
    }

    /// One more, if `thing` had not been counted yet.
    pub fn add_new(&mut self, deed: Deed, thing: &str) -> Vec<&'static Achievement> {
        let seen = self.seen.entry(deed.key().into()).or_default();
        if !seen.insert(thing.to_owned()) {
            return Vec::new();
        }
        let count = seen.len() as u64;
        self.counts.insert(deed.key().into(), count);
        self.settle()
    }

    /// There are `amount` now. Fewer than before takes nothing back.
    pub fn reach(&mut self, deed: Deed, amount: u64) -> Vec<&'static Achievement> {
        if amount <= self.count(deed) {
            return Vec::new();
        }
        self.counts.insert(deed.key().into(), amount);
        self.settle()
    }

    /// The launcher was opened or is still open on `day`.
    pub fn open_on(&mut self, day: Day) -> Vec<&'static Achievement> {
        let gone = self.last_day.map(|last| day.number - last);
        if gone == Some(0) {
            return Vec::new();
        }
        let mut won = Vec::new();
        self.streak = if gone == Some(1) { self.streak + 1 } else { 1 };
        self.last_day = Some(day.number);
        won.extend(self.reach(Deed::DayInARow, self.streak));
        if gone.is_some_and(|days| days >= AWAY) {
            won.extend(self.add(Deed::ComeBack));
        }
        if day.first_of_year {
            won.extend(self.add(Deed::NewYear));
        }
        won
    }

    fn settle(&mut self) -> Vec<&'static Achievement> {
        let mut won = Vec::new();
        // Again while there is something new: the last one asks for all the others.
        while let Some(next) =
            ALL.iter().find(|one| !self.has(one) && self.count(one.deed) >= one.goal)
        {
            self.earned.insert(next.id.into(), now());
            won.push(next);
        }
        won
    }

    pub fn trophies(&self) -> usize {
        ALL.iter().filter(|achievement| self.has(achievement)).count()
    }

    /// The level, from 1, and how much of the way to the next one is done, from 0 to 1.
    pub fn level(&self) -> (usize, f32) {
        let weight = |achievement: &Achievement| achievement.rarity.weight();
        let have: u32 = ALL.iter().filter(|one| self.has(one)).map(weight).sum();
        let whole: u32 = ALL.iter().map(weight).sum();
        // Each level asks for more than the one before.
        let start = |level: usize| whole as f32 * (level as f32 / LEVELS as f32).powf(1.6);
        let level = (0..LEVELS).rev().find(|level| have as f32 >= start(*level)).unwrap_or(0);
        if level + 1 == LEVELS {
            let left = whole as f32 - start(level);
            return (LEVELS, ((have as f32 - start(level)) / left).min(1.));
        }
        let (from, to) = (start(level), start(level + 1));
        (level + 1, (have as f32 - from) / (to - from))
    }

    /// The best of `won`, to stand for all of them.
    pub fn best(won: &[&'static Achievement]) -> Option<&'static Achievement> {
        won.iter().copied().max_by_key(|one| one.rarity)
    }
}

pub const LEVELS: usize = 7;

fn aside(path: &Path) -> PathBuf {
    let free = |number: usize| path.with_file_name(format!("achievements-damaged-{number}.json"));
    (1..).map(free).find(|path| !path.exists()).unwrap_or_else(|| free(0))
}

#[cfg(test)]
mod tests {
    use super::{super::find, *};

    fn day(number: i64) -> Day {
        Day { number, first_of_year: false, hour: 12 }
    }

    fn names(won: Vec<&'static Achievement>) -> Vec<&'static str> {
        won.iter().map(|one| one.id).collect()
    }

    #[test]
    fn a_trophy_is_won_once_and_when_the_goal_is_reached() {
        let mut record = Record::default();
        assert_eq!(names(record.add(Deed::PlayGame)), ["player_one"]);
        for _ in 0..8 {
            assert!(record.add(Deed::PlayGame).is_empty());
        }
        let arcade = find("arcade").unwrap();
        assert!((record.progress(arcade) - 0.9).abs() < 0.001 && !record.has(arcade));
        assert_eq!(names(record.add(Deed::PlayGame)), ["arcade"]);
        assert!(record.add(Deed::PlayGame).is_empty() && record.earned_at(arcade).is_some());
    }

    #[test]
    fn a_library_that_shrinks_and_a_game_opened_again_change_nothing() {
        let mut record = Record::default();
        assert_eq!(
            names(record.reach(Deed::GamesInLibrary, 30)),
            ["first_cartridge", "full_shelf"]
        );
        assert!(record.reach(Deed::GamesInLibrary, 3).is_empty());
        assert_eq!(record.count(Deed::GamesInLibrary), 30);
        record.add_new(Deed::DifferentGame, "a");
        record.add_new(Deed::DifferentGame, "a");
        assert_eq!(record.count(Deed::DifferentGame), 1);
    }

    #[test]
    fn days_in_a_row_end_when_one_is_missed() {
        let mut record = Record::default();
        for number in 100..106 {
            assert!(record.open_on(day(number)).is_empty());
            assert!(record.open_on(day(number)).is_empty(), "the same day counts once");
        }
        assert_eq!(names(record.open_on(day(106))), ["week"]);
        assert!(record.open_on(day(108)).is_empty());
        assert_eq!(record.streak, 1);
        assert_eq!(names(record.open_on(day(108 + AWAY))), ["continue"]);
        let new_year = Day { first_of_year: true, ..day(200) };
        assert_eq!(names(record.open_on(new_year)), ["continue", "new_year"][1..]);
    }

    #[test]
    fn the_last_one_comes_with_all_the_others() {
        let mut record = Record::default();
        assert_eq!(record.level(), (1, 0.));
        let mut last = Vec::new();
        for one in ALL.iter().filter(|one| one.deed != Deed::Trophies) {
            last = record.reach(one.deed, one.goal);
        }
        assert_eq!(names(last).last(), Some(&"legendary_pelican"));
        assert_eq!((record.trophies(), record.level()), (ALL.len(), (LEVELS, 1.)));
    }

    #[test]
    fn it_is_the_same_when_read_again_and_a_damaged_file_is_kept() {
        let root =
            std::env::temp_dir().join(format!("peligames-trophies-{}", uuid::Uuid::new_v4()));
        assert_eq!(Record::read(&root).unwrap(), Record::default());
        let mut record = Record::default();
        record.add(Deed::OpenLauncher);
        record.open_on(day(9));
        record.save(&root).unwrap();
        assert_eq!(Record::read(&root).unwrap(), record);
        let path = layout::join(&root, FILE);
        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(Record::read(&root).unwrap(), Record::default());
        assert_eq!(
            std::fs::read_to_string(aside(&path).with_file_name("achievements-damaged-1.json"))
                .unwrap(),
            "{ broken"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
