//! What is under the title of the community: the pictures that people post of their games, and
//! the friends. What is shown and done belongs to `screens::community`; this only draws it and
//! asks for it.
mod answers;
mod call;
mod compose;
mod friends;
mod page;
mod person;
mod post;
mod posts;

pub(crate) use answers::Ask;
use compose::Draft;
use page::Page;

use super::{
    Event, FullScreen,
    metrics::{HEADER, MARGIN, Metrics, SMALL},
    parts::RADIUS,
    roll::Roll,
    search::Purpose,
    tools::{self, plate},
};
use crate::{
    navigation::Route,
    screens::community::{gallery::GalleryChange, media::avatar_tile},
    state::Shell,
    widgets::{icons::icon_colored, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::{full_screen::Title, matrix::chat::now_ms};
use std::path::PathBuf;

pub(super) const MATRIX: &str = "full-screen-community-matrix";
const POSTS: &str = "full-screen-community-posts";
const FRIENDS: &str = "full-screen-community-friends";
/// Posts a picture or looks for a friend, as what is being shown.
const NEW: &str = "full-screen-community-new";
const CREATE: &str = "full-screen-community-create";
const JOIN: &str = "full-screen-community-join";
const TOOL: f32 = 44.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum View {
    #[default]
    Posts,
    Friends,
    /// Looking for someone to be a friend.
    Adding,
    /// Choosing the picture to post.
    Picking,
}

impl View {
    /// The one of the two at the top that it belongs to.
    fn tab(self) -> Self {
        match self {
            Self::Posts | Self::Picking => Self::Posts,
            Self::Friends | Self::Adding => Self::Friends,
        }
    }
}

#[derive(Default)]
pub(super) struct Community {
    view: View,
    roll: Roll,
    draft: Option<Draft>,
    /// The comment being written for the open post.
    comment: String,
    /// What was pressed once and only happens when pressed again.
    sure: Option<SharedString>,
    needs: Needs,
    /// A step was just opened, and its first thing takes the focus as soon as there is one.
    entering: bool,
}

/// What was drawn last and is not in memory yet, for the shell to look for.
#[derive(Clone, Default, PartialEq)]
struct Needs {
    people: Vec<String>,
    pictures: Vec<String>,
    /// The picture of the open post, as it was sent.
    whole: Option<String>,
    files: Vec<PathBuf>,
    posts: usize,
}

impl Community {
    pub fn keep(&mut self, purpose: Purpose, text: String) {
        match purpose {
            Purpose::Caption => {
                if let Some(draft) = &mut self.draft {
                    draft.caption = text;
                }
            }
            Purpose::Comment => self.comment = text,
            Purpose::Games | Purpose::People => {}
        }
    }

    /// Forgets what belongs to a panel that is about to open.
    pub fn open_panel(&mut self) {
        self.sure = None;
        self.comment.clear();
    }

    /// Whether `id` was already pressed. The first time only asks for the second.
    fn is_sure(&mut self, id: &SharedString) -> bool {
        let sure = self.sure.take().as_ref() == Some(id);
        if !sure {
            self.sure = Some(id.clone());
        }
        sure
    }
}

impl FullScreen {
    pub(super) fn in_community(&self) -> bool {
        self.library.title == Title::Community && self.game.is_none()
    }

    pub(super) fn show_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.search.reset();
        self.community.entering = view != view.tab();
        self.community.view = view;
        self.community.roll = Roll::default();
        cx.emit(Event::Community(Ask::Shown(view)));
        if view == View::Adding {
            self.begin_writing(Purpose::People, String::new(), cx);
        }
    }

    /// Goes from a step of the community to where it began. Returns whether there was one.
    pub(super) fn leave_step(&mut self, cx: &mut Context<Self>) -> bool {
        let view = self.community.view;
        let inside = self.in_community() && view != view.tab();
        if inside {
            self.show_view(view.tab(), cx);
        }
        inside
    }

    /// `None` when `id` is not of the community.
    pub(super) fn confirm_in_community(
        &mut self,
        id: &SharedString,
        cx: &mut Context<Self>,
    ) -> Option<bool> {
        let change = |change| Event::Community(Ask::Change(change));
        match id.as_ref() {
            POSTS => self.show_view(View::Posts, cx),
            FRIENDS => self.show_view(View::Friends, cx),
            NEW => {
                let adding = self.community.view == View::Friends;
                self.show_view(if adding { View::Adding } else { View::Picking }, cx);
            }
            MATRIX => cx.emit(Event::Go(Route::Community.into())),
            CREATE => cx.emit(change(GalleryChange::Create)),
            JOIN => cx.emit(change(GalleryChange::Join)),
            tools::SEARCH => {
                let text = self.search.query(cx);
                self.begin_writing(Purpose::People, text, cx);
            }
            id if self.press_in_call(id, cx) || self.press_person(id, cx) => {}
            id if self.press_post(id, cx) || self.press_picture(id, cx) => {}
            _ => return None,
        }
        Some(true)
    }

    pub(super) fn community_screen(
        &mut self,
        top: &[Title],
        metrics: &Metrics,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let shell = self.shell.upgrade()?;
        let mut page = Page::new(metrics);
        let mut needs = Needs::default();
        let s = shell.read(cx);
        let action = match self.community.view {
            _ if s.community.session.user_id.is_none() => {
                let button = (MATRIX, "matrix", self.text("open_matrix", cx));
                page.message("connect_matrix", Some(button), self, metrics, cx);
                None
            }
            View::Posts => self.posts_page(s, &mut page, &mut needs, metrics, cx),
            View::Friends => self.friends_page(s, &mut page, &mut needs, metrics, cx),
            View::Adding => {
                self.adding_page(s, &mut page, &mut needs, metrics, cx);
                None
            }
            View::Picking => {
                self.picking_page(s, &mut page, &mut needs, metrics, cx);
                None
            }
        };
        self.community_tools(&mut page, action, metrics, cx);
        needs.whole = self.open_post().and_then(|id| {
            s.posts().into_iter().find(|post| post.id == id).map(|post| post.picture)
        });
        self.compose_needs(&mut needs);
        if self.community.needs != needs {
            self.community.needs = needs;
            // The shell looks at them before the next frame.
            cx.emit(Event::Community(Ask::Load));
        }

        if self.community.entering && page.has_content() && !self.search.typing {
            self.community.entering = false;
            self.library.nav = Default::default();
        }
        let library = &mut self.library;
        library.settle(page.targets(), top, metrics, window);
        let (roll, view) = (&mut self.community.roll, metrics.body_height());
        match library.nav.current() {
            Some(target) if std::mem::take(&mut library.pointed) => roll.leave(target),
            target => roll.follow(target, view),
        }
        let scroll = roll.scroll.clone();
        let height = page.height.max(1.);
        let content = page.draw(self, metrics, cx);
        Some(
            div()
                .id("full-screen-community")
                .debug_selector(|| "full-screen-community".into())
                .absolute()
                .top(metrics.px(HEADER))
                .left_0()
                .w_full()
                .h(px(view))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(div().relative().w_full().h(px(height)).children(content))
                .into_any_element(),
        )
    }

    /// The row with the two parts of the community and what is done in the one that is open.
    fn community_tools(
        &self,
        page: &mut Page,
        action: Option<(&'static str, &'static str)>,
        metrics: &Metrics,
        cx: &App,
    ) {
        let place = |left: f32, width: f32| {
            Bounds::new(
                point(px(left), metrics.px(tools::TOP)),
                size(metrics.px(width), metrics.px(TOOL)),
            )
        };
        let colors = palette(cx);
        let face = |icon: &str, label: &str, on: bool| {
            let ink = rgb(if on { colors.accent } else { colors.text });
            plate(on, metrics, cx)
                .justify_center()
                .child(icon_colored(icon, ink).flex_shrink_0().size(metrics.px(18.)))
                .child(div().min_w_0().truncate().child(self.text(label, cx)))
        };
        let tab = self.community.view.tab();
        for (index, (id, view, icon)) in
            [(POSTS, View::Posts, "interface-image"), (FRIENDS, View::Friends, "matrix-people")]
                .into_iter()
                .enumerate()
        {
            let label = if view == View::Posts { "posts" } else { "friends" };
            let left = metrics.of(MARGIN + index as f32 * 162.);
            page.put(id, "tools", place(left, 150.), RADIUS, face(icon, label, tab == view));
        }
        let right = |width: f32| metrics.width - metrics.of(MARGIN + width);
        if let Some((icon, label)) = action {
            page.put(NEW, "tools", place(right(220.), 220.), RADIUS, face(icon, label, false));
        }
        if self.community.view == View::Adding {
            let focused = !self.covered() && self.library.nav.is(tools::SEARCH);
            let field = self.search_field(focused, metrics, cx);
            page.put(tools::SEARCH, "tools", place(right(380.), 380.), RADIUS, field);
        }
    }
}

/// The name of a person, or the beginning of the account when it has none.
fn name_of(s: &Shell, user: &str) -> String {
    let name = s.community.display_name(user);
    match name.strip_prefix('@') {
        Some(account) if name == user => account.split(':').next().unwrap_or(account).to_owned(),
        _ => name,
    }
}

fn avatar(s: &Shell, user: &str, side: f32, metrics: &Metrics, cx: &App) -> Div {
    let picture = s.community.media.avatars.get(user).cloned().flatten();
    let colors = palette(cx);
    let side = metrics.of(side);
    let (border, ink) = (rgb(colors.border).into(), rgb(0xffffff).into());
    avatar_tile(picture, &name_of(s, user), side, side / 2., border, ink, side * 0.36)
}

/// How long ago something was sent, in few letters.
fn age(s: &Shell, sent_ms: i64) -> String {
    let minutes = (now_ms() - sent_ms).max(0) / 60_000;
    let (key, count) = match minutes {
        0 => ("just_now", 0),
        1..60 => ("minutes_ago", minutes),
        60..1440 => ("hours_ago", minutes / 60),
        _ => ("days_ago", minutes / 1440),
    };
    s.i18n.section("full-screen", key).replace("{n}", &count.to_string())
}

/// A line of small and quiet text.
fn note(text: String, metrics: &Metrics, cx: &App) -> Div {
    div()
        .w_full()
        .truncate()
        .text_size(metrics.px(SMALL))
        .text_color(rgb(palette(cx).muted))
        .child(text)
}
