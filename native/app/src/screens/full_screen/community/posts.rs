//! What the community posted, one under the other.
use super::*;
use crate::screens::{
    community::gallery::{Gallery, Post},
    full_screen::side::Kind,
};
use peligames_desktop::navigation_sound::Tone;

const POST: &str = "full-screen-post-";
/// The like and the comments of a post, pressed in its card.
const LIKE: &str = "full-screen-like-";
const COMMENT: &str = "full-screen-comment-";
/// How many letters of a post without a picture fit in a line, counting on wide ones, how high
/// the line is, and how many there are before the post is opened.
const LETTERS: usize = 46;
const WORDS: f32 = 30.;
const MOST: usize = 8;
/// With it a whole post fits in the screen, under the buttons.
const WIDTH: f32 = 560.;
/// The parts of a card, from its top.
const AUTHOR: f32 = 66.;
const PICTURE: f32 = WIDTH * 9. / 16.;
const ACTIONS: f32 = 48.;
const LINE: f32 = 26.;
const END: f32 = 8.;
/// Each thing to press in the row of the actions, which begins at `SIDE`.
const ACTION: f32 = 84.;
const SIDE: f32 = 10.;
/// How many posts are asked for at a time.
const PAGE: usize = 12;

impl FullScreen {
    pub(super) fn press_post(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        let post = id.strip_prefix(POST).map(str::to_owned);
        let known = post.is_some();
        if let Some(post) = post {
            self.open_side(Kind::Post(post), cx);
        }
        known
    }

    /// The post that is open or, with nothing over them, the one in focus.
    pub(in super::super) fn chosen_post(&self) -> Option<String> {
        let focused = || self.library.nav.current()?.id.strip_prefix(POST).map(str::to_owned);
        match self.open_post() {
            Some(post) => Some(post),
            None if self.in_community() && !self.covered() => focused(),
            None => None,
        }
    }

    pub(super) fn posts_page(
        &self,
        s: &Shell,
        page: &mut Page,
        needs: &mut Needs,
        metrics: &Metrics,
        cx: &App,
    ) -> Option<(&'static str, &'static str)> {
        let working = s.community.gallery.opening();
        let message = |page: &mut Page, text, button| {
            page.message(text, button, self, metrics, cx);
            None
        };
        match s.gallery() {
            Gallery::Disconnected | Gallery::Loading => {
                return message(page, "community_loading", None);
            }
            Gallery::Missing { .. } | Gallery::Outside if working => {
                return message(page, "gallery_opening", None);
            }
            Gallery::Missing { can_create: true } => {
                let button = (CREATE, "plus", self.text("create_gallery", cx));
                return message(page, "gallery_create", Some(button));
            }
            Gallery::Missing { can_create: false } => {
                return message(page, "gallery_missing", None);
            }
            Gallery::Outside => {
                let button = (JOIN, "matrix-people", self.text("join_gallery", cx));
                return message(page, "gallery_outside", Some(button));
            }
            Gallery::Open => {}
        }
        let posts = s.posts();
        needs.posts = PAGE;
        if posts.is_empty() {
            let button = (NEW, "library-edit", self.text("new_post_button", cx));
            return message(page, "no_posts", Some(button));
        }
        let scroll = -f32::from(self.community.roll.scroll.offset().y);
        let view = metrics.body_height();
        for (index, post) in posts.iter().enumerate() {
            let comment = s.comments(&post.id).pop().map(|comment| {
                format!(
                    "{}: {}",
                    s.community.short_name(&comment.sender),
                    comment.body.replace('\n', " ")
                )
            });
            let content = content_height(post);
            // Under a picture there is only one line of the text.
            let under = post.text.as_ref().filter(|_| post.cover().is_some());
            let lines = [under.map(|text| text.replace('\n', " ")), comment];
            let written = lines.iter().flatten().count() as f32 * LINE;
            let area = page.column(WIDTH, AUTHOR + content + ACTIONS + written + END, metrics);
            let (top, bottom) = (f32::from(area.top()), f32::from(area.bottom()));
            // One before and after, to be ready before it is seen.
            let near = bottom > scroll - view && top < scroll + 2. * view;
            if near {
                let media = post.cover();
                needs.pictures.extend(media.and_then(PostMedia::picture).cloned());
                let gif = media.filter(|media| media.kind == MediaKind::Gif);
                needs.whole.extend(gif.map(|media| media.url.clone()));
                needs.people.push(post.author.clone());
                needs.posts = needs.posts.max((index / PAGE + 2) * PAGE);
            }
            let face = self.post_card(s, post, near, lines, metrics, cx);
            page.put(format!("{POST}{}", post.id), "posts", area, RADIUS, face);
            let muted = rgb(palette(cx).muted).into();
            let (icon, ink) = heart(post, cx);
            let actions = [
                (LIKE, icon, ink, post.likes),
                (COMMENT, "community-comment", muted, post.comments),
            ];
            for (index, (id, icon, ink, count)) in actions.into_iter().enumerate() {
                let left = metrics.px(SIDE + index as f32 * (ACTION + 4.));
                let top = metrics.px(AUTHOR + content + 5.);
                let place = Bounds::new(
                    area.origin + point(left, top),
                    size(metrics.px(ACTION), metrics.px(ACTIONS - 10.)),
                );
                page.spot(format!("{id}{}", post.id), place, action(icon, ink, count, metrics));
            }
        }
        Some(("library-edit", "new_post_button"))
    }

