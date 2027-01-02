//! The panel of the community in the window: the posts and who is around. It slides in from the
//! side where the dock is not. What is shown and done belongs to `screens::community`; this only
//! draws it and asks for it.
mod album;
mod bring;
mod call;
mod card;
mod chat;
mod comments;
mod compose;
pub(crate) mod entry;
mod feed;
mod find;
mod header;
mod host;
mod members;
mod menu;
mod parts;
mod people;
mod post;
mod rooms;
mod share;
mod side;
mod stretch;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;
mod tray;
mod viewer;

pub(crate) use entry::ICON;
pub(crate) use host::attach;

use crate::screens::window_state::WindowState;
use crate::{
    screens::{
        community::{
            direct::TalkChange,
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
        pelican_loading::pelican_loading,
        scrollbar::{ScrollbarState, drags_thumb, vertical_scrollbar},
    },
};
use call::{CallAsk, CallOptions};
use chat::Chat;
use compose::Draft;
use gpui::{prelude::*, *};
pub(crate) use members::{Member, row as member_row};
pub(crate) use parts::Look;
use peligames_desktop::{dock::Position, matrix::chat::POST_LETTERS};
pub(crate) use side::MembersBar;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeSet, HashMap},
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::Duration,
};
use stretch::{WIDTH, Widths};
use tray::Tray;
use viewer::Viewing;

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
    /// Something in the conversation with someone.
    Talk(String, TalkChange),
    /// Opens a voice room with this name, until everybody leaves it.
    OpenRoom(String),
    EnterRoom(String),
    /// Something about the call where the person is.
    Call(CallAsk),
    /// Goes to the chat, where the call is seen whole.
    OpenChat,
    CloseRoom(String),
    /// Shows a folder in the file manager.
    Folder(PathBuf),
    /// Goes to the profile, where it is changed.
    Profile,
}

