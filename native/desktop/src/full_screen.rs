//! What the person chose for the full-screen mode.
pub mod picture;

use serde::{Deserialize, Serialize};

/// Something at the top of the mode, with what it shows under it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Title {
    Games,
    Favorites,
    Community,
    /// The games of one origin, by the name that the filter of the library gives it.
    Store(String),
}

const STORE: &str = "store:";

impl From<String> for Title {
    fn from(name: String) -> Self {
        match name.as_str() {
            "games" => Self::Games,
            "favorites" => Self::Favorites,
            // It had only the friends before.
            "community" | "friends" => Self::Community,
            _ => Self::Store(name.strip_prefix(STORE).unwrap_or(&name).to_owned()),
        }
    }
}

impl From<Title> for String {
    fn from(title: Title) -> Self {
        match title {
            Title::Games => "games".into(),
            Title::Favorites => "favorites".into(),
            Title::Community => "community".into(),
            Title::Store(name) => format!("{STORE}{name}"),
        }
    }
}

/// What is seen behind the games.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Background {
    /// The picture of the game in focus.
    #[default]
    Game,
    /// Only what the theme has.
    Theme,
    /// A picture of the person.
    Picture,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    titles: Vec<Title>,
    pub background: Background,
    /// Whether the controller writes with the letters on the screen. Without them the person uses
    /// another keyboard, such as the one of the Steam Deck.
    pub letters: bool,
    /// Whether the launcher opens in the mode.
    pub at_start: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self { titles: Self::STANDARD.to_vec(), background: Background::default(), letters: true, at_start: false }
    }
}

impl Preferences {
    pub const STANDARD: [Title; 3] = [Title::Games, Title::Favorites, Title::Community];

    /// Never empty: there is always something to show.
    pub fn titles(&self) -> &[Title] {
        if self.titles.is_empty() { &Self::STANDARD } else { &self.titles }
    }

    pub fn is_standard(&self) -> bool {
        self.titles() == Self::STANDARD
    }

    pub fn restore(&mut self) {
        self.titles = Self::STANDARD.to_vec();
    }

    pub fn add(&mut self, title: Title) {
        self.titles = self.titles().to_vec();
        if !self.titles.contains(&title) {
            self.titles.push(title);
        }
    }

    /// The last title stays.
    pub fn remove(&mut self, title: &Title) {
        self.titles = self.titles().to_vec();
        if self.titles.len() > 1 {
            self.titles.retain(|other| other != title);
        }
    }

    /// Puts it one place closer to the beginning.
    pub fn advance(&mut self, title: &Title) {
        self.titles = self.titles().to_vec();
        if let Some(index) = self.titles.iter().position(|other| other == title)
            && index > 0
        {
            self.titles.swap(index - 1, index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Preferences, Title};

    #[test]
    fn titles_are_added_ordered_removed_and_remembered() {
        let mut chosen: Preferences = serde_json::from_str("{}").unwrap();
        assert!(chosen.is_standard());
        let steam = Title::Store("Steam".into());
        chosen.add(steam.clone());
        chosen.add(steam.clone());
        chosen.advance(&steam);
        chosen.remove(&Title::Community);
        assert_eq!(chosen.titles(), [Title::Games, Title::Favorites, steam.clone()]);
        let saved = serde_json::to_string(&chosen).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&saved).unwrap(), chosen);
        for title in [Title::Games, Title::Favorites, steam.clone()] {
            chosen.remove(&title);
        }
        assert_eq!(chosen.titles(), [steam], "there is always one");
        chosen.restore();
        assert!(chosen.is_standard());
        let before: Preferences =
            serde_json::from_str(r#"{"titles":["games","favorites","friends"]}"#).unwrap();
        assert!(before.is_standard(), "the friends are now part of the community");
        let empty: Preferences = serde_json::from_str(r#"{"titles":[]}"#).unwrap();
        assert!(empty.is_standard());
    }
}
