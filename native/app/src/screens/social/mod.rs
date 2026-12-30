//! The panel of the community in the window: the posts and who is around. It slides in from the
//! side where the dock is not. What is shown and done belongs to `screens::community`; this only
//! draws it and asks for it.
mod card;
mod comments;
mod compose;
mod editor;
mod host;
mod members;
mod parts;
#[cfg(all(test, feature = "ui-tests"))]
mod tests;

pub(crate) use host::attach;

use crate::{
    screens::{
        community::gallery::{Gallery, GalleryChange, Needs, Post, Work},
        titlebar,
    },
    state::Shell,
    widgets::{
        dialog::backdrop_blur,
        glide::Glide,
        icons::{icon_colored, loading_ring},
        input::TextInput,
        palette,
        scrollbar::{ScrollbarState, vertical_scrollbar},
    },
};
use compose::Draft;
use gpui::{prelude::*, *};
use parts::Look;
use peligames_desktop::{dock::Position, matrix::chat::CardStyle};
use std::time::Duration;

const SLIDE: Duration = Duration::from_millis(260);
const WIDTH: f32 = 430.;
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
    /// Goes to the page where the account is connected.
    Connect,
    /// The look that was chosen. Only a member keeps it.
    Card(CardStyle),
    /// Shows the look to the others again, after a failure.
    SendCard,
    /// Goes to where someone becomes a member, and to where one is recognized.
    Join,
    Discord,
}

#[derive(Default)]
enum View {
    #[default]
    Posts,
    Members,
    Compose(Draft),
    Card,
}

pub(crate) struct Social {
    shell: WeakEntity<Shell>,
    slide: Glide,
    /// Whether the person prefers no movement, as the last frame knew.
    still: bool,
    focus: FocusHandle,
    scroll: ScrollbarState,
    view: View,
    shown: usize,
    /// The post whose comments are all open.
    thread: Option<String>,
    /// The comment that is being written again.
    editing: Option<String>,
    /// What was already pressed once and waits for the second.
    sure: Option<String>,
    /// What was asked of the server by one of those.
    asked: Option<String>,
    /// The post whose picture is open over the window.
    whole: Option<String>,
    comment: Entity<TextInput>,
    edit: Entity<TextInput>,
    caption: Entity<TextInput>,
    picking: Option<Task<()>>,
    /// The look that is being tried by who cannot keep one.
    trial: Option<CardStyle>,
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
        let (comment, edit, caption) = (field(), field(), field());
        Self {
            shell,
            slide: Glide::default(),
            still: false,
            focus: cx.focus_handle(),
            scroll: ScrollbarState::new(),
            view: View::Posts,
            shown: PAGE,
            thread: None,
            editing: None,
            sure: None,
            asked: None,
            whole: None,
            comment,
            edit,
            caption,
            picking: None,
            trial: None,
            needs: Needs::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.slide.target() == 1.
    }

    fn turn(&mut self, open: bool, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        self.slide.turn(f32::from(u8::from(open)), (!self.still).then_some(SLIDE), now);
        self.whole = None;
        self.sure = None;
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
        if self.whole.take().is_none() && self.editing.take().is_none() {
            match self.view {
                View::Posts => self.close(cx),
                View::Members | View::Compose(_) | View::Card => self.show(View::Posts, cx),
            }
        }
        cx.notify();
        true
    }

