//! Every achievement, in the order of the trophy room.
use super::Deed;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    Legendary,
}

impl Rarity {
    pub const ALL: [Self; 4] = [Self::Common, Self::Rare, Self::Epic, Self::Legendary];

    /// How much a trophy counts for the level of who has it.
    pub fn weight(self) -> u32 {
        [1, 2, 4, 8][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    FirstSteps,
    Games,
    Community,
    Workshop,
    Secret,
}

impl Category {
    pub const ALL: [Self; 5] =
        [Self::FirstSteps, Self::Games, Self::Community, Self::Workshop, Self::Secret];
}

/// What stands on the pedestal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Drawing {
    Power,
    Cartridge,
    Stack,
    Controller,
    Balloon,
    Heart,
    Puzzle,
    Camera,
    Moon,
    Brush,
    Star,
    Flame,
    Screen,
    Compass,
    Picture,
    Coin,
    Crown,
    Clock,
    Bolt,
    Flask,
    Headset,
    Person,
    Plug,
    Firework,
    Toolbox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Achievement {
    /// It names the texts and is written in the record: never changes.
    pub id: &'static str,
    pub category: Category,
    pub rarity: Rarity,
    pub drawing: Drawing,
    pub deed: Deed,
    pub goal: u64,
}

impl Achievement {
    /// Nobody knows what it asks for before having it.
    pub fn secret(&self) -> bool {
        self.category == Category::Secret
    }
}

pub fn find(id: &str) -> Option<&'static Achievement> {
    ALL.iter().find(|achievement| achievement.id == id)
}

const fn one(
    id: &'static str,
    category: Category,
    rarity: Rarity,
    drawing: Drawing,
    deed: Deed,
    goal: u64,
) -> Achievement {
    Achievement { id, category, rarity, drawing, deed, goal }
}

/// The pages that `Deed::VisitPage` counts.
const PAGES: u64 = 9;

pub const ALL: &[Achievement] = {
    use Category::*;
    use Rarity::*;
    &[
        one("press_start", FirstSteps, Common, Drawing::Power, Deed::OpenLauncher, 1),
        one("new_look", FirstSteps, Common, Drawing::Brush, Deed::ChangeLook, 1),
        one("big_screen", FirstSteps, Common, Drawing::Screen, Deed::FullScreen, 1),
        one("favorite", FirstSteps, Common, Drawing::Star, Deed::Favorite, 1),
        one("explorer", FirstSteps, Rare, Drawing::Compass, Deed::VisitPage, PAGES),
        one("week", FirstSteps, Epic, Drawing::Flame, Deed::DayInARow, 7),
        one("month", FirstSteps, Legendary, Drawing::Flame, Deed::DayInARow, 30),
        one("first_cartridge", Games, Common, Drawing::Cartridge, Deed::GamesInLibrary, 1),
        one("player_one", Games, Common, Drawing::Controller, Deed::PlayGame, 1),
        one("own_cover", Games, Common, Drawing::Picture, Deed::ChangeCover, 1),
        one("arcade", Games, Rare, Drawing::Coin, Deed::PlayGame, 10),
        one("full_shelf", Games, Rare, Drawing::Stack, Deed::GamesInLibrary, 25),
        one("rental", Games, Rare, Drawing::Cartridge, Deed::DifferentGame, 10),
        one("pastime", Games, Rare, Drawing::Clock, Deed::HoursPlayed, 10),
        one("marathon", Games, Epic, Drawing::Controller, Deed::PlayGame, 50),
        one("collector", Games, Epic, Drawing::Stack, Deed::GamesInLibrary, 100),
        one("veteran", Games, Epic, Drawing::Clock, Deed::HoursPlayed, 100),
        one("arcade_legend", Games, Legendary, Drawing::Crown, Deed::PlayGame, 250),
        one("matrix", Community, Common, Drawing::Person, Deed::EnterMatrix, 1),
        one("discord", Community, Common, Drawing::Plug, Deed::LinkDiscord, 1),
        one("first_post", Community, Common, Drawing::Camera, Deed::Post, 1),
        one("first_comment", Community, Rare, Drawing::Balloon, Deed::Comment, 1),
        one("first_like", Community, Rare, Drawing::Heart, Deed::Like, 1),
        one("first_call", Community, Rare, Drawing::Headset, Deed::Call, 1),
        one("photographer", Community, Epic, Drawing::Camera, Deed::Post, 10),
        one("golden_heart", Community, Epic, Drawing::Heart, Deed::Like, 25),
        one("rare_part", Workshop, Common, Drawing::Puzzle, Deed::Addons, 1),
        one("cheat_code", Workshop, Rare, Drawing::Bolt, Deed::PlayWithMods, 1),
        one("toolbox", Workshop, Rare, Drawing::Toolbox, Deed::Addons, 5),
        one("mad_scientist", Workshop, Epic, Drawing::Flask, Deed::PlayWithMods, 25),
        one("night_owl", Secret, Rare, Drawing::Moon, Deed::PlayAtDawn, 1),
        one("blow_cartridge", Secret, Rare, Drawing::Cartridge, Deed::HoldCover, 1),
        one("continue", Secret, Rare, Drawing::Coin, Deed::ComeBack, 1),
        one("new_year", Secret, Epic, Drawing::Firework, Deed::NewYear, 1),
        one("thirty_lives", Secret, Epic, Drawing::Heart, Deed::SecretCode, 1),
        one("legendary_pelican", FirstSteps, Legendary, Drawing::Star, Deed::Trophies, 35),
    ]
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn each_one_has_a_name_of_its_own_and_can_be_reached() {
        let names: BTreeSet<_> = ALL.iter().map(|achievement| achievement.id).collect();
        assert_eq!(names.len(), ALL.len());
        assert!(ALL.iter().all(|achievement| achievement.goal > 0));
        let last = find("legendary_pelican").unwrap();
        assert_eq!(last.goal as usize, ALL.len() - 1, "it asks for all the others");
    }
}
