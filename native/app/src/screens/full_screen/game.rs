//! What the mode knows of the chosen game and what can be asked for it.
use super::FullScreen;
use crate::screens::library::{cover_mods::Button, play_state::PlayState};
use gpui::App;
use peligames_desktop::{game_details::Metadata, library::LibraryGame};

pub(super) const PLAY: &str = "full-screen-play";
/// Plays with the mods of an add-on, in the games that have them.
pub(super) const MODS: &str = "full-screen-mods";
pub(super) const FAVORITE: &str = "full-screen-favorite";
/// Takes the place of `PLAY` when something has to be solved first.
pub(super) const MORE: &str = "full-screen-more";
pub(super) const DETAILS: &str = "full-screen-details";

/// What is drawn of the game, already read from the shell.
pub(super) struct Page {
    pub game: LibraryGame,
    pub state: PlayState,
    pub label: String,
    pub mods: Option<Button>,
    pub elapsed: Option<String>,
    pub played: String,
    pub failure: Option<String>,
    pub reduced: bool,
    /// The time of the animations of the window.
    pub clock: f64,
}

impl FullScreen {
    pub(super) fn set_metadata(&mut self, identity: &str, metadata: Metadata) {
        if let Some(card) = self.card.as_mut().filter(|card| card.identity == identity) {
            card.metadata = Some(metadata);
        }
    }

    /// The game of the turned card or, without one, the one in focus.
    pub(super) fn chosen_game(&self) -> Option<String> {
        match self.card() {
            Some(card) => Some(card.identity.clone()),
            None => self.library.focused_game(),
        }
    }

    /// `None` when the game is no longer in the library.
    pub(super) fn page_of(
        &self,
        identity: &str,
        metadata: Option<&Metadata>,
        cx: &App,
    ) -> Option<Page> {
        let shell = self.shell.upgrade()?;
        let s = shell.read(cx);
        let game = s.games[s.game_index(identity)?].clone();
        let state = s.play_state(&game, metadata);
        let history = Some(s.library_played(&game)).filter(|played| !played.is_empty());
        let history = history.unwrap_or_else(|| s.i18n.modern("neverPlayed"));
        Some(Page {
            label: state.label(&s.i18n),
            mods: s.cover_mods(&game),
            elapsed: s.library_execution.formatted_elapsed(game.id()),
            played: history,
            failure: s.library_execution.failure(game.id()).map(str::to_owned),
            reduced: s.preferences.reduce_motion,
            clock: s.motion_time(),
            state,
            game,
        })
    }

    /// What Enter does on the button of the mods now, for the hints.
    pub(super) fn mods_hint(&self, cx: &App) -> Option<&'static str> {
        let card = self.card()?;
        let button = self.page_of(&card.identity, card.metadata.as_ref(), cx)?.mods?;
        button.enabled.then_some(if button.running { "stop" } else { "play" })
    }

    /// What Enter does on the play button now, for the hints.
    pub(super) fn play_hint(&self, cx: &App) -> Option<&'static str> {
        let card = self.card()?;
        let state = self.page_of(&card.identity, card.metadata.as_ref(), cx)?.state;
        if !state.actionable() {
            None
        } else if state.preparing() {
            Some("cancel")
        } else {
            Some(if state.active { "stop" } else { "play" })
        }
    }
}
