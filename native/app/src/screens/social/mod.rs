//! The panel of the community in the window: the posts and who is around. It slides in from the
//! side where the dock is not. What is shown and done belongs to `screens::community`; this only
//! draws it and asks for it.
mod album;
mod card;
mod comments;
mod compose;
pub(crate) mod entry;
mod feed;
mod find;
mod host;
mod members;
mod menu;
mod parts;
mod people;
mod post;
mod stretch;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
mod tray;

pub(crate) use host::attach;

use crate::{
    screens::{
        community::{
            friends::FriendChange,
            gallery::{Gallery, GalleryChange, Needs, Post, Work},
            media::post::PostMedia,
        },
        titlebar,
    },
    state::Shell,
    widgets::{
        copied::Copied,
        dialog::backdrop_blur,
        emoji::EmojiPicker,
        glide::Glide,
        icons::{icon_colored, loading_ring},
        input::TextInput,
        palette,
        scrollbar::{ScrollbarState, vertical_scrollbar},
    },
};
use compose::Draft;
use gpui::{prelude::*, *};
pub(crate) use members::{Member, row as member_row};
pub(crate) use parts::Look;
use peligames_desktop::{dock::Position, matrix::chat::POST_LETTERS};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap},
    rc::Rc,
    time::Duration,
};
use stretch::{WIDTH, Widths};
use tray::Tray;

const SLIDE: Duration = Duration::from_millis(260);
const PADDING: f32 = 14.;
const GAP: f32 = 16.;
/// What has no columns does not get wider than this.
const WIDEST: f32 = 640.;
/// How many posts are shown at first, and how many more when the last ones are near.
const PAGE: usize = 8;

/// What the panel asks of the shell.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Event {
    Opened,
    /// What was just drawn needs pictures or posts that are not here yet.
    Load,
    Like(String),
    Change(GalleryChange),
    /// Gives up on the post that is on its way.
    CancelPost,
    /// Brings the video of a post to be seen, or cancels it.
    Play(String),
    /// Goes to the page where the account is connected.
    Connect,
    /// How wide the person wants the panel, or `None` for as it was.
    Width(Option<f32>),
    /// Whose presence the person wants over the posts.
    Circle(members::Circle),
    Friend(String, FriendChange),
    /// Goes to the profile, where it is changed.
    Profile,
}

#[derive(Default)]
enum View {
    #[default]
    Posts,
    Members(members::Circle),
    Compose,
}

pub(crate) struct Social {
    shell: WeakEntity<Shell>,
    slide: Glide,
    /// Whether the person prefers no movement, as the last frame knew.
    still: bool,
    focus: FocusHandle,
    /// It was just opened and takes the keyboard.
    arriving: bool,
    scroll: ScrollbarState,
    view: View,
    shown: usize,
    /// The comment that is being written again.
    editing: Option<String>,
    /// What was already pressed once and waits for the second.
    sure: Option<String>,
    /// The button whose menu is open.
    menu: Option<String>,
    /// What was asked of the server by one of those.
    asked: Option<String>,
    /// The post that is open, for which the panel gets wider.
    opened: Option<String>,
    /// The last one that was open, which is still seen while the panel goes back.
    closing: Option<String>,
    spread: Glide,
    /// The width while the edge is held.
    stretching: Option<f32>,
    talk_scroll: ScrollbarState,
    comment: Entity<TextInput>,
    edit: Entity<TextInput>,
    /// What a new post says.
    text: Entity<TextInput>,
    draft: Draft,
    /// What is open under the text that is being written.
    tray: Option<Tray>,
    emojis: Entity<EmojiPicker>,
    /// The name of the game that is being looked for.
    game: Entity<TextInput>,
    /// Who is looked for in the lists of people, or the address of a new friend.
    person: Entity<TextInput>,
    /// The address of the person was just copied.
    copied: Copied,
    games: ScrollbarState,
    picking: Option<Task<()>>,
    /// The GIFs that are in sight, which are the ones that move.
    seen: Rc<RefCell<BTreeSet<String>>>,
    /// Which picture is seen of the posts that were turned.
    turned: HashMap<String, usize>,
    needs: Needs,
}

impl EventEmitter<Event> for Social {}

