//! The achievements of who uses the launcher: what was done, how much is left and when each
//! trophy was won. Everything stays in this computer.
mod catalog;
mod record;

pub use catalog::{ALL, Achievement, Category, Drawing, Rarity, find};
pub use record::{Day, LEVELS, Record};

/// Something that a person does and an achievement counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deed {
    OpenLauncher,
    /// Opening it on the first day of a year.
    NewYear,
    /// Opening it again after a month away.
    ComeBack,
    /// Days in a row with the launcher open.
    DayInARow,
    ChangeLook,
    FullScreen,
    Favorite,
    /// Each different page.
    VisitPage,
    ChangeCover,
    /// Games in the library at the same time.
    GamesInLibrary,
    /// Hours of all the games of the library.
    HoursPlayed,
    PlayGame,
    /// Each different game that was opened.
    DifferentGame,
    PlayWithMods,
    /// Between midnight and five in the morning.
    PlayAtDawn,
    /// Starting a game by holding its cover.
    HoldCover,
    /// Add-ons installed at the same time.
    Addons,
    EnterMatrix,
    LinkDiscord,
    Post,
    Comment,
    Like,
    Call,
    /// The code of the old games, in the trophy room.
    SecretCode,
    /// The trophies, but for the one of having them all.
    Trophies,
}

impl Deed {
    /// How it is written in the record.
    fn key(self) -> &'static str {
        match self {
            Self::OpenLauncher => "open-launcher",
            Self::NewYear => "new-year",
            Self::ComeBack => "come-back",
            Self::DayInARow => "days-in-a-row",
            Self::ChangeLook => "change-look",
            Self::FullScreen => "full-screen",
            Self::Favorite => "favorite",
            Self::VisitPage => "pages",
            Self::ChangeCover => "change-cover",
            Self::GamesInLibrary => "games-in-library",
            Self::HoursPlayed => "hours-played",
            Self::PlayGame => "play-game",
            Self::DifferentGame => "different-games",
            Self::PlayWithMods => "play-with-mods",
            Self::PlayAtDawn => "play-at-dawn",
            Self::HoldCover => "hold-cover",
            Self::Addons => "addons",
            Self::EnterMatrix => "enter-matrix",
            Self::LinkDiscord => "link-discord",
            Self::Post => "post",
            Self::Comment => "comment",
            Self::Like => "like",
            Self::Call => "call",
            Self::SecretCode => "secret-code",
            Self::Trophies => "trophies",
        }
    }
}
