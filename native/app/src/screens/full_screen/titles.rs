//! The titles at the top, which the person chooses, and the games that each one shows.
use super::{
    FullScreen, bar,
    input::Command,
    metrics::{HEADER, MARGIN, Metrics, SECTION},
    parts::RADIUS,
};
use crate::{
    screens::library::model,
    state::Shell,
    widgets::{
        focus_nav::{FocusNav, Target, ring},
        palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::{full_screen::Title, library::LibraryGame, navigation_sound::Tone};

const PREFIX: &str = "full-screen-title-";
const WIDTH: f32 = 116.;

pub(super) fn id(title: &Title) -> SharedString {
    format!("{PREFIX}{}", String::from(title.clone())).into()
}

pub(super) fn of_id(id: &str) -> Option<Title> {
    id.strip_prefix(PREFIX).map(|name| Title::from(name.to_owned()))
}

/// Where the titles are for the directions, which only need their order.
pub(super) fn targets(titles: &[Title], metrics: &Metrics) -> Vec<Target> {
    let start = metrics.of(MARGIN) + bar::brand_width(metrics);
    let room = metrics.width - start - bar::end_width(metrics);
    let width = metrics.of(WIDTH).min(room / titles.len() as f32);
    let place = |index: usize| {
        Bounds::new(
            point(px(start + index as f32 * width), -metrics.px(HEADER)),
            size(px(width), metrics.px(HEADER / 2.)),
        )
    };
    let target = |(index, title)| Target { id: id(title), group: bar::GROUP, area: place(index) };
    titles.iter().enumerate().map(target).collect()
}

impl Shell {
    pub(super) fn title_name(&self, title: &Title) -> String {
        match title {
            Title::Games => self.i18n.section("full-screen", "games"),
            Title::Favorites => self.i18n.section("full-screen", "favorites"),
            Title::Community => self.i18n.section("full-screen", "community"),
            Title::Store(name) => name.clone(),
        }
    }

    /// The origins of the games of the library, in order, and how many games each one has.
    pub(super) fn origins(&self) -> std::collections::BTreeMap<String, usize> {
        let mut origins = std::collections::BTreeMap::new();
        for game in &self.games {
            *origins.entry(self.origin(game)).or_default() += 1;
        }
        origins
    }

    fn origin(&self, game: &LibraryGame) -> String {
        model::category_of(game, &self.preferences.custom_folders)
    }

    /// The games under `title`, in the order of the library.
    pub(super) fn games_under(&self, title: &Title, filter: &str, query: &str) -> Vec<usize> {
        let query = peligames_desktop::monitoring::normalize_search(query.trim());
        let mut games = model::filtered(&self.games, "", "all", &self.preferences.language);
        games.retain(|&index| {
            let game = &self.games[index];
            let shown = match title {
                Title::Games => {
                    model::matches_filter(game, filter, &self.preferences.custom_folders)
                }
                Title::Favorites => game.favorite,
                Title::Community => false,
                Title::Store(name) => self.origin(game) == *name,
            };
            shown
                && (query.is_empty()
                    || peligames_desktop::monitoring::normalize_search(&game.info.name)
                        .contains(&query))
        });
        games
    }
}

impl FullScreen {
    /// Shows what is under `title`, with the focus on its first game.
    pub(super) fn choose_title(&mut self, title: Title) {
        let in_header = self.library.nav.current().is_some_and(|target| target.group == bar::GROUP);
        self.card = None;
        self.search.reset();
        self.library.restart();
        if in_header {
            self.library.nav.focus(&id(&title));
        } else {
            self.library.nav = FocusNav::default();
        }
        self.library.title = title;
    }

    /// Goes to the title beside the current one, around the ends.
    pub(super) fn turn_title(&mut self, backwards: bool, cx: &mut Context<Self>) {
        let Some(shell) = self.shell.upgrade().filter(|_| self.game.is_none() && !self.covered())
        else {
            return;
        };
        let titles = shell.read(cx).preferences.full_screen.titles().to_vec();
        let here = titles.iter().position(|title| *title == self.library.title).unwrap_or(0);
        let step = if backwards { titles.len() - 1 } else { 1 };
        let next = titles[(here + step) % titles.len()].clone();
        if next != self.library.title {
            self.choose_title(next);
            self.sound(Tone::Move, cx);
        }
    }

    /// A title that is no longer at the top gives its place to the first one.
    pub(super) fn settle_title(&mut self, titles: &[Title]) {
        if !titles.contains(&self.library.title) {
            self.choose_title(titles[0].clone());
        }
    }

    /// The titles between the buttons that go through them.
    pub(super) fn title_row(&self, metrics: &Metrics, cx: &mut Context<Self>) -> Div {
        let row = div().flex_1().min_w_0().flex().items_center().gap(metrics.px(8.));
        let Some(shell) = self.shell.upgrade().filter(|_| self.game.is_none()) else {
            return row;
        };
        let s = shell.read(cx);
        let titles: Vec<_> = s
            .preferences
            .full_screen
            .titles()
            .iter()
            .map(|title| (title.clone(), s.title_name(title)))
            .collect();
        let focused = |title: &Title| !self.covered() && self.library.nav.is(&id(title));
        let followed = titles.iter().position(|(title, _)| focused(title));
        let chosen = titles.iter().position(|(title, _)| *title == self.library.title);
        if let Some(index) = followed.or(chosen) {
            self.library.titles.scroll_to_item(index);
        }
        let several = titles.len() > 1;
        let names: Vec<_> = titles
            .into_iter()
            .map(|(title, name)| {
                let (lit, chosen) = (focused(&title), title == self.library.title);
                self.title(id(&title), name, lit, chosen, metrics, cx)
            })
            .collect();
        let mut side = |key: &'static str, backwards| {
            let mark = several.then(|| self.mark(key, metrics, cx)).flatten()?;
            let turn = Command::Title { backwards };
            Some(
                div()
                    .id(key)
                    .flex_shrink_0()
                    .debug_selector(move || format!("full-screen-{key}"))
                    .cursor_pointer()
                    .hover(|d| d.opacity(0.7))
                    .child(mark)
                    .on_click(cx.listener(move |s, _, _, cx| s.command(turn, cx))),
            )
        };
        let (before, after) = (side("key_q", true), side("key_e", false));
        row.children(before)
            .child(
                div()
                    .id("full-screen-titles")
                    .debug_selector(|| "full-screen-titles".into())
                    .min_w_0()
                    // Room for the ring, which the scroll would cut.
                    .py(metrics.px(8.))
                    .px(metrics.px(8.))
                    .flex()
                    .gap(metrics.px(4.))
                    .overflow_x_scroll()
                    .track_scroll(&self.library.titles)
                    .children(names),
            )
            .children(after)
    }

    fn title(
        &self,
        id: SharedString,
        name: String,
        focused: bool,
        chosen: bool,
        metrics: &Metrics,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let (pressed, selector) = (id.clone(), id.to_string());
        div()
            .id(id)
            .debug_selector(move || selector)
            .relative()
            .flex_shrink_0()
            .px(metrics.px(14.))
            .py(metrics.px(6.))
            .rounded(metrics.px(RADIUS / 2.))
            .cursor_pointer()
            .text_size(metrics.px(SECTION))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(if chosen { colors.text } else { colors.muted }))
            .hover(|d| d.bg(accent.opacity(0.14)))
            .child(name)
            .when(chosen, |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(metrics.px(14.))
                        .right(metrics.px(14.))
                        .h(metrics.px(3.))
                        .rounded_full()
                        .bg(accent)
                        .shadow(vec![BoxShadow {
                            color: accent.opacity(0.7),
                            offset: Point::default(),
                            blur_radius: metrics.px(10.),
                            spread_radius: px(0.),
                        }]),
                )
            })
            .when(focused, |d| {
                let ring = ring(metrics.of(RADIUS / 2.), metrics.scale, cx);
                d.child(ring.debug_selector(|| "full-screen-ring".into()))
            })
            .on_click(cx.listener(move |s, _, _, cx| s.press(&pressed, cx)))
    }
}
