//! The library over the whole screen: what was played last and every game.
use super::{
    FullScreen,
    layout::Layout,
    metrics::{BODY, CAPTION, CONTROL, HEADER, MARGIN, Metrics, SECTION, SMALL},
    parts::Button,
};
use crate::{
    screens::library::{artwork, model, status_badge},
    state::Shell,
    widgets::{
        focus_nav::{FocusNav, Target},
        icons::{icon_colored, loading_ring},
        palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::library::LibraryGame;
use std::time::{Duration, Instant};

pub(super) const ADD_GAMES: &str = "full-screen-add-games";
const RECENTS: &str = "recent";
const COVERS: &str = "cover";
const RADIUS: f32 = 14.;
const GLIDE: Duration = Duration::from_millis(160);

#[derive(Default)]
pub(super) struct Library {
    pub nav: FocusNav,
    scroll: ScrollHandle,
    glide: Option<Glide>,
    /// What the scroll already followed, so that the wheel can leave the focus behind.
    followed: Option<(Metrics, Bounds<Pixels>)>,
}

struct Glide {
    from: f32,
    to: f32,
    started: Instant,
}

impl Library {
    /// The identity of the game in focus.
    pub fn focused_game(&self) -> Option<String> {
        let target = self.nav.current()?;
        let identity = target.id.strip_prefix(target.group)?.strip_prefix(':')?;
        Some(identity.to_owned())
    }

    pub fn keep_scroll(&mut self) {
        if let (Some((_, followed)), Some(target)) = (&mut self.followed, self.nav.current()) {
            *followed = target.area;
        }
    }

    fn offset(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    fn scroll_to(&self, top: f32) {
        self.scroll.set_offset(point(px(0.), px(-top)));
    }

    /// Keeps the focus in view. Returns whether the scroll is still moving.
    fn follow(&mut self, layout: &Layout, metrics: &Metrics, reduced: bool, now: Instant) -> bool {
        if let Some(target) = self.nav.current()
            && self.followed != Some((*metrics, target.area))
        {
            let resized = self.followed.is_none_or(|(before, _)| before != *metrics);
            let from = self.offset();
            let aim = self.glide.as_ref().map_or(from, |glide| glide.to);
            let to = layout.reveal(target.area, aim, metrics.body_height());
            self.followed = Some((*metrics, target.area));
            self.glide = None;
            if resized || reduced {
                self.scroll_to(to);
            } else if to != from {
                self.glide = Some(Glide { from, to, started: now });
            }
        }
        let Some(glide) = &self.glide else {
            return false;
        };
        let elapsed = now.saturating_duration_since(glide.started);
        let left = 1. - (elapsed.as_secs_f32() / GLIDE.as_secs_f32()).min(1.);
        self.scroll_to(glide.to + (glide.from - glide.to) * left * left * left);
        if left == 0. {
            self.glide = None;
        }
        self.glide.is_some()
    }
}

/// What is drawn of a game, already read from the shell.
struct Card {
    id: SharedString,
    area: Bounds<Pixels>,
    focused: bool,
    name: String,
    caption: String,
    art: Option<AnyElement>,
    favorite: bool,
    badge: Option<Div>,
}

impl FullScreen {
    pub(super) fn library_screen(
        &mut self,
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shell = self.shell.upgrade()?;
        let s = shell.read(cx);
        let games = model::filtered(&s.games, "", "all", &s.preferences.language);
        if games.is_empty() {
            let searching = s.library_scanning;
            return Some(self.empty_library(searching, metrics, cx));
        }
        let recents = model::recent_from_filtered(&s.games, &games);
        let reduced = s.preferences.reduce_motion;
        let layout = Layout::new(metrics, recents.len(), games.len());
        let places = |group: &'static str, games: &[usize], areas: &[Bounds<Pixels>]| {
            games
                .iter()
                .zip(areas)
                .map(|(&game, &area)| {
                    let id = format!("{group}:{}", model::identity(&s.games[game]));
                    (game, Target { id: id.into(), group, area })
                })
                .collect::<Vec<_>>()
        };
        let recents = places(RECENTS, &recents, &layout.recents);
        let covers = places(COVERS, &games, &layout.covers);
        let targets = recents.iter().chain(&covers).map(|(_, target)| target.clone());
        self.library.nav.sync(targets.collect());
        let now = cx.background_executor().now();
        if self.library.follow(&layout, metrics, reduced, now) {
            window.request_animation_frame();
        }

        let has_recents = !recents.is_empty();
        let (scroll, view) = (self.library.offset(), metrics.body_height());
        let cards: Vec<_> = recents
            .into_iter()
            .chain(covers)
            .filter(|(_, target)| layout.shows(target.area, scroll, view))
            .map(|(game, target)| self.card(shell.read(cx), game, target, metrics, cx))
            .collect();
        let s = shell.read(cx);
        let title = |label: String, top: f32| {
            div()
                .absolute()
                .left(metrics.px(MARGIN))
                .top(px(top))
                .flex()
                .items_baseline()
                .gap(metrics.px(12.))
                .text_size(metrics.px(SECTION))
                .font_weight(FontWeight::BOLD)
                .child(label)
        };
        let content = div()
            .relative()
            .w_full()
            .h(px(layout.height))
            .when(has_recents, |d| d.child(title(s.i18n.modern("continuePlaying"), 0.)))
            .child(
                title(s.i18n.modern("allGames"), layout.games_title).child(
                    div()
                        .debug_selector(|| "full-screen-count".into())
                        .text_color(rgb(palette(cx).muted))
                        .child(games.len().to_string()),
                ),
            )
            .children(cards.into_iter().map(|card| self.game_card(card, &layout, metrics, cx)));
        Some(
            div()
                .id("full-screen-library")
                .debug_selector(|| "full-screen-library".into())
                .absolute()
                .top(metrics.px(HEADER))
                .left_0()
                .w_full()
                .h(px(view))
                .overflow_y_scroll()
                .track_scroll(&self.library.scroll)
                .on_scroll_wheel(cx.listener(|s, _, _, cx| {
                    s.library.glide = None;
                    cx.notify();
                }))
                .child(content)
                .into_any_element(),
        )
    }

    fn card(&self, s: &Shell, game: usize, target: Target, metrics: &Metrics, cx: &App) -> Card {
        let game: &LibraryGame = &s.games[game];
        let banner = target.group == RECENTS;
        let (width, height) = (f32::from(target.area.size.width), f32::from(target.area.size.height));
        let source = if banner {
            s.recent_banner(game)
        } else {
            game.info.cover_url.as_deref()
        };
        let status = s.library_execution.display_status(game.id());
        Card {
            focused: self.options.is_none() && self.library.nav.is(&target.id),
            name: game.info.name.clone(),
            caption: s.library_played(game),
            art: artwork::artwork(source, px(metrics.of(RADIUS)), width, height, banner),
            favorite: game.favorite,
            badge: status.map(|key| {
                let label = s.i18n.section("gameExecution", key);
                // The badge is drawn with a text of 10 px.
                status_badge(key, label, metrics.of(SMALL / 10.), cx)
            }),
            id: target.id,
            area: target.area,
        }
    }

    fn game_card(
        &self,
        card: Card,
        layout: &Layout,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = palette(cx);
        let banner = card.id.starts_with(RECENTS);
        let radius = metrics.px(RADIUS);
        let picture = div()
            .relative()
            .size_full()
            .rounded(radius)
            .bg(colors.card2)
            .map(|d| match card.art {
                Some(art) => d.child(art),
                None if banner => d,
                None => d.child(artwork::generic_cover(radius)),
            })
            .when(banner, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(radius)
                        .bg(linear_gradient(
                            180.,
                            linear_color_stop(rgba(0x00000014), 0.2),
                            linear_color_stop(rgba(0x000000e6), 1.),
                        )),
                )
                .child(
                    div()
                        .absolute()
                        .left(metrics.px(16.))
                        .right(metrics.px(16.))
                        .bottom(metrics.px(12.))
                        .text_color(white())
                        .child(
                            div()
                                .truncate()
                                .text_size(metrics.px(BODY))
                                .font_weight(FontWeight::BOLD)
                                .child(card.name.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(metrics.px(SMALL))
                                .child(card.caption),
                        ),
                )
            })
            .when(card.favorite, |d| {
                d.child(
                    div()
                        .debug_selector({
                            let selector = format!("favorite-{}", card.id);
                            move || selector
                        })
                        .absolute()
                        .top(metrics.px(8.))
                        .right(metrics.px(8.))
                        .size(metrics.px(30.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(rgba(0x0a0c12c7))
                        .child(
                            icon_colored("library-heart-filled", rgb(0xff6b81))
                                .size(metrics.px(17.)),
                        ),
                )
            })
            .children(card.badge.map(|badge| {
                div()
                    .absolute()
                    .top(metrics.px(8.))
                    .left(metrics.px(8.))
                    .right(metrics.px(44.))
                    .flex()
                    .child(badge)
            }));
        self.target(card.id, card.area, card.focused, RADIUS, picture, metrics, cx)
            .when(!banner, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(card.area.size.height + metrics.px(8.))
                        .w_full()
                        .h(px(layout.name_height) - metrics.px(8.))
                        .truncate()
                        .text_size(metrics.px(CAPTION))
                        .when(card.focused, |d| d.font_weight(FontWeight::BOLD))
                        .when(!card.focused, |d| d.text_color(rgb(colors.muted)))
                        .child(card.name),
                )
            })
            .into_any_element()
    }

    /// Nothing to show yet: either the launcher is still looking or there is nothing to find.
    fn empty_library(
        &mut self,
        searching: bool,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = 480_f32.min(metrics.content_width() / metrics.scale);
        let area = Bounds::new(
            point(
                px((metrics.width - metrics.of(width)) / 2.),
                px(metrics.height / 2.),
            ),
            size(metrics.px(width), metrics.px(CONTROL)),
        );
        let target = Target {
            id: ADD_GAMES.into(),
            group: "empty",
            area,
        };
        self.library.nav.sync(if searching { vec![] } else { vec![target] });
        let button = (!searching).then(|| {
            let button = Button {
                id: ADD_GAMES,
                label: self.text("add_games", cx),
                icon: Some("plus"),
                area,
                focused: self.options.is_none(),
            };
            self.button(button, metrics, cx)
        });
        let reduced = self
            .shell
            .upgrade()
            .is_some_and(|shell| shell.read(cx).preferences.reduce_motion);
        div()
            .debug_selector(move || {
                let state = if searching { "searching" } else { "empty" };
                format!("full-screen-{state}")
            })
            .absolute()
            .size_full()
            .child(
                div()
                    .absolute()
                    .w_full()
                    .bottom(px(metrics.height / 2.) + metrics.px(28.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(metrics.px(16.))
                    .text_size(metrics.px(SECTION))
                    .when(searching, |d| {
                        d.child(loading_ring(cx, metrics.px(40.), reduced))
                    })
                    .child(self.text(if searching { "searching" } else { "empty" }, cx)),
            )
            .children(button)
            .into_any_element()
    }
}
