//! What an add-on offers on the covers of the library: starting a game its own way.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// The method that asks for it. Services without it answer with an error, and nothing is shown.
pub const COVERS_METHOD: &str = "native.covers";

const MAX_LABEL: usize = 40;
const MAX_ID: usize = 256;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CoversRequest {
    pub language: String,
    pub games: Vec<CoverGame>,
}

/// A game of the library.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CoverGame {
    pub id: String,
    #[serde(default)]
    pub directory: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Covers {
    pub actions: Vec<CoverAction>,
}

/// A button on the cover of one game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoverAction {
    /// The `id` of the game in the request.
    pub game: String,
    /// The `id` that `native.action` receives.
    pub action: String,
    pub label: String,
    /// The game is open and the button closes it.
    #[serde(default)]
    pub running: bool,
}

impl CoverAction {
    /// Whether it can be drawn on a cover.
    pub fn is_valid(&self) -> bool {
        let short = |text: &str, limit: usize| {
            !text.trim().is_empty() && text.chars().count() <= limit && !text.contains(char::is_control)
        };
        short(&self.label, MAX_LABEL) && short(&self.action, MAX_ID)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_needs_a_short_label_and_an_action() {
        let action = CoverAction {
            game: "one".into(),
            action: "play".into(),
            label: "With mods".into(),
            running: false,
        };
        assert!(action.is_valid());
        assert!(!CoverAction { label: " ".into(), ..action.clone() }.is_valid());
        assert!(!CoverAction { label: "x".repeat(41), ..action.clone() }.is_valid());
        assert!(!CoverAction { label: "two\nlines".into(), ..action.clone() }.is_valid());
        assert!(!CoverAction { action: String::new(), ..action }.is_valid());
    }
}
