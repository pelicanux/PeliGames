//! What is under the title of the community: the posts of the people, and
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
    metrics::{BODY, HEADER, MARGIN, Metrics, SMALL},
    parts::RADIUS,
    roll::Roll,
    search::Purpose,
    side::Kind,
    tools::{self, plate},
};
use crate::{
    navigation::Route,
    screens::community::{
        gallery::{GalleryChange, Needs},
        media::{avatar_tile, post::PostMedia},
    },
    state::Shell,
    widgets::{icons::icon_colored, member_card, palette},
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    full_screen::Title,
    matrix::chat::{Backdrop, Frame, MediaKind, MemberCard},
};
use std::path::PathBuf;

pub(super) const MATRIX: &str = "full-screen-community-matrix";
const POSTS: &str = "full-screen-community-posts";
const FRIENDS: &str = "full-screen-community-friends";
/// Makes a post or looks for a friend, as what is being shown.
const NEW: &str = "full-screen-community-new";
const CREATE: &str = "full-screen-community-create";
const JOIN: &str = "full-screen-community-join";
const TOOL: f32 = 44.;
/// The height of the cartridge of a member, beside its name and one more line.
const BADGE: f32 = 42.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum View {
    #[default]
    Posts,
    Friends,
    /// Looking for someone to be a friend.
    Adding,
    /// Choosing what goes with a post.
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
    draft: Draft,
    /// The comment being written for the open post.
    comment: String,
    /// What was pressed once and only happens when pressed again.
    sure: Option<SharedString>,
    needs: Needs,
    /// The comment of the person whose choices are open, and what is written to replace it.
    picked: Option<String>,
    edit: Option<Edit>,
    /// A step was just opened, and its first thing takes the focus as soon as there is one.
    entering: bool,
    /// Which picture of the open post is seen.
    pub(super) turned: usize,
}

/// A comment that is being written again.
struct Edit {
    comment: String,
    text: String,
}

impl Community {
    pub fn keep(&mut self, purpose: Purpose, text: String) {
        match purpose {
            Purpose::Post => self.draft.text = text,
            Purpose::Tag => self.draft.search = text,
            Purpose::Comment => self.comment = text,
            Purpose::Edit => {
                if let Some(edit) = &mut self.edit {
                    edit.text = text;
                }
            }
            Purpose::Games | Purpose::People | Purpose::Page => {}
        }
    }

    /// Forgets what belongs to a panel that is about to open.
    pub fn open_panel(&mut self) {
        self.sure = None;
        self.picked = None;
        self.edit = None;
        self.turned = 0;
        self.comment.clear();
    }

    /// The comment stays as it was.
    pub fn leave_edit(&mut self) {
        self.edit = None;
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
        self.library.title == Title::Community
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
            if view == View::Picking {
                self.open_side(Kind::Compose, cx);
            }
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
                if self.community.view == View::Friends {
                    self.show_view(View::Adding, cx);
                } else {
                    self.open_side(Kind::Compose, cx);
                }
            }
            MATRIX => cx.emit(Event::Go(Route::Community.into())),
            CREATE => cx.emit(change(GalleryChange::Create)),
            JOIN => cx.emit(change(GalleryChange::Join)),
            tools::SEARCH => {
                let text = self.search.query(cx);
                self.begin_writing(Purpose::People, text, cx);
            }
            id if self.press_in_call(id, cx) || self.press_person(id, cx) => {}
            id if self.press_post(id, cx) || self.press_file(id, cx) => {}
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
        self.open_post_needs(s, &mut needs);
        self.compose_needs(&mut needs);
        let playing = !s.running_games().is_empty();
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
        library.settle(page.targets(), top, playing, metrics, window);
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

fn avatar(s: &Shell, user: &str, side: f32, metrics: &Metrics, cx: &App) -> Div {
    let picture = s.community.media.avatars.get(user).cloned().flatten();
    let colors = palette(cx);
    let side = metrics.of(side);
    let (border, ink) = (rgb(colors.border).into(), rgb(0xffffff).into());
    let frame = s.member_card(user).map_or(Frame::None, |card| card.style.frame);
    let radius = member_card::picture_radius(frame, side);
    let name = s.community.short_name(user);
    let tile = avatar_tile(picture, &name, side, radius, border, ink, side * 0.36);
    member_card::framed(tile, frame, side)
}

/// The name of someone, in the letters that a member chose.
pub(super) fn styled_name(
    s: &Shell,
    name: String,
    card: Option<MemberCard>,
    text_size: f32,
    metrics: &Metrics,
) -> Div {
    let style = card.map(|card| card.style).unwrap_or_default();
    let still = s.preferences.reduce_motion;
    div().min_w_0().font_weight(FontWeight::SEMIBOLD).child(member_card::name(
        name,
        style.name,
        metrics.px(text_size),
        still,
    ))
}

/// What is written of someone over its backdrop: the name with `line` under it, after the
/// cartridge of a member.
fn labeled(
    s: &Shell,
    name: String,
    card: Option<MemberCard>,
    line: Div,
    place: &str,
    metrics: &Metrics,
) -> Div {
    member_card::label(
        member_card::backdrop_of(card),
        s.member_badge(card, place, metrics.of(BADGE).round()),
        div().child(styled_name(s, name, card, BODY, metrics)).child(line),
        metrics.of(1.),
    )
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
