//! A post: who, what it says and shows, the like and what was said about it.
use super::*;
use crate::widgets::member_card;
use peligames_desktop::matrix::chat::{Backdrop, MediaKind};

/// How many GIFs move at the same time. Each one is whole in the memory.
const MOVING: usize = 3;
/// How many lines of the text are in the list, alone and with a picture. The opened post has all.
const ALONE: usize = 10;
const UNDER: usize = 4;

impl Social {
    pub(super) fn card(
        &self,
        s: &Shell,
        post: &Post,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let selector = format!("social-post-{}", post.id);
        let round = look.px(15.);
        let corners = Corners { top_left: round, top_right: round, ..Default::default() };
        let text = post.text.clone().map(|text| self.words(post, text, look, cx));
        let (alone, under) = if post.media.is_some() { (None, text) } else { (text, None) };
        let frame = post.media.as_ref().map(|media| self.frame(s, post, media, look, cx));
        div()
            .debug_selector(move || selector)
            .w_full()
            .flex()
            .flex_col()
            .rounded(look.px(16.))
            .border_1()
            .border_color(look.border)
            .bg(look.surface)
            .child(self.author(s, post, corners, look, cx))
            .children(alone)
            .children(frame)
            .child(self.actions(post, look, cx))
            .children(under)
            .children(self.last_said(s, post, needs, look, cx))
    }

    /// The text of a post in the list, which opens it.
    fn words(&self, post: &Post, text: String, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        let alone = post.media.is_none();
        let id = format!("social-words-{}", post.id);
        let (selector, post) = (id.clone(), post.id.clone());
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .w_full()
            .px(look.px(14.))
            .pb(look.px(8.))
            .cursor_pointer()
            .on_click(cx.listener(move |s, _, window, cx| s.open_post(&post, false, window, cx)))
            .map(|d| if alone { look.large(d).pt(look.px(6.)) } else { d })
            .child(div().line_clamp(if alone { ALONE } else { UNDER }).child(text))
    }

    /// The picture, the GIF or the video of a post in the list.
    fn frame(
        &self,
        s: &Shell,
        post: &Post,
        media: &PostMedia,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = format!("social-open-{}", post.id);
        let (selector, open) = (id.clone(), post.id.clone());
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .relative()
            .w_full()
            .h(look.px(look.wide * 9. / 16.))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(palette(cx).card2)
            .cursor_pointer()
            .on_click(cx.listener(move |s, _, window, cx| s.open_post(&open, false, window, cx)))
            .child(s.post_picture(media, ObjectFit::Cover, look.px(40.), cx))
            .children((media.kind == MediaKind::Gif).then(|| self.watch(&media.url, cx)))
            .children(self.player(s, post, "social", look, cx))
    }

    /// The button that plays the video of `post`, in the middle of what it is in.
    pub(super) fn player(
        &self,
        s: &Shell,
        post: &Post,
        prefix: &str,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let play = post.id.clone();
        let button = s.play_button(post, prefix, look.px(58.), cx)?;
        let button = button.on_click(cx.listener(move |_, _, _, cx| {
            cx.stop_propagation();
            cx.emit(Event::Play(play.clone()));
        }));
        let middle = div().absolute().inset_0().flex().items_center().justify_center();
        Some(middle.child(button))
    }

