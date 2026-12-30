//! The pictures that the community posted, in rows.
use super::*;
use crate::screens::{
    community::gallery::{Gallery, Post},
    full_screen::side::Kind,
};

const POST: &str = "full-screen-post-";
const COLUMNS: usize = 3;
const FOOTER: f32 = 72.;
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
            let button = (NEW, "interface-image", self.text("post_picture", cx));
            return message(page, "no_posts", Some(button));
        }
        let picture = |width: f32| width * 9. / 16.;
        let footer = metrics.of(FOOTER);
        let areas = page.grid(posts.len(), COLUMNS, |width| picture(width) + footer, metrics);
        let scroll = -f32::from(self.community.roll.scroll.offset().y);
        let view = metrics.body_height();
        for (index, (post, area)) in posts.iter().zip(areas).enumerate() {
            let (top, bottom) = (f32::from(area.top()), f32::from(area.bottom()));
            // One row before and after, to be ready before it is seen.
            let room = bottom - top;
            let near = bottom > scroll - room && top < scroll + view + room;
            if near {
                needs.pictures.push(post.picture.clone());
                needs.people.push(post.author.clone());
                needs.posts = needs.posts.max((index / PAGE + 2) * PAGE);
            }
            let face = self.post_card(s, post, near, area.size, metrics, cx);
            page.put(format!("{POST}{}", post.id), "posts", area, RADIUS, face);
        }
        Some(("interface-image", "post_picture"))
    }

    fn post_card(
        &self,
        s: &Shell,
        post: &Post,
        near: bool,
        area: Size<Pixels>,
        metrics: &Metrics,
        cx: &App,
    ) -> Div {
        let colors = palette(cx);
        let radius = metrics.px(RADIUS - 1.);
        let picture = near.then(|| s.community.media.picture(&post.picture).cloned()).flatten();
        let count = |icon: &str, ink: Hsla, count: usize| {
            div()
                .flex()
                .items_center()
                .gap(metrics.px(5.))
                .child(icon_colored(icon, ink).size(metrics.px(18.)))
                .child(count.to_string())
        };
        let muted = Hsla::from(rgb(colors.muted));
        let (heart, ink) = heart(post, cx);
        let line = post.caption.clone().or_else(|| post.game.clone());
        let line = line.unwrap_or_else(|| age(s, post.sent_ms));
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
                    .w_full()
                    .h(area.height - metrics.px(FOOTER))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_t(radius)
                    .overflow_hidden()
                    .bg(colors.card2)
                    .map(|d| match picture {
                        Some(picture) => d.child(
                            img(picture).size_full().rounded_t(radius).object_fit(ObjectFit::Cover),
                        ),
                        None => d.child(
                            icon_colored("interface-image", muted.opacity(0.5))
                                .size(metrics.px(36.)),
                        ),
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .px(metrics.px(14.))
                    .flex()
                    .items_center()
                    .gap(metrics.px(10.))
                    .child(avatar(s, &post.author, 38., metrics, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(metrics.px(SMALL + 1.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name_of(s, &post.author)),
                            )
                            .child(note(line, metrics, cx)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .gap(metrics.px(12.))
                            .text_size(metrics.px(SMALL))
                            .text_color(muted)
                            .child(count(heart, ink, post.likes))
                            .child(count("community-comment", muted, post.comments)),
                    ),
            )
    }
}

/// The heart of a post, full for who liked it.
pub(super) fn heart(post: &Post, cx: &App) -> (&'static str, Hsla) {
    if post.liked {
        ("library-heart-filled", rgb(0xff5d73).into())
    } else {
        ("library-heart", rgb(palette(cx).muted).into())
    }
}
