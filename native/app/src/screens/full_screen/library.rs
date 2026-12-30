//! The library over the whole screen: what was played last and every game.
use super::{
    FullScreen, bar, filter,
    cards::banner_picture,
    carousel::{self, Carousel, Strip, TURN},
    layout::{Layout, TOOLS},
    metrics::{CONTROL, HEADER, MARGIN, Metrics, SECTION},
    motion::Glide,
    parts::Button,
    spotlight::Spotlight,
    titles, tools,
};
use crate::{
    screens::library::{artwork, model},
    widgets::{
        focus_nav::{FocusNav, Target},
        icons::loading_ring,
        palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::full_screen::{Background, Title};
use std::time::{Duration, Instant};

pub(super) const ADD_GAMES: &str = "full-screen-add-games";
pub(super) const RECENTS: &str = "recent";
pub(super) const COVERS: &str = "cover";
const GLIDE: Duration = Duration::from_millis(160);

pub(super) struct Library {
    /// What is chosen at the top.
    pub title: Title,
    /// The filter of all the games, as the library of the window writes it.
    pub filter: String,
    pub titles: ScrollHandle,
    pub nav: FocusNav,
    scroll: ScrollHandle,
    glide: Option<Glide>,
    /// What the scroll already followed, so that the wheel can leave the focus behind.
    followed: Option<(Metrics, Bounds<Pixels>)>,
    /// The focus came from the mouse. What is under it is already in view; moving it would
    /// change the target.
    pub pointed: bool,
    /// Where the mouse is, until a key moves the focus.
    pub pointer: Option<Point<Pixels>>,
    carousel: Carousel,
    spotlight: Spotlight,
}

impl Default for Library {
    fn default() -> Self {
        Self {
            title: Title::Games,
            filter: filter::ALL.into(),
            titles: Default::default(),
            nav: Default::default(),
            scroll: Default::default(),
            glide: None,
            followed: None,
            pointed: false,
            pointer: None,
            carousel: Default::default(),
            spotlight: Default::default(),
        }
    }
}

impl Library {
    /// Puts the focus on the first game there is.
    pub fn focus_first(&mut self) {
        self.nav = FocusNav::default();
        self.restart();
    }

    /// Goes to the top, for the content that is about to change.
    pub fn restart(&mut self) {
        self.scroll_to(0.);
        self.glide = None;
        self.followed = None;
    }

    /// The identity of the game in focus.
    pub fn focused_game(&self) -> Option<String> {
        let target = self.nav.current()?;
        let identity = target.id.strip_prefix(target.group)?.strip_prefix(':')?;
        Some(identity.to_owned())
    }

    pub fn offset(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    /// Where something of the content is on the screen now.
    pub fn on_screen(&self, area: Bounds<Pixels>) -> Bounds<Pixels> {
        area + self.scroll.bounds().origin + self.scroll.offset()
    }

    fn scroll_to(&self, top: f32) {
        self.scroll.set_offset(point(px(0.), px(-top)));
    }

    /// Keeps the focus in view. Returns whether the scroll is still moving.
    fn follow(&mut self, layout: &Layout, metrics: &Metrics, reduced: bool, now: Instant) -> bool {
        if self.pointed
            && let (Some((_, followed)), Some(target)) = (&mut self.followed, self.nav.current())
        {
            *followed = target.area;
        }
        if let Some(target) = self.nav.current()
            && self.followed != Some((*metrics, target.area))
        {
            let resized = self.followed.is_none_or(|(before, _)| before != *metrics);
            let from = self.offset();
            let aim = self.glide.map_or(from, |glide| glide.target());
            let to = layout.reveal(target.area, aim, metrics.body_height());
            self.followed = Some((*metrics, target.area));
            self.glide = None;
            if resized || reduced {
                self.scroll_to(to);
            } else if to != from {
                self.glide = Some(Glide::between(from, to, GLIDE, now));
            }
        }
        if let Some(glide) = self.glide {
            self.scroll_to(glide.value(now));
            self.glide = self.glide.filter(|glide| glide.moving(now));
        }
        self.glide.is_some()
    }

    /// Gives the focus the places of what is under the title, followed by the ones of the top.
    pub fn settle(
        &mut self,
        places: Vec<Target>,
        top: &[Title],
        metrics: &Metrics,
        window: &Window,
    ) {
        let titles = titles::targets(top, metrics);
        let before = self.nav.current().cloned();
        if before.as_ref().is_none_or(|target| target.group != bar::GROUP)
            && let Some(open) = titles.iter().find(|target| target.id == titles::id(&self.title))
        {
            self.nav.remember(open.clone());
        }
        let around = titles.into_iter().chain([bar::target(metrics)]).chain(bar::end_targets(metrics));
        self.nav.sync(places.into_iter().chain(around).collect());
        if self.nav.current() != before.as_ref() {
            // What the shell lifts is the focus of the last frame.
            window.request_animation_frame();
        }
    }

    /// Chooses in the carousel what is in focus there or, with the focus somewhere else, keeps
    /// what was chosen before.
    fn turn_carousel(&mut self, strip: Strip, ids: &[SharedString], reduced: bool, now: Instant) {
        let in_focus = self.nav.current().map(|target| &target.id);
        let place = |id: &SharedString| ids.iter().position(|other| other == id);
        let index = in_focus
            .and_then(place)
            .or_else(|| self.carousel.chosen().and_then(place))
            .unwrap_or(0);
        let duration = (!reduced).then_some(TURN);
        self.carousel.choose(strip, index, &ids[index], self.pointed, duration, now);
    }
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
        let top = s.preferences.full_screen.titles().to_vec();
        self.settle_title(&top);
        let title = self.library.title.clone();
        if title == Title::Community {
            return self.community_screen(&top, metrics, window, cx);
        }
        if s.games.is_empty() {
            let searching = s.library_scanning;
            return Some(self.empty_library(searching, metrics, cx));
        }
        let query = self.search.query(cx);
        let games = s.games_under(&title, &self.library.filter, &query);
        let whole = title == Title::Games && self.library.filter == filter::ALL && query.is_empty();
        let recents =
            if whole { model::recent_from_filtered(&s.games, &games) } else { vec![] };
        let reduced = s.preferences.reduce_motion;
        let layout = Layout::new(metrics, recents.len(), games.len());
        let id = |group: &str, game: usize| {
            SharedString::from(format!("{group}:{}", model::identity(&s.games[game])))
        };
        let now = cx.background_executor().now();
        let library = &mut self.library;
        let recent_ids: Vec<_> = recents.iter().map(|&game| id(RECENTS, game)).collect();
        if let Some(strip) = layout.strip {
            library.turn_carousel(strip, &recent_ids, reduced, now);
        }
        // The focus goes by where things rest, not by where they are on the way.
        let mut targets: Vec<_> = recent_ids
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let area = library.carousel.resting(index)?;
                Some(Target { id: id.clone(), group: RECENTS, area })
            })
            .collect();
        targets.extend(games.iter().zip(&layout.covers).map(|(&game, &area)| {
            Target { id: id(COVERS, game), group: COVERS, area }
        }));
        // The last ones, for the focus not to start there.
        let places = targets.iter().cloned().chain(tools::targets(&title, metrics)).collect();
        library.settle(places, &top, metrics, window);
        let banner = carousel::chosen_size(metrics);
        let from_game = s.preferences.full_screen.background == Background::Game;
        let identity = library.focused_game().filter(|_| from_game).map(SharedString::from);
        let lit = identity.and_then(|identity| {
            let game = &s.games[s.game_index(&identity)?];
            let source = s.recent_banner(game)?;
            let ready = artwork::is_ready(source, banner.width.into(), banner.height.into(), true);
            Some((identity, ready))
        });
        library.spotlight.show(lit.as_ref().map(|(id, ready)| (id, *ready)), reduced, now);
        let scrolling = library.follow(&layout, metrics, reduced, now);
        library.pointed = false;
        if scrolling || library.carousel.moving(now) || library.spotlight.moving(now) {
            window.request_animation_frame();
        }

        for (index, target) in targets.iter_mut().take(recents.len()).enumerate() {
            target.area = library.carousel.area(index, now).unwrap_or(target.area);
        }
        let (scroll, view) = (library.offset(), metrics.body_height());
        self.settle_card(&targets, metrics, now);
        let spotlight = self.library.spotlight.element(metrics, banner, now, |id| {
            banner_picture(s, &s.games[s.game_index(id)?], px(0.), banner)
        });
        let mut cards: Vec<_> = recents
            .iter()
            .chain(&games)
            .zip(targets)
            .filter(|(_, target)| layout.shows(target.area, scroll, view))
            .filter(|(_, target)| !self.card.as_ref().is_some_and(|card| card.is(&target.id)))
            .map(|(&game, target)| self.library_card(s, game, target, banner, metrics, cx))
            .collect();
        // Over its neighbours, for its light to reach them.
        cards.sort_by_key(|card| card.focused);
        let heading = |label: String, top: f32| {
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
        let name = s.title_name(&title);
        let headings = layout.games_title.map(|top| {
            let recent = heading(s.i18n.modern("continuePlaying"), metrics.of(TOOLS));
            [recent, heading(s.i18n.modern("allGames"), top)]
        });
        let content = div()
            .relative()
            .w_full()
            .h(px(layout.height))
            .child(self.tools(name, games.len(), metrics, cx))
            .children(headings.into_iter().flatten())
            .children(games.is_empty().then(|| self.nothing_found(&title, &query, metrics, cx)))
            .children(cards.into_iter().map(|card| self.game_card(card, layout.name_height, metrics, cx)))
            .children(self.card_layer(metrics, window, cx).into_iter().flatten());
        let list = div()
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
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                s.library.pointer = Some(event.position);
                cx.notify();
            }))
            .child(content);
        Some(
            div()
                .absolute()
                .size_full()
                .child(spotlight)
                .child(list)
                .into_any_element(),
        )
    }

    /// Why there is no game under a title.
    fn nothing_found(&self, title: &Title, query: &str, metrics: &Metrics, cx: &App) -> Div {
        let text = match title {
            _ if !query.is_empty() => self.text("nothing_found", cx),
            Title::Favorites => self.text("no_favorites", cx),
            _ => self.text("no_games_here", cx),
        };
        div()
            .debug_selector(|| "full-screen-nothing".into())
            .absolute()
            .top(metrics.px(TOOLS + 90.))
            .w_full()
            .text_center()
            .text_color(rgb(palette(cx).muted))
            .child(text)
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
        // While it looks, nothing takes the focus that the first game will have.
        let targets = if searching { vec![] } else { vec![target, bar::target(metrics)] };
        self.library.nav.sync(targets);
        let button = (!searching).then(|| {
            let button = Button {
                id: ADD_GAMES,
                label: self.text("add_games", cx),
                icon: Some("plus"),
                area,
                focused: !self.covered() && self.library.nav.is(ADD_GAMES),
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