    /// Notes whether a GIF is in sight, to be there whole only then.
    fn watch(&self, url: &str, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (seen, url, social) = (self.seen.clone(), url.to_owned(), cx.weak_entity());
        canvas(
            move |bounds, window, cx| {
                let here = window.content_mask().bounds.intersects(&bounds);
                let mut seen = seen.borrow_mut();
                if if here { seen.insert(url) } else { seen.remove(&url) } {
                    cx.defer(move |cx| {
                        let _ = social.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn gifs_in_sight<'a>(&self, posts: impl Iterator<Item = &'a Post>) -> Vec<String> {
        let seen = self.seen.borrow();
        let media = posts.filter_map(|post| post.media.as_ref());
        let gifs = media.filter(|media| media.kind == MediaKind::Gif && seen.contains(&media.url));
        gifs.take(MOVING).map(|media| media.url.clone()).collect()
    }

    /// Who posted. `corners` are the ones of what it is on top of.
    pub(super) fn author(
        &self,
        s: &Shell,
        post: &Post,
        corners: Corners<Pixels>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let about = [post.game.clone(), Some(s.time_since(post.sent_ms))];
        let about: Vec<_> = about.into_iter().flatten().collect();
        let mine = s.community.session.user_id.as_deref() == Some(&post.author);
        let post_id = post.id.clone();
        let (key, change) = if mine {
            ("delete", GalleryChange::Delete { post: post_id })
        } else {
            ("report", GalleryChange::Report { post: post_id })
        };
        let card = s.member_card(&post.author);
        let backdrop = card.map_or(Backdrop::None, |card| card.style.backdrop);
        let ink = member_card::ink(backdrop);
        look.row(12.)
            .relative()
            .p(look.px(12.))
            .children(member_card::backdrop(backdrop, corners))
            .when_some(ink, |d, [ink, _]| d.text_color(ink))
            .child(look.avatar(s, &post.author, 38.))
            .child(
                div().flex_1().min_w_0().flex().child(
                    member_card::label(backdrop, look.scale)
                        .child(look.name(s, s.community.short_name(&post.author), card, cx))
                        .child(
                            look.note(about.join(" · "))
                                .truncate()
                                .when_some(ink, |d, [_, quiet]| d.text_color(quiet)),
                        ),
                ),
            )
            .child(
                member_card::solid(backdrop, look.px(10.), cx).flex_shrink_0().child(self.risky(
                    s,
                    format!("social-{key}-{}", post.id),
                    key,
                    change,
                    look,
                    cx,
                )),
            )
    }

    /// Something that is only done when it is pressed twice.
    pub(super) fn risky(
        &self,
        s: &Shell,
        id: String,
        key: &str,
        change: GalleryChange,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (icon, work) = match key {
            "report" => ("runner-warning", Work::Report),
            _ => ("library-trash", Work::Delete),
        };
        let asked = |_: &_| self.asked.as_ref() == Some(&id);
        let since = s.community.gallery.working(&work).filter(asked);
        let button = if self.sure.as_ref() == Some(&id) {
            look.button(id.clone(), icon, look.text(s, "sure"), true)
        } else {
            look.icon_button(id.clone(), icon, look.text(s, key))
        };
        let since = look.working(since, 8., s.preferences.reduce_motion);
        button.relative().children(since).on_click(cx.listener(move |s, _, _, cx| {
            if s.is_sure(&id) {
                s.asked = Some(id.clone());
                cx.emit(Event::Change(change.clone()));
            }
            cx.notify();
        }))
    }

    pub(super) fn actions(&self, post: &Post, look: Look, cx: &Context<Self>) -> Div {
        let action = |id: String, icon: &str, ink: Hsla, count: usize| {
            let accent = look.accent;
            let selector = id.clone();
            look.row(7.)
                .id(SharedString::from(id))
                .debug_selector(move || selector)
                .h(look.px(34.))
                .px(look.px(10.))
                .rounded(look.px(9.))
                .cursor_pointer()
                .hover(move |d| d.bg(accent.opacity(0.16)))
                .font_weight(FontWeight::SEMIBOLD)
                .child(icon_colored(icon, ink).size(look.px(20.)))
                .child(count.to_string())
        };
        let (heart, ink) = if post.liked {
            ("library-heart-filled", rgb(0xff5d73).into())
        } else {
            ("library-heart", look.muted)
        };
        let (like, talk) = (post.id.clone(), post.id.clone());
        look.row(4.)
            .px(look.px(6.))
            .py(look.px(4.))
            .child(
                action(format!("social-like-{}", post.id), heart, ink, post.likes)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Event::Like(like.clone())))),
            )
            .child(
                action(
                    format!("social-comment-{}", post.id),
                    "community-comment",
                    look.muted,
                    post.comments,
                )
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.open_post(&talk, true, window, cx);
                })),
            )
    }
}
