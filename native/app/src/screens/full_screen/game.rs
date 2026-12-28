//! The page of one game: play, stop, favorite and the way to everything else in the window.
use super::{
    Event, FullScreen,
    metrics::{BODY, CONTROL, HEADER, Metrics, SECTION, TITLE},
    parts::{Button, RADIUS},
};
use crate::{
    screens::library::{
        artwork,
        play_state::{Obstacle, PLAY_FILLS, PlayState},
    },
    widgets::{
        focus_nav::{FocusNav, Target},
        icons::{icon_colored, loading_ring_colored},
        palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::{game_details::Metadata, library::LibraryGame};

pub(super) const PLAY: &str = "full-screen-play";
pub(super) const FAVORITE: &str = "full-screen-favorite";
pub(super) const MORE: &str = "full-screen-more";

const LEFT: f32 = 72.;
const COVER: (f32, f32) = (260., 390.);
const COLUMN: f32 = 388.;
/// From the top of the cover to the play button. The name and the history come before it.
const PLAY_TOP: f32 = 164.;
const PLAY_SIZE: (f32, f32) = (320., 72.);
const FAVORITE_WIDTH: f32 = 320.;
const MORE_WIDTH: f32 = 340.;
const GAP: f32 = 20.;

pub(super) struct Game {
    identity: String,
    pub nav: FocusNav,
    metadata: Option<Metadata>,
}

/// What is drawn of the game, already read from the shell.
struct Page {
    game: LibraryGame,
    state: PlayState,
    label: String,
    elapsed: Option<String>,
    history: String,
    failure: Option<String>,
    reduced: bool,
}

impl FullScreen {
    pub(super) fn open_game(&mut self, identity: String, cx: &mut Context<Self>) {
        cx.emit(Event::ReadMetadata(identity.clone()));
        self.game = Some(Game {
            identity,
            nav: Default::default(),
            metadata: None,
        });
    }

    pub(super) fn set_metadata(&mut self, identity: &str, metadata: Metadata) {
        if let Some(game) = self.game.as_mut().filter(|game| game.identity == identity) {
            game.metadata = Some(metadata);
        }
    }

    /// The game of the open page or, in the library, the one in focus.
    pub(super) fn chosen_game(&self) -> Option<String> {
        match &self.game {
            Some(game) => Some(game.identity.clone()),
            None => self.library.focused_game(),
        }
    }

    /// `None` when the game is no longer in the library.
    fn page(&self, cx: &App) -> Option<Page> {
        let open = self.game.as_ref()?;
        let shell = self.shell.upgrade()?;
        let s = shell.read(cx);
        let game = s.games[s.game_index(&open.identity)?].clone();
        let state = s.play_state(&game, open.metadata.as_ref());
        let history = Some(s.library_played(&game)).filter(|played| !played.is_empty());
        let history = history.unwrap_or_else(|| s.i18n.modern("neverPlayed"));
        Some(Page {
            label: state.label(&s.i18n),
            elapsed: s.library_execution.formatted_elapsed(game.id()),
            history: format!("{} · {history}", game.info.launcher),
            failure: s.library_execution.failure(game.id()).map(str::to_owned),
            reduced: s.preferences.reduce_motion,
            state,
            game,
        })
    }

    /// What Enter does on the play button now, for the hints.
    pub(super) fn play_hint(&self, cx: &App) -> Option<&'static str> {
        let state = self.page(cx)?.state;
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
        // The window solves these; the others pass by themselves and keep the button in place.
        let obstacle = page.state.obstacle();
        let to_solve = obstacle.filter(|obstacle| *obstacle != Obstacle::Busy);
        let play = at(COLUMN, top + PLAY_TOP, PLAY_SIZE.0, PLAY_SIZE.1);
        let row = top + PLAY_TOP + PLAY_SIZE.1 + GAP;
        let (favorite_x, more_x) = if to_solve.is_some() {
            (COLUMN + MORE_WIDTH + GAP, COLUMN)
        } else {
            (COLUMN, COLUMN + FAVORITE_WIDTH + GAP)
        };
        let favorite = at(favorite_x, row, FAVORITE_WIDTH, CONTROL);
        let more = at(more_x, row, MORE_WIDTH, CONTROL);
        let mut targets = vec![(FAVORITE, favorite), (MORE, more)];
        if to_solve.is_some() {
            targets.reverse();
        } else {
            targets.insert(0, (PLAY, play));
        }
        let covered = self.options.is_some();
        let open = self.game.as_mut()?;
        open.nav.sync(
            targets
                .into_iter()
                .map(|(id, area)| Target { id: id.into(), group: "actions", area })
                .collect(),
        );
        let focused = |id: &str| !covered && open.nav.is(id);
        let (play_focused, favorite_focused, more_focused) =
            (focused(PLAY), focused(FAVORITE), focused(MORE));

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
            .unwrap_or_else(|| artwork::generic_cover(radius).into_any_element());
        let action = match to_solve {
            Some(obstacle) => self.obstacle(obstacle, play.origin, width, metrics, cx),
            None => self.play_button(&page, play, play_focused, metrics, cx),
        };
        let favorite = Button {
            id: FAVORITE,
            label: self.text(if page.game.favorite { "unfavorite" } else { "favorite" }, cx),
            icon: Some(if page.game.favorite { "library-heart-filled" } else { "library-heart" }),
            area: favorite,
            focused: favorite_focused,
        };
        let more = Button {
            id: MORE,
            label: self.text(if to_solve.is_some() { "solve" } else { "more" }, cx),
            icon: Some("maximize"),
            area: more,
            focused: more_focused,
        };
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
                        .child(picture),
                )
                .child(title)
                .child(action)
                .child(self.button(favorite, metrics, cx))
                .child(self.button(more, metrics, cx))
                .children(self.message(&page, column, metrics.px(row + CONTROL + GAP), width, metrics, cx))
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

    fn play_button(
        &self,
        page: &Page,
        area: Bounds<Pixels>,
        focused: bool,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = page.state;
        let waiting = state.preparing() || state.stopping;
        let [play, loading, stop] = PLAY_FILLS;
        let ((top, bottom), ink) = if state.preparing() {
            (loading, rgb(0x251900))
        } else if state.active || state.stopping {
            (stop, rgb(0xffffff))
        } else {
            (play, rgb(0xffffff))
        };
        let face = div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(metrics.px(14.))
            .rounded(metrics.px(RADIUS))
            .bg(linear_gradient(
                120.,
                linear_color_stop(rgb(top), 0.),
                linear_color_stop(rgb(bottom), 1.),
            ))
            .when(!state.actionable() && !state.stopping, |d| d.opacity(0.45))
            .text_size(metrics.px(TITLE - 4.))
            .text_color(ink)
            .font_weight(FontWeight::EXTRA_BOLD)
            .child(if waiting {
                loading_ring_colored(ink, metrics.px(28.), page.reduced)
            } else {
                icon_colored(state.icon(), ink).size(metrics.px(28.)).into_any_element()
            })
            .child(
                div()
                    .debug_selector({
                        let selector = format!("full-screen-play-{}", state_name(&state));
                        move || selector
                    })
                    .child(page.label.clone()),
            )
            .children(page.elapsed.clone().map(|elapsed| {
                div()
                    .text_size(metrics.px(BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(elapsed)
            }));
        self.target(PLAY.into(), area, focused, RADIUS, face, metrics, cx)
            .into_any_element()
    }

    /// Takes the place of the play button: why the game does not start from here.
    fn obstacle(
        &self,
        obstacle: Obstacle,
        origin: Point<Pixels>,
        width: Pixels,
        metrics: &Metrics,
        cx: &App,
    ) -> AnyElement {
        div()
            .debug_selector(|| "full-screen-obstacle".into())
            .absolute()
            .left(origin.x)
            .top(origin.y)
            .w(width)
            .h(metrics.px(PLAY_SIZE.1))
            .flex()
            .items_center()
            .text_size(metrics.px(SECTION))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().line_clamp(2).child(self.obstacle_text(obstacle, cx)))
            .into_any_element()
    }

    fn obstacle_text(&self, obstacle: Obstacle, cx: &App) -> String {
        let key = match obstacle {
            Obstacle::Reserved => "reserved",
            Obstacle::NotLaunchable => "not_launchable",
            Obstacle::SteamSetup => "steam_setup",
            Obstacle::Busy => "busy",
        };
        self.text(key, cx)
    }

    /// Under the buttons: why the last start failed or what the button is waiting for.
    fn message(
        &self,
        page: &Page,
        left: Pixels,
        top: Pixels,
        width: Pixels,
        metrics: &Metrics,
        cx: &App,
    ) -> Option<Div> {
        let failure = page.failure.as_ref().filter(|_| !page.state.active);
        let busy = page.state.obstacle().filter(|obstacle| *obstacle == Obstacle::Busy);
        let (title, detail) = match failure {
            Some(failure) => (self.text("failed", cx), Some(failure.clone())),
            None => (self.obstacle_text(busy?, cx), None),
        };
        let light = palette(cx).light;
        let failed = detail.is_some();
        Some(
            div()
                .debug_selector(move || {
                    let kind = if failed { "failure" } else { "waiting" };
                    format!("full-screen-{kind}")
                })
                .absolute()
                .left(left)
                .top(top)
                .w(width)
                .text_size(metrics.px(BODY))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(failed, |d| {
                            d.text_color(rgb(if light { 0xb42318 } else { 0xf87171 }))
                        })
                        .child(title),
                )
                .children(detail.map(|detail| div().line_clamp(3).child(detail))),
        )
    }
}

fn state_name(state: &PlayState) -> &'static str {
    if state.stopping {
        "stopping"
    } else if state.preparing() {
        "loading"
    } else if state.active {
        "running"
    } else {
        "ready"
    }
}