    /// The mouse pressed something inside a card.
    pub(super) fn press_spot(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(post) = id.strip_prefix(LIKE) {
            cx.emit(Event::Community(Ask::Like(post.to_owned())));
        } else if let Some(post) = id.strip_prefix(COMMENT) {
            self.open_side(Kind::Post(post.to_owned()), cx);
            self.begin_writing(Purpose::Comment, String::new(), cx);
        }
        self.sound(Tone::Confirm, cx);
        cx.notify();
    }

    fn post_card(
        &self,
        s: &Shell,
        post: &Post,
        near: bool,
        lines: [Option<String>; 2],
        metrics: &Metrics,
        cx: &App,
    ) -> Div {
        let colors = palette(cx);
        let muted = Hsla::from(rgb(colors.muted));
        let about = [post.game.clone(), Some(s.time_since(post.sent_ms))];
        let about: Vec<_> = about.into_iter().flatten().collect();
        let [under, comment] = lines;
        let author = s.community.short_name(&post.author);
        let card = s.member_card(&post.author);
        let backdrop = card.map_or(Backdrop::None, |card| card.style.backdrop);
        let ink = member_card::ink(backdrop);
        let round = metrics.px(RADIUS - 1.);
        let corners = Corners { top_left: round, top_right: round, ..Default::default() };
        let line = |text: String| {
            div()
                .flex_shrink_0()
                .h(metrics.px(LINE))
                .px(metrics.px(SIDE + 8.))
                .text_size(metrics.px(SMALL + 1.))
                .child(div().w_full().truncate().child(text))
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .rounded(metrics.px(RADIUS))
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.surface))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .h(metrics.px(AUTHOR))
                    .px(metrics.px(SIDE + 8.))
                    .flex()
                    .items_center()
                    .gap(metrics.px(14.))
                    .children(member_card::backdrop(backdrop, corners))
                    .when_some(ink, |d, [ink, _]| d.text_color(ink))
                    .child(avatar(s, &post.author, 42., metrics, cx))
                    .child(
                        div().flex_1().min_w_0().flex().child(
                            member_card::label(backdrop, metrics.of(1.))
                                .child(styled_name(s, author, card, BODY, metrics, cx))
                                .child(
                                    note(about.join(" · "), metrics, cx)
                                        .when_some(ink, |d, [_, quiet]| d.text_color(quiet)),
                                ),
                        ),
                    ),
            )
            .child(match post.cover() {
                Some(media) => div()
                    .relative()
                    .flex_shrink_0()
                    .w_full()
                    .h(metrics.px(PICTURE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .overflow_hidden()
                    .bg(colors.card2)
                    .when(near, |d| {
                        d.child(s.post_picture(media, ObjectFit::Cover, metrics.px(44.), cx))
                    })
                    .children(post.count(0).map(|count| {
                        div()
                            .absolute()
                            .right(metrics.px(12.))
                            .top(metrics.px(12.))
                            .px(metrics.px(12.))
                            .py(metrics.px(4.))
                            .rounded_full()
                            .bg(black().opacity(0.62))
                            .text_color(white())
                            .child(count)
                    }))
                    // It is pressed in the open post.
                    .children(s.play_button(post, "full-screen-card", metrics.px(64.), cx).map(
                        |button| {
                            let middle = div().absolute().inset_0().flex();
                            middle.items_center().justify_center().child(button)
                        },
                    )),
                None => div()
                    .flex_shrink_0()
                    .h(metrics.px(content_height(post)))
                    .px(metrics.px(SIDE + 8.))
                    .py(metrics.px(8.))
                    .text_size(metrics.px(BODY + 3.))
                    .line_height(metrics.px(WORDS))
                    .children(post.text.clone().map(|text| div().line_clamp(MOST).child(text))),
            })
            // What can be pressed is drawn over it.
            .child(div().flex_shrink_0().h(metrics.px(ACTIONS)))
            .children(under.map(&line))
            .children(comment.map(|text| line(text).text_color(muted)))
    }
}

/// How high the picture of a post is, or its text when there is no picture.
fn content_height(post: &Post) -> f32 {
    if post.cover().is_some() {
        return PICTURE;
    }
    let lines = post.text.iter().flat_map(|text| text.lines());
    let lines: usize = lines.map(|line| line.chars().count().div_ceil(LETTERS).max(1)).sum();
    lines.clamp(1, MOST) as f32 * WORDS + 16.
}

/// An icon with how many there are of it.
fn action(icon: &str, ink: Hsla, count: usize, metrics: &Metrics) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .gap(metrics.px(8.))
        .text_size(metrics.px(SMALL + 2.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon_colored(icon, ink).size(metrics.px(24.)))
        .child(count.to_string())
}

/// The heart of a post, full for who liked it.
pub(super) fn heart(post: &Post, cx: &App) -> (&'static str, Hsla) {
    if post.liked {
        ("library-heart-filled", rgb(0xff5d73).into())
    } else {
        ("library-heart", rgb(palette(cx).muted).into())
    }
}
