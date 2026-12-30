//! The page of one game: play, stop, favorite, its add-ons and everything else the window has.
use super::{
    Event, FullScreen,
    metrics::{BODY, CONTROL, HEADER, Metrics, TITLE},
    parts::{Button, RADIUS},
};
use crate::{
    screens::library::{
        artwork,
        play_state::{Obstacle, PlayState},
    },
    widgets::{
        focus_nav::{FocusNav, Target},
        palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::{game_details::Metadata, library::LibraryGame};

pub(super) const PLAY: &str = "full-screen-play";
pub(super) const FAVORITE: &str = "full-screen-favorite";
pub(super) const ADDONS: &str = "full-screen-addons";
pub(super) const MORE: &str = "full-screen-more";
pub(super) const DETAILS: &str = "full-screen-details";

const LEFT: f32 = 72.;
const COVER: (f32, f32) = (260., 390.);
const COLUMN: f32 = 388.;
/// From the top of the cover to the play button. The name and the history come before it.
const PLAY_TOP: f32 = 164.;
pub(super) const PLAY_SIZE: (f32, f32) = (320., 72.);
const FAVORITE_WIDTH: f32 = 300.;
const ADDONS_WIDTH: f32 = 190.;
const MORE_WIDTH: f32 = 220.;
const GAP: f32 = 20.;

pub(super) struct Game {
    identity: String,
    pub nav: FocusNav,
    metadata: Option<Metadata>,
}

/// What is drawn of the game, already read from the shell.
pub(super) struct Page {
    pub game: LibraryGame,
    pub state: PlayState,
    pub label: String,
    pub elapsed: Option<String>,
    history: String,
    /// The same without where the game comes from.
    pub played: String,
    pub failure: Option<String>,
    pub reduced: bool,
    /// The time of the animations of the window.
    pub clock: f64,
}

impl FullScreen {
    pub(super) fn open_game(&mut self, identity: String, cx: &mut Context<Self>) {
        cx.emit(Event::ReadMetadata(identity.clone()));
        self.game = Some(Game { identity, nav: Default::default(), metadata: None });
    }

    pub(super) fn set_metadata(&mut self, identity: &str, metadata: Metadata) {
        if let Some(game) = self.game.as_mut().filter(|game| game.identity == identity) {
            game.metadata = Some(metadata.clone());
        }
        if let Some(card) = self.card.as_mut().filter(|card| card.identity == identity) {
            card.metadata = Some(metadata);
        }
    }

    /// The game of the open page or of the turned card or, in the library, the one in focus.
    pub(super) fn chosen_game(&self) -> Option<String> {
        match (&self.game, self.card()) {
            (Some(game), _) => Some(game.identity.clone()),
            (None, Some(card)) => Some(card.identity.clone()),
            (None, None) => self.library.focused_game(),
        }
    }

    fn page(&self, cx: &App) -> Option<Page> {
        let open = self.game.as_ref()?;
        self.page_of(&open.identity, open.metadata.as_ref(), cx)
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
            elapsed: s.library_execution.formatted_elapsed(game.id()),
            history: format!("{} · {history}", game.info.launcher),
            played: history,
            failure: s.library_execution.failure(game.id()).map(str::to_owned),
            reduced: s.preferences.reduce_motion,
            clock: s.motion_time(),
            state,
            game,
        })
    }

    /// What Enter does on the play button now, for the hints.
    pub(super) fn play_hint(&self, cx: &App) -> Option<&'static str> {
        let card = || {
            let card = self.card()?;
            self.page_of(&card.identity, card.metadata.as_ref(), cx)
        };
        let state = self.page(cx).or_else(card)?.state;
        if !state.actionable() {
            None
        } else if state.preparing() {
            Some("cancel")
        } else {
            Some(if state.active { "stop" } else { "play" })
        }
    }

    pub(super) fn game_screen(
        &mut self,
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some(page) = self.page(cx) else {
            self.game = None;
            return None;
        };
        let at = |x: f32, y: f32, width: f32, height: f32| {
            Bounds::new(
                point(metrics.px(x), metrics.px(y)),
                size(metrics.px(width), metrics.px(height)),
            )
        };
        let top = (HEADER + (metrics.body_height() / metrics.scale - COVER.1) / 2.).max(HEADER);
        // The page of the window solves these; the others pass by themselves and keep the button.
        let obstacle = page.state.obstacle();
        let to_solve = obstacle.filter(|obstacle| *obstacle != Obstacle::Busy);
        let play = at(COLUMN, top + PLAY_TOP, PLAY_SIZE.0, PLAY_SIZE.1);
        let row = top + PLAY_TOP + PLAY_SIZE.1 + GAP;
        let mut buttons = [(FAVORITE, FAVORITE_WIDTH), (ADDONS, ADDONS_WIDTH), (MORE, MORE_WIDTH)];
        if to_solve.is_some() {
            buttons.rotate_right(1);
        }
        let mut left = COLUMN;
        let mut targets: Vec<_> = buttons
            .into_iter()
            .map(|(id, width)| {
                let area = at(left, row, width, CONTROL);
                left += width + GAP;
                (id, area)
            })
            .collect();
        let actions = targets.clone();
        if to_solve.is_none() {
            targets.insert(0, (PLAY, play));
        }
        let covered = self.covered();
        let open = self.game.as_mut()?;
        open.nav.sync(
            targets
                .into_iter()
                .map(|(id, area)| Target { id: id.into(), group: "actions", area })
                .collect(),
        );
        let current = open.nav.current().filter(|_| !covered).map(|target| target.id.clone());
        self.play.point(current.as_ref().is_some_and(|current| current == PLAY));
        if self.play.moving(page.clock) {
            window.request_animation_frame();
        }
        let focused = |id: &str| current.as_ref().is_some_and(|current| current == id);

        let colors = palette(cx);
        let column = metrics.px(COLUMN);
        let width = px(metrics.width) - column - metrics.px(LEFT);
        let title = div()
            .absolute()
            .left(column)
            .top(metrics.px(top))
            .w(width)
            .h(metrics.px(PLAY_TOP - 24.))
            .flex()
            .flex_col()
            .justify_end()
            .gap(metrics.px(8.))
            .child(
                div()
                    .debug_selector(|| "full-screen-game-name".into())
                    .text_size(metrics.px(TITLE + 8.))
                    .line_height(relative(1.2))
                    .font_weight(FontWeight::BOLD)
                    .line_clamp(2)
                    .child(page.game.info.name.clone()),
            )
            .child(
                div()
                    .text_size(metrics.px(BODY))
                    .text_color(rgb(colors.muted))
                    .truncate()
                    .child(page.history.clone()),
            );
        let radius = metrics.px(RADIUS);
        let (cover_width, cover_height) = (metrics.of(COVER.0), metrics.of(COVER.1));
        let cover = page.game.info.cover_url.as_deref();
        let picture = artwork::artwork(cover, radius, cover_width, cover_height, false)
            .or_else(|| artwork::generic_cover(&page.game.info.name, radius));
        let action = match to_solve {
            Some(obstacle) => self.obstacle(obstacle, play.origin, width, metrics, cx),
            None => self.play_button(&page, play, focused(PLAY), (RADIUS, TITLE - 4.), metrics, cx),
        };
        let actions = actions.into_iter().map(|(id, area)| {
            let (label, icon) = match id {
                FAVORITE if page.game.favorite => ("unfavorite", "library-heart-filled"),
                FAVORITE => ("favorite", "library-heart"),
                ADDONS => ("addons", "hub-puzzle"),
                _ if to_solve.is_some() => ("solve", "settings"),
                _ => ("more", "settings"),
            };
            let label = self.text(label, cx);
            let button = Button { id, label, icon: Some(icon), area, focused: focused(id) };
            self.button(button, metrics, cx)
        });
        let actions: Vec<_> = actions.collect();
        Some(
            div()
                .debug_selector(|| "full-screen-game".into())
                .absolute()
                .size_full()
                .child(self.page_background(&page.game, metrics, cx))
                .child(
                    div()
                        .absolute()
                        .left(metrics.px(LEFT))
                        .top(metrics.px(top))
                        .w(px(cover_width))
                        .h(px(cover_height))
                        .rounded(radius)
                        .bg(colors.card2)
                        .children(picture),
                )
                .child(title)
                .child(action)
                .children(actions)
                .children(self.message(
                    &page,
                    column,
                    metrics.px(row + CONTROL + GAP),
                    width,
                    metrics,
                    cx,
                ))
                .into_any_element(),
        )
    }

    /// The banner of the game behind the page, dark enough for the texts over it.
    fn page_background(&self, game: &LibraryGame, metrics: &Metrics, cx: &App) -> Div {
        let source = game.banner_url.as_deref().or(game.info.cover_url.as_deref());
        let veil = Hsla::from(rgb(palette(cx).background));
        div()
            .absolute()
            .inset_0()
            .children(artwork::artwork(source, px(0.), metrics.width, metrics.height, true))
            .child(div().absolute().inset_0().bg(linear_gradient(
                90.,
                linear_color_stop(veil.opacity(0.94), 0.),
                linear_color_stop(veil.opacity(0.78), 1.),
            )))
    }
}
