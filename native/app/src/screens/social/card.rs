//! A post: who, the picture, the like and what was said about it.
use super::{parts::name_of, *};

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
        let picture = s.community.media.picture(&post.picture).cloned();
        let id = post.id.clone();
        let frame = div()
            .id(SharedString::from(format!("social-open-{}", post.id)))
            .debug_selector({
                let id = format!("social-open-{}", post.id);
                move || id
            })
            .w_full()
            .h(look.px((WIDTH - 30.) * 9. / 16.))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .bg(palette(cx).card2)
            .cursor_pointer()
            .on_click(cx.listener(move |s, _, _, cx| {
                s.whole = Some(id.clone());
                cx.notify();
            }))
            .map(|d| match picture {
                Some(picture) => d.child(img(picture).size_full().object_fit(ObjectFit::Cover)),
                None => d.child(loading_ring(cx, look.px(28.), s.preferences.reduce_motion)),
            });
        div()
            .debug_selector(move || selector)
            .w_full()
            .flex()
            .flex_col()
            .rounded(look.px(16.))
            .border_1()
            .border_color(look.border)
            .bg(look.surface)
            .child(self.author(s, post, look, cx))
            .child(frame)
            .child(self.actions(post, look, cx))
            .children(
                post.caption
                    .clone()
                    .map(|caption| div().px(look.px(14.)).pb(look.px(8.)).child(caption)),
            )
            .child(self.talk(s, post, needs, look, cx))
    }

    fn author(&self, s: &Shell, post: &Post, look: Look, cx: &Context<Self>) -> Div {
        let about = [post.game.clone(), Some(s.time_since(post.sent_ms))];
        let about: Vec<_> = about.into_iter().flatten().collect();
        let mine = s.community.session.user_id.as_deref() == Some(&post.author);
        let post_id = post.id.clone();
        let (key, change) = if mine {
            ("delete", GalleryChange::Delete { post: post_id })
        } else {
            ("report", GalleryChange::Report { post: post_id })
        };
        look.row(10.)
            .p(look.px(12.))
            .child(look.avatar(s, &post.author, 38.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name_of(s, &post.author)),
                    )
                    .child(look.note(about.join(" · ")).truncate()),
            )
            .child(self.risky(s, format!("social-{key}-{}", post.id), key, change, look, cx))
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

    fn actions(&self, post: &Post, look: Look, cx: &Context<Self>) -> Div {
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
        let (like, thread) = (post.id.clone(), post.id.clone());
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
                    s.toggle_thread(&thread, window, cx);
                })),
            )
    }
}