impl Social {
    fn new(shell: WeakEntity<Shell>, cx: &mut Context<Self>) -> Self {
        let mut field = || {
            let field = cx.new(|cx| {
                let mut field = TextInput::new("", cx);
                field.compact_chrome = true;
                field.set_max_len(Some(500));
                field
            });
            cx.observe(&field, |_, _, cx| cx.notify()).detach();
            field
        };
        let (comment, edit, text) = (field(), field(), field());
        let (game, person) = (field(), field());
        text.update(cx, |field, _| {
            field.set_max_len(Some(POST_LETTERS));
            (field.rows, field.most_rows) = (3, 10);
        });
        Self {
            shell,
            slide: Glide::default(),
            still: false,
            focus: cx.focus_handle(),
            arriving: false,
            scroll: ScrollbarState::new(),
            view: View::Posts,
            shown: PAGE,
            editing: None,
            sure: None,
            menu: None,
            asked: None,
            opened: None,
            closing: None,
            spread: Glide::default(),
            stretching: None,
            talk_scroll: ScrollbarState::new(),
            comment,
            edit,
            text,
            draft: Draft::default(),
            tray: None,
            emojis: tray::emojis(cx),
            game,
            person,
            copied: Copied::default(),
            games: ScrollbarState::new(),
            picking: None,
            seen: Rc::default(),
            turned: HashMap::new(),
            needs: Needs::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.slide.target() == 1.
    }

    fn turn(&mut self, open: bool, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.slide.turn(f32::from(u8::from(open)), (!self.still).then_some(SLIDE), now);
        self.leave_post(cx);
        self.stretching = None;
        self.arriving = open;
        if open {
            cx.emit(Event::Opened);
        }
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.turn(false, cx);
    }

    /// Leaves what is open in the panel, one thing at a time, and then the panel. Returns whether
    /// there was something to leave.
    pub fn step_back(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.is_open() {
            return false;
        }
        if !self.leave_menu() && self.editing.take().is_none() && !self.leave_post(cx) {
            match self.view {
                View::Posts => self.close(cx),
                View::Members(_) | View::Compose => self.show(View::Posts, cx),
            }
        }
        cx.notify();
        true
    }

    /// Closes the open post. Returns whether there was one.
    fn leave_post(&mut self, cx: &App) -> bool {
        self.editing = None;
        self.leave_menu();
        self.tray = None;
        let open = self.opened.is_some();
        if open {
            self.closing = self.opened.take();
            self.spread_out(false, cx);
        }
        open
    }

    fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.tray = None;
        self.view = view;
        self.leave_menu();
        self.scroll.scroll.set_offset(Point::default());
        cx.notify();
    }

    /// Whether `id` was already pressed. The first time only asks for the second.
    fn is_sure(&mut self, id: &str) -> bool {
        let sure = self.sure.take().as_deref() == Some(id);
        if !sure {
            self.sure = Some(id.to_owned());
        }
        sure
    }

    /// Does `change` when the button `id` is pressed for the second time.
    fn press_risky(&mut self, id: &str, change: &GalleryChange, cx: &mut Context<Self>) {
        if self.is_sure(id) {
            self.asked = Some(id.to_owned());
            cx.emit(Event::Change(change.clone()));
        }
        cx.notify();
    }

    /// Ends the step that asked for `change`, now that it was done.
    fn changed(&mut self, change: &GalleryChange, cx: &mut Context<Self>) {
        match change {
            GalleryChange::Post { .. } => {
                self.forget_draft(cx);
                self.show(View::Posts, cx);
            }
            GalleryChange::Comment { .. } => {
                self.comment.update(cx, |field, cx| field.clear(cx));
                self.talk_scroll.scroll.scroll_to_bottom();
            }
            GalleryChange::Report { .. } => {
                self.leave_menu();
            }
            GalleryChange::Delete { post } if self.opened.as_ref() == Some(post) => {
                self.leave_post(cx);
            }
            GalleryChange::Edit { .. } => self.editing = None,
            _ => {}
        }
        cx.notify();
    }

