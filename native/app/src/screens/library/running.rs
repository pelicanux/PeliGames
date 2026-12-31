//! The games that are open now, started by the launcher or, with their mods, by an add-on.
use super::*;
use std::time::Duration;

/// Said in the captions and in the title bar, as `12:34` or `1:02:03`.
pub(super) fn clock(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// One of the games that are open, or on the way to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunningGame {
    pub index: usize,
    /// A text of `gameExecution`.
    pub status: &'static str,
    pub elapsed: Option<String>,
}

impl RunningGame {
    pub fn can_stop(&self) -> bool {
        // An add-on that is starting a game cannot be interrupted.
        !matches!(self.status, "stopping" | "loading")
    }

    /// How long it has been open or, before and after that, what is happening.
    pub fn progress(&self, i18n: &crate::i18n::Translations) -> String {
        self.elapsed.clone().unwrap_or_else(|| i18n.section("gameExecution", self.status))
    }
}

impl Shell {
    /// What a game is doing, as a text of `gameExecution`. `None` while it is closed.
    pub(crate) fn game_status(&self, id: &str) -> Option<&'static str> {
        let launched = self.library_execution.display_status(id);
        launched.or_else(|| self.library_runtime.mods.status(id))
    }

    /// Whether an add-on has it open, and not the launcher.
    pub(crate) fn open_with_mods(&self, id: &str) -> bool {
        self.library_execution.display_status(id).is_none()
            && self.library_runtime.mods.status(id).is_some()
    }

    pub(crate) fn game_elapsed(&self, id: &str) -> Option<String> {
        let launched = self.library_execution.formatted_elapsed(id);
        launched.or_else(|| self.library_runtime.mods.elapsed(id).map(clock))
    }

    /// The state of the game with the time that it is open for.
    pub(crate) fn status_caption(&self, id: &str) -> Option<String> {
        let label = self.i18n.section("gameExecution", self.game_status(id)?);
        Some(match self.game_elapsed(id) {
            Some(elapsed) => format!("{label} · {elapsed}"),
            None => label,
        })
    }

    pub(crate) fn running_games(&self) -> Vec<RunningGame> {
        let games = self.games.iter().enumerate();
        games
            .filter_map(|(index, game)| {
                Some(RunningGame {
                    index,
                    status: self.game_status(game.id())?,
                    elapsed: self.game_elapsed(game.id()),
                })
            })
            .collect()
    }
}

/// What the indicators say: the names, that go round, and what stays beside them.
pub(crate) struct Summary {
    pub names: String,
    pub progress: Option<String>,
}

impl Shell {
    /// `None` without an open game.
    pub(crate) fn running_summary(&self) -> Option<Summary> {
        let games = self.running_games();
        let name = |game: &RunningGame| self.games[game.index].info.name.clone();
        Some(match games.as_slice() {
            [] => return None,
            [game] => Summary { names: name(game), progress: Some(game.progress(&self.i18n)) },
            several => {
                let each = several.iter().map(|game| {
                    format!("{} {}", self.i18n.section("gameExecution", game.status), name(game))
                });
                Summary { names: each.collect::<Vec<_>>().join("   /   "), progress: None }
            }
        })
    }
}

/// The line around the picture of a game that is open.
pub(crate) fn running_frame(radius: impl Into<Corners<Pixels>>, scale: f32, cx: &App) -> Div {
    let radius = radius.into();
    let accent = Hsla::from(rgb(palette(cx).accent));
    let mut frame = div()
        .debug_selector(|| "running-frame".into())
        .absolute()
        .inset_0()
        .border(px(2. * scale))
        .border_color(accent);
    let corners = &mut frame.style().corner_radii;
    corners.top_left = Some(radius.top_left.into());
    corners.top_right = Some(radius.top_right.into());
    corners.bottom_left = Some(radius.bottom_left.into());
    corners.bottom_right = Some(radius.bottom_right.into());
    frame
}

/// The light around it. It belongs behind the picture, which it would tint.
pub(crate) fn running_glow(scale: f32, cx: &App) -> Vec<BoxShadow> {
    if palette(cx).performance {
        return vec![];
    }
    vec![BoxShadow {
        color: Hsla::from(rgb(palette(cx).accent)).opacity(0.55),
        offset: point(px(0.), px(0.)),
        blur_radius: px(16. * scale),
        spread_radius: px(1.),
    }]
}

#[cfg(test)]
mod tests {
    use super::clock;
    use crate::screens::{
        full_screen::tests::{Mode, games},
        library::cover_mods::tests::give,
    };
    use gpui::TestAppContext;
    use peligames_desktop::execution::ExecutionStatus;
    use std::time::Duration;

    #[test]
    fn the_hours_only_appear_when_there_are_some() {
        assert_eq!(clock(Duration::from_secs(754)), "12:34");
        assert_eq!(clock(Duration::from_secs(3_723)), "1:02:03");
    }

    #[gpui::test]
    fn a_game_with_mods_is_open_like_the_one_that_the_launcher_started(cx: &mut TestAppContext) {
        let mut mode = Mode::window("running-games", games(4, 2), cx);
        assert!(!mode.shows("titlebar-running") && !mode.shows("running-console"));
        mode.change(|shell, _| {
            give(shell, "/fixture/1", true);
            shell.library_execution.statuses = vec![ExecutionStatus {
                id: "run".into(),
                path: "/fixture/2".into(),
                state: "running".into(),
                log: String::new(),
                error: None,
            }];
        });
        assert!(mode.shows("titlebar-running") && mode.shows("running-console"));
        mode.change(|shell, _| {
            let open: Vec<_> =
                shell.running_games().iter().map(|game| (game.index, game.status)).collect();
            assert_eq!(open, [(1, "running"), (2, "running")]);
            assert!(shell.open_with_mods("/fixture/1") && !shell.open_with_mods("/fixture/2"));
            // The button of the game closes it instead of opening another one.
            let state = shell.play_state(&shell.games[1], None);
            assert!(state.active && state.running && state.actionable());
        });
    }
}
