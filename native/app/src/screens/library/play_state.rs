//! What the play button of a game can do now, for every screen that has one.
use super::*;
use crate::i18n::Translations;
use peligames_desktop::game_details::Metadata;

/// Top and bottom colors of the button while it plays, loads and stops.
pub(crate) const PLAY_FILLS: [(u32, u32); 3] = [
    (0x159b79, 0x087b67),
    (0xf7d04e, 0xd99f23),
    (0xe8475a, 0xa92438),
];

/// Why a game that is not open cannot be started from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Obstacle {
    /// Copies use the game as their base; it must stay as it is.
    Reserved,
    /// Another launcher owns it and does not tell how to start it.
    NotLaunchable,
    /// Steam does not have the launch options of the profile yet.
    SteamSetup,
    /// An installation or a change in the library is running.
    Busy,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlayState {
    pub active: bool,
    pub running: bool,
    pub stopping: bool,
    pub reserved: bool,
    pub launchable: bool,
    pub busy: bool,
    pub steam_pending: bool,
}

impl PlayState {
    /// Being prepared, before the game itself opens.
    pub fn preparing(&self) -> bool {
        self.active && !self.running && !self.stopping
    }

    pub fn obstacle(&self) -> Option<Obstacle> {
        if self.active || self.stopping {
            None
        } else if self.reserved {
            Some(Obstacle::Reserved)
        } else if !self.launchable {
            Some(Obstacle::NotLaunchable)
        } else if self.steam_pending {
            Some(Obstacle::SteamSetup)
        } else {
            self.busy.then_some(Obstacle::Busy)
        }
    }

    /// Whether pressing the button does something.
    pub fn actionable(&self) -> bool {
        !self.stopping && self.obstacle().is_none()
    }

    pub fn label(&self, i18n: &Translations) -> String {
        if self.stopping {
            i18n.section("gameExecution", "stopping")
        } else if self.preparing() {
            i18n.section("gameExecution", "loading")
        } else if self.active {
            i18n.section("gameExecution", "cancel")
        } else {
            i18n.modern("play")
        }
    }

    pub fn icon(&self) -> &'static str {
        if self.running || self.stopping {
            "library-stop"
        } else if self.preparing() {
            "close"
        } else {
            "details-play"
        }
    }
}

impl Shell {
    /// `metadata` is the one of `game`, once it is read.
    pub(crate) fn play_state(&self, game: &LibraryGame, metadata: Option<&Metadata>) -> PlayState {
        let execution = &self.library_execution;
        let mods = self.library_runtime.mods.status(game.id());
        let open = matches!(mods, Some("running" | "stopping"));
        PlayState {
            active: execution.is_active(game.id()) || open,
            running: execution.is_running(game.id()) || open,
            stopping: execution.is_stopping(game.id()) || mods == Some("stopping"),
            reserved: metadata.is_some_and(|metadata| metadata.copy.reserved()),
            launchable: game.is_launchable(),
            // What an add-on is starting has no way to be stopped yet.
            busy: self.installation_busy
                || self.library_mutation_busy()
                || mods == Some("loading"),
            steam_pending: metadata.is_some_and(|metadata| metadata.steam_pending),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Obstacle, PlayState};
    use crate::i18n::Translations;

    const READY: PlayState = PlayState {
        active: false,
        running: false,
        stopping: false,
        reserved: false,
        launchable: true,
        busy: false,
        steam_pending: false,
    };

    #[test]
    fn every_state_has_its_label_and_only_some_can_be_pressed() {
        let i18n = Translations::new("pt-BR");
        let preparing = PlayState { active: true, ..READY };
        let running = PlayState { running: true, ..preparing };
        let stopping = PlayState { stopping: true, ..running };
        for (state, label, actionable) in [
            (READY, "Jogar", true),
            (preparing, "Carregando…", true),
            (running, "Parar", true),
            (stopping, "Encerrando…", false),
        ] {
            assert_eq!(state.label(&i18n), label);
            assert_eq!(state.actionable(), actionable, "{label}");
        }
    }

    #[test]
    fn an_obstacle_blocks_the_start_but_never_the_stop() {
        for (state, obstacle) in [
            (PlayState { reserved: true, busy: true, ..READY }, Obstacle::Reserved),
            (PlayState { launchable: false, ..READY }, Obstacle::NotLaunchable),
            (PlayState { steam_pending: true, ..READY }, Obstacle::SteamSetup),
            (PlayState { busy: true, ..READY }, Obstacle::Busy),
        ] {
            assert_eq!(state.obstacle(), Some(obstacle));
            assert!(!state.actionable());
            let open = PlayState { active: true, ..state };
            assert_eq!(open.obstacle(), None);
            assert!(open.actionable());
        }
    }
}