    fn show(&mut self, view: View, cx: &mut Context<Self>) {
        self.view = view;
        self.sure = None;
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

    /// Ends the step that asked for `change`, now that it was done.
    fn changed(&mut self, change: &GalleryChange, cx: &mut Context<Self>) {
        match change {
            GalleryChange::Post { .. } => self.show(View::Posts, cx),
            GalleryChange::Comment { .. } => self.comment.update(cx, |field, cx| field.clear(cx)),
            GalleryChange::Edit { .. } => self.editing = None,
            _ => {}
        }
        cx.notify();
    }

    fn header(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Div {
        let title = match self.view {
            View::Posts => "title",
            View::Members => "members",
            View::Compose(_) => "new_post",
            View::Card => "my_card",
        };
        let inside = !matches!(self.view, View::Posts);
        look.row(12.)
            .flex_shrink_0()
            .h(look.px(58.))
            .px(look.px(16.))
            .border_b_1()
            .border_color(palette(cx).line)
            .when(inside, |d| {
                let back = look.icon_button("social-back", "installer-back", look.text(s, "back"));
                d.child(back.on_click(cx.listener(|s, _, _, cx| s.show(View::Posts, cx))))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(look.px(17.))
                    .font_weight(FontWeight::BOLD)
                    .child(look.text(s, title)),
            )
            .when(!inside && s.community.session.user_id.is_some(), |d| {
                let card =
                    look.button("social-my-card", "interface", look.text(s, "my_card"), false);
                d.child(card.on_click(cx.listener(|s, _, _, cx| s.show(View::Card, cx))))
            })
            .when(!inside && s.gallery() == Gallery::Open, |d| {
                let post = look.button("social-post", "library-edit", look.text(s, "post"), true);
                d.child(post.on_click(cx.listener(|s, _, _, cx| s.pick(cx))))
            })
            .child(
                look.icon_button("social-close", "close", look.text(s, "close"))
                    .on_click(cx.listener(|s, _, _, cx| s.close(cx))),
            )
    }

    /// Why there are no posts, with what to do about it.
    fn message(
        &self,
        s: &Shell,
        key: &str,
        button: Option<(&str, Event)>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let opening = s.community.gallery.working(&Work::Open);
        div()
            .py(look.px(70.))
            .px(look.px(24.))
            .flex()
            .flex_col()
            .items_center()
            .gap(look.px(18.))
            .text_center()
            .text_color(look.muted)
            .child(icon_colored("matrix-people", look.accent).size(look.px(40.)))
            .child(look.shared(s, key))
            .children(button.map(|(label, event)| {
                look.button("social-action", "matrix-people", look.shared(s, label), true)
                    .children(look.working(opening, 10., self.still))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
            }))
    }

    fn posts(&mut self, s: &Shell, needs: &mut Needs, look: Look, cx: &Context<Self>) -> Div {
        let change = Event::Change;
        let (key, button) = match s.gallery() {
            Gallery::Open => return self.feed(s, needs, look, cx),
            Gallery::Disconnected => ("connect_matrix", Some(("open_matrix", Event::Connect))),
            Gallery::Loading => ("community_loading", None),
            Gallery::Missing { can_create: false } => ("gallery_missing", None),
            Gallery::Missing { can_create: true } => {
                ("gallery_create", Some(("create_gallery", change(GalleryChange::Create))))
            }
            Gallery::Outside => {
                ("gallery_outside", Some(("join_gallery", change(GalleryChange::Join))))
            }
        };
        self.message(s, key, button, look, cx)
    }

    fn feed(&mut self, s: &Shell, needs: &mut Needs, look: Look, cx: &Context<Self>) -> Div {
        let posts = s.posts();
        let list = &self.scroll.scroll;
        let (end, here) = (list.max_offset().height, -list.offset().y);
        if end > px(0.) && end - here < look.px(900.) && self.shown <= posts.len() {
            self.shown += PAGE;
        }
        needs.posts = self.shown + PAGE;
        let list = div().flex().flex_col().gap(look.px(16.)).child(self.around(s, look, needs, cx));
        if posts.is_empty() {
            return list.child(self.message(s, "no_posts", None, look, cx));
        }
        let all = self.shown > posts.len();
        list.children(posts.iter().take(self.shown).map(|post| {
            needs.pictures.push(post.picture.clone());
            needs.people.push(post.author.clone());
            self.card(s, post, needs, look, cx)
        }))
        .when(all, |d| {
            let end = look.text(s, "end");
            d.child(look.note(end).py(look.px(10.)).text_center())
        })
    }

    /// The picture of a post as it was sent, over the window.
    fn whole_picture(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Option<AnyElement> {
        let post = self.whole.as_ref()?;
        let post = s.posts().into_iter().find(|p| p.id == *post)?;
        let content = match s.community.media.picture(&post.picture) {
            Some(picture) => {
                img(picture.clone()).size_full().object_fit(ObjectFit::Contain).into_any_element()
            }
            None => loading_ring(cx, look.px(40.), s.preferences.reduce_motion),
        };
        Some(
            div()
                .id("social-picture")
                .debug_selector(|| "social-picture".into())
                .occlude()
                .absolute()
                .inset_0()
                .p(look.px(28.))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000d8))
                .cursor_pointer()
                .child(content)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.whole = None;
                    cx.notify();
                }))
                .into_any_element(),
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
        if self.slide.moving(now) {
            window.request_animation_frame();
        }
        let s = shell.read(cx);
        self.still = s.preferences.reduce_motion;
        let look = Look::of(s.preferences.scale, cx);
        let placeholders = [
            (&self.comment, "write_comment"),
            (&self.edit, "write_comment"),
            (&self.caption, "write_caption"),
        ];
        let placeholders = placeholders.map(|(field, key)| (field.clone(), look.shared(s, key)));
        for (field, placeholder) in placeholders {
            look.settle(&field, placeholder, cx);
        }
        let s = shell.read(cx);
        let mut needs = Needs::default();
        let content = match &self.view {
            View::Posts => self.posts(s, &mut needs, look, cx),
            View::Members => self.members(s, &mut needs, look, cx),
            View::Compose(draft) => self.composer(s, draft, &mut needs, look, cx),
            View::Card => self.card_editor(s, &mut needs, look, cx),
        };
        let whole = self.whole_picture(s, look, cx);
        needs.whole = self.whole.as_ref().and_then(|id| {
            s.posts().into_iter().find(|post| post.id == *id).map(|post| post.picture)
        });
        let on_left = s.dock_position() == Position::Right;
        let room = f32::from(window.viewport_size().width) - 40.;
        let width = (WIDTH * look.scale).min(room);
        let hidden = px(-width * (1. - open));
        let colors = palette(cx);
        let header = self.header(s, look, cx);
        if self.needs != needs {
            self.needs = needs;
            // The shell looks at them before the next frame.
            cx.emit(Event::Load);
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
        div()
            .absolute()
            .top(px(titlebar::HEIGHT))
            .bottom_0()
            .left_0()
            .right_0()
            .overflow_hidden()
            .child(
                div()
                    .id("social-panel")
                    .debug_selector(|| "social-panel".into())
                    .track_focus(&self.focus)
                    .occlude()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(px(width))
                    .map(|d| {
                        if on_left {
                            d.left(hidden).border_r_1()
                        } else {
                            d.right(hidden).border_l_1()
                        }
                    })
                    .border_color(colors.line)
                    .flex()
                    .flex_col()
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
                    .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                        if s.scroll.drag.is_some() {
                            s.scroll.drag_to(f32::from(event.position.y));
                            cx.notify();
                        }
                    }))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            if s.scroll.end_thumb_drag() {
                                cx.notify();
                            }
                        }),
                    )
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
                                    .p(look.px(14.))
                                    .child(content),
                            )
                            .children(bar),
                    ),
            )
            // Over the panel too.
            .children(whole)
    }
}