#[derive(Default)]
enum View {
    #[default]
    Posts,
    Members(members::Circle),
    /// The conversation with someone, and the list that it was opened from.
    Chat(members::Circle),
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
    /// The post whose picture is over everything.
    viewing: Option<Viewing>,
    /// The window covers the screen while that picture is seen.
    covering: bool,
    window: WindowState,
    /// The width while the edge is held.
    stretching: Option<f32>,
    talk_scroll: ScrollbarState,
    comment: Entity<TextInput>,
    edit: Entity<TextInput>,
    /// What a new post says.
    text: Entity<TextInput>,
    draft: Draft,
    /// How high the place to write is before the posts.
    composer_high: Rc<Cell<Pixels>>,
    /// Where the posts were when a new one was opened over them.
    left_at: Point<Pixels>,
    chat: Chat,
    /// What is open under the text that is being written.
    tray: Option<Tray>,
    emojis: Entity<EmojiPicker>,
    /// The name of the game that is being looked for.
    game: Entity<TextInput>,
    /// Who is looked for in the lists of people, or the address of a new friend.
    person: Entity<TextInput>,
    /// The name of a new voice room, and whether it is being written.
    room: Entity<TextInput>,
    naming_room: bool,
    /// What is open under the controls of the call.
    call_options: Option<CallOptions>,
    /// The address of the person was just copied.
    copied: Copied,
    games: ScrollbarState,
    picking: Option<Task<()>>,
    /// The GIFs that are in sight, which are the ones that move.
    seen: Rc<RefCell<BTreeSet<String>>>,
    /// Which picture is seen of the posts that were turned.
    turned: HashMap<String, usize>,
    /// Where the menu was asked for with the right button. Without it, it is under its button.
    menu_at: Option<Point<Pixels>>,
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
        let (game, person, room) = (field(), field(), field());
        let chat = Chat::new(field(), cx);
        room.update(cx, |field, _| field.set_max_len(Some(80)));
        text.update(cx, |field, _| {
            field.set_max_len(Some(POST_LETTERS));
            (field.rows, field.most_rows) = (2, 10);
        });
        let social = Self {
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
            viewing: None,
            covering: false,
            window: WindowState::default(),
            stretching: None,
            talk_scroll: ScrollbarState::new(),
            comment,
            edit,
            text,
            draft: Draft::default(),
            composer_high: Rc::default(),
            left_at: Point::default(),
            chat,
            tray: None,
            emojis: tray::emojis(cx),
            game,
            person,
            room,
            naming_room: false,
            call_options: None,
            copied: Copied::default(),
            games: ScrollbarState::new(),
            picking: None,
            seen: Rc::default(),
            turned: HashMap::new(),
            menu_at: None,
            needs: Needs::default(),
        };
        social.receive_pasted(cx);
        social
    }

    pub fn is_open(&self) -> bool {
        self.slide.target() == 1.
    }

    fn turn(&mut self, open: bool, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.slide.turn(f32::from(u8::from(open)), (!self.still).then_some(SLIDE), now);
        self.leave_post(cx);
        self.stretching = None;
        self.viewing = None;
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
        if self.viewing.take().is_some() {
            cx.notify();
            return true;
        }
        if !self.is_open() {
            return false;
        }
        if !self.leave_menu() && self.editing.take().is_none() && !self.leave_post(cx) {
            match self.view {
                View::Posts if self.tray.take().is_some() => {}
                View::Posts => self.close(cx),
                _ => self.leave_view(cx),
            }
        }
        cx.notify();
        true
    }

    /// Goes back to what the view was opened from.
    fn leave_view(&mut self, cx: &mut Context<Self>) {
        match self.view {
            View::Chat(from) => self.show(View::Members(from), cx),
            View::Compose => {
                self.show(View::Posts, cx);
                self.scroll.scroll.set_offset(self.left_at);
            }
            _ => self.show(View::Posts, cx),
        }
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

    /// Asks for `event` when the button `id` is pressed for the second time.
    fn press_risky(&mut self, id: &str, event: &Event, cx: &mut Context<Self>) {
        if self.is_sure(id) {
            self.asked = Some(id.to_owned());
            cx.emit(event.clone());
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
}

impl Render for Social {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.cover_screen(window);
        let now = cx.background_executor().now();
        let open = self.slide.value(now);
        let Some(shell) = self.shell.upgrade() else { return div() };
        if open == 0. && !self.is_open() {
            return self.viewer_alone(&shell, window, cx);
        }
        if std::mem::take(&mut self.arriving) {
            window.focus(&self.focus);
        }
        if self.slide.moving(now) || self.spread.moving(now) {
            window.request_animation_frame();
        }
        self.follow_chat(&shell, window, cx);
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
        let room = (self.room.clone(), look.text(s, "room_name"), 13.);
        let chat = (self.chat.field.clone(), look.text(s, "write_message"), 13.5);
        let placeholders = placeholders.into_iter().chain([game, person, room, chat]);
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
        let chat_bar = vertical_scrollbar(
            "social-chat-scroll",
            &self.chat.scroll,
            2.,
            |s: &mut Self, hover, _| s.chat.scroll.hover = hover,
            |s, y, _| s.chat.scroll.start_thumb_drag(y),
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
        let find = |id: &String| posts.iter().find(|post| post.id == *id).cloned();
        let seen = seen.and_then(find);
        let viewed = self.viewed(&posts);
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
            View::Posts => div().child(self.posts(s, &mut needs, games_bar, look, cx)),
            View::Members(circle) => middle(self.people(s, *circle, &mut needs, narrow, cx)),
            View::Compose => middle(self.composer(s, &mut needs, games_bar, narrow, cx)),
            View::Chat(_) => self.chat_page(s, &mut needs, chat_bar, look, cx),
        };
        // The conversation has its field always in sight, and scrolls by itself.
        let content = if matches!(self.view, View::Chat(_)) {
            content
        } else {
            let list = div()
                .id("social-content")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll.scroll)
                .p(look.px(PADDING))
                .child(content);
            div().relative().flex_1().min_h_0().child(list).children(bar)
        };
        let opened = seen.map(|post| {
            let high = f32::from(window.viewport_size().height) - titlebar::HEIGHT;
            let size = size(px(widths.post), px(high));
            self.opened_post(s, &post, &mut needs, talk_bar, size, look, cx)
        });
        let viewer = viewed
            .and_then(|post| self.viewer(s, &post, &mut needs, window.viewport_size(), look, cx));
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
        let panel = div()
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
                    .on_drop(cx.listener(|s, files: &ExternalPaths, _, cx| {
                        s.bring(files.paths().to_vec(), cx);
                    }))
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
                                    .map(|d| drags_thumb(d, |s| &mut s.scroll, cx))
                                    .flex()
                                    .flex_col()
                                    .child(header)
                                    .child(content),
                            )
                            .children(opened.map(|post| {
                                inside(widths.post).opacity((spread * 1.8).min(1.)).child(post)
                            })),
                    )
                    .when(spread == 0. && open == 1., |d| d.child(self.edge(on_left, look, cx))),
            )
            .children(self.stretcher(on_left, look, cx));
        div().absolute().inset_0().child(panel).children(viewer)
    }
}