    fn header(&self, s: &Shell, needs: &mut Needs, look: Look, cx: &Context<Self>) -> Div {
        let title = match self.view {
            View::Posts => "title",
            View::Members(_) => "members",
            View::Compose => "new_post",
        };
        let inside = !matches!(self.view, View::Posts);
        let close = look
            .icon_button("social-close", "close", look.text(s, "close"))
            .on_click(cx.listener(|s, _, _, cx| s.close(cx)));
        let frame = |header: Div, high: f32| {
            header
                .flex_shrink_0()
                .h(look.px(high))
                .px(look.px(16.))
                .border_b_1()
                .border_color(palette(cx).line)
        };
        if !inside && s.community.session.user_id.is_some() {
            return frame(self.profile(s, close, look, needs, cx), 60.);
        }
        let back = inside.then(|| {
            look.icon_button("social-back", "installer-back", look.text(s, "back"))
                .on_click(cx.listener(|s, _, _, cx| s.show(View::Posts, cx)))
        });
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(look.px(17.))
            .font_weight(FontWeight::BOLD)
            .child(look.text(s, title));
        frame(look.row(12.), 58.).children(back).child(title).child(close)
    }

    /// What moves the thumb of a scrollbar that `of` keeps.
    fn moves_thumb<E: InteractiveElement>(
        element: E,
        of: fn(&mut Self) -> &mut ScrollbarState,
        cx: &Context<Self>,
    ) -> E {
        element
            .on_mouse_move(cx.listener(move |s, event: &MouseMoveEvent, _, cx| {
                if of(s).is_dragging() {
                    of(s).drag_to(f32::from(event.position.y));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(move |s, _, _, cx| {
                    if of(s).end_thumb_drag() {
                        cx.notify();
                    }
                }),
            )
    }
}

impl Render for Social {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        let open = self.slide.value(now);
        let Some(shell) = self.shell.upgrade().filter(|_| open > 0. || self.is_open()) else {
            return div();
        };
        if std::mem::take(&mut self.arriving) {
            window.focus(&self.focus);
        }
        if self.slide.moving(now) || self.spread.moving(now) {
            window.request_animation_frame();
        }
        let s = shell.read(cx);
        self.still = s.preferences.reduce_motion;
        let look = Look::of(s.preferences.scale, cx);
        let placeholders = [
            (&self.comment, "write_comment", 13.),
            (&self.edit, "write_comment", 13.),
            (&self.text, "write_post", 15.),
        ];
        let placeholders =
            placeholders.map(|(field, key, letters)| (field.clone(), look.shared(s, key), letters));
        let game = (self.game.clone(), look.text(s, "search_game"), 13.);
        let person = (self.person.clone(), look.text(s, "find_person"), 13.);
        let placeholders = placeholders.into_iter().chain([game, person]);
        self.emojis.update(cx, |emojis, _| emojis.scale = look.scale);
        for (field, placeholder, letters) in placeholders {
            look.settle(&field, placeholder, letters, cx);
        }
        let bar = vertical_scrollbar(
            "social-scroll",
            &self.scroll,
            2.,
            |s: &mut Self, hover, _| s.scroll.hover = hover,
            |s, y, _| s.scroll.start_thumb_drag(y),
            self.still,
            cx,
        );
        let games_bar = vertical_scrollbar(
            "social-games-scroll",
            &self.games,
            0.,
            |s: &mut Self, hover, _| s.games.hover = hover,
            |s, y, _| s.games.start_thumb_drag(y),
            self.still,
            cx,
        );
        let talk_bar = vertical_scrollbar(
            "social-talk-scroll",
            &self.talk_scroll,
            2.,
            |s: &mut Self, hover, _| s.talk_scroll.hover = hover,
            |s, y, _| s.talk_scroll.start_thumb_drag(y),
            self.still,
            cx,
        );
        let s = shell.read(cx);
        let mut needs = Needs::default();
        let on_left = s.dock_position() == Position::Right;
        let posts = s.posts();
        if self.opened.as_ref().is_some_and(|open| !posts.iter().any(|post| post.id == *open)) {
            // It was deleted.
            self.leave_post(cx);
        }
        let spread = self.spread.value(now);
        let seen = self.opened.as_ref().or(self.closing.as_ref().filter(|_| spread > 0.));
        let seen = seen.and_then(|open| posts.into_iter().find(|post| post.id == *open));
        let chosen = self.stretching.or(s.preferences.matrix.panel_width);
        let words = seen.as_ref().is_some_and(|post| post.media.is_empty());
        let view = f32::from(window.viewport_size().width);
        let widths = Widths::of(view, look.scale, chosen, words, spread);
        let look = Look { wide: widths.list / look.scale - 2. * PADDING, ..look };
        let narrow = Look { wide: look.wide.min(WIDEST), ..look };
        let middle = |content: Div| {
            div().flex().justify_center().child(content.w_full().max_w(look.px(WIDEST)))
        };
        let content = match &self.view {
            View::Posts => div().child(self.posts(s, &mut needs, look, cx)),
            View::Members(circle) => middle(self.people(s, *circle, &mut needs, narrow, cx)),
            View::Compose => middle(self.composer(s, &mut needs, games_bar, narrow, cx)),
        };
        let opened = seen.map(|post| {
            let high = f32::from(window.viewport_size().height) - titlebar::HEIGHT;
            let size = size(px(widths.post), px(high));
            self.opened_post(s, &post, &mut needs, talk_bar, size, look, cx)
        });
        let hidden = px(-widths.now * (1. - open));
        // What is inside keeps its width, and the panel uncovers it.
        let inside = |width: f32| {
            let layer = div().absolute().top_0().bottom_0().w(px(width));
            if on_left { layer.left_0() } else { layer.right_0() }
        };
        let colors = palette(cx);
        let header = self.header(s, &mut needs, look, cx);
        if self.needs != needs {
            self.needs = needs;
            // The shell looks at them before the next frame.
            cx.emit(Event::Load);
        }
        div()
            .absolute()
            .top(px(titlebar::HEIGHT))
            .bottom_0()
            .left_0()
            .right_0()
            .overflow_hidden()
            .when(self.is_open() || spread > 0., |d| {
                d.child(
                    div()
                        .id("social-outside")
                        .debug_selector(|| "social-outside".into())
                        // What is under it can still be scrolled, and is not pressed by mistake.
                        .block_mouse_except_scroll()
                        .absolute()
                        .inset_0()
                        .bg(black().opacity(0.55 * spread))
                        .on_click(cx.listener(|s, _, _, cx| s.close(cx))),
                )
            })
            .child(
                div()
                    .id("social-panel")
                    .debug_selector(|| "social-panel".into())
                    .track_focus(&self.focus)
                    .on_key_down(cx.listener(|s, event, window, cx| s.turn_with(event, window, cx)))
                    .occlude()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(px(widths.now))
                    .map(|d| {
                        if on_left {
                            d.left(hidden).border_r_1()
                        } else {
                            d.right(hidden).border_l_1()
                        }
                    })
                    .border_color(colors.line)
                    .backdrop_blur(backdrop_blur(cx))
                    .bg(Hsla::from(rgb(colors.background)).opacity(0.94))
                    .shadow(vec![BoxShadow {
                        color: black().opacity(0.4 * open),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(36.),
                        spread_radius: px(0.),
                    }])
                    .text_color(rgb(colors.text))
                    .text_size(look.px(13.))
                    .line_height(look.px(19.))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .overflow_hidden()
                            .child(
                                inside(widths.list)
                                    .id("social-list")
                                    .map(|d| Self::moves_thumb(d, |s| &mut s.scroll, cx))
                                    .flex()
                                    .flex_col()
                                    .child(header)
                                    .child(
                                        div()
                                            .relative()
                                            .flex_1()
                                            .min_h_0()
                                            .child(
                                                div()
                                                    .id("social-content")
                                                    .size_full()
                                                    .overflow_y_scroll()
                                                    .track_scroll(&self.scroll.scroll)
                                                    .p(look.px(PADDING))
                                                    .child(content),
                                            )
                                            .children(bar),
                                    ),
                            )
                            .children(opened.map(|post| {
                                inside(widths.post).opacity((spread * 1.8).min(1.)).child(post)
                            })),
                    )
                    .when(spread == 0. && open == 1., |d| d.child(self.edge(on_left, look, cx))),
            )
            .children(self.stretcher(on_left, look, cx))
    }
}
