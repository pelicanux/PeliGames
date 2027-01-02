//! The open post, in all of the panel, which gets wider for it: what it shows, and beside it what was said about it.
use super::*;
use peligames_desktop::matrix::chat::MediaKind;

/// The column with the comments, beside the picture.
const TALK: f32 = 360.;
/// The height of what is over a post that is only a text, with the way back.
const TOP: f32 = 58.;
/// A panel with less room than this has the comments under the picture.
const BESIDE: f32 = 820.;

impl Social {
    /// Opens `post`. With `write`, a comment can be written at once.
    pub(super) fn open_post(
        &mut self,
        post: &str,
        write: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.opened = Some(post.to_owned());
        self.spread_out(true, cx);
        self.editing = None;
        self.tray = None;
        self.leave_menu();
        self.comment.update(cx, |field, cx| field.clear(cx));
        self.talk_scroll.scroll.set_offset(Point::default());
        let focus = if write { self.comment.focus_handle(cx) } else { self.focus.clone() };
        window.focus(&focus);
        cx.notify();
    }

    /// The post in a place of this `room`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn opened_post(
        &self,
        s: &Shell,
        post: &Post,
        needs: &mut Needs,
        bar: Option<AnyElement>,
        room: Size<Pixels>,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let media = self.shown_of(post);
        if let Some(media) = media {
            let picture = media.picture().cloned();
            if media.kind == MediaKind::Video {
                needs.pictures.extend(picture);
            } else {
                needs.whole.extend(picture);
            }
        }
        // The others are there, small, as soon as they are turned to.
        needs.pictures.extend(post.media.iter().filter_map(PostMedia::picture).cloned());
        needs.people.push(post.author.clone());
        let beside = media.is_some() && room.width > look.px(BESIDE);
        let frame = |media: &PostMedia| {
            let picture = media.picture().and_then(|url| s.community.media.picture(url));
            // As high as the picture is in this width, and never most of the panel.
            let shape = picture.map_or(9. / 16., |picture| {
                let size = picture.size(0);
                size.height.0 as f32 / size.width.0.max(1) as f32
            });
            Self::has_menu(div(), menu::post_menu_id("social-opened", &post.id), cx)
                .relative()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .bg(black())
                .map(|d| {
                    if beside {
                        d.flex_1().min_w_0().h_full()
                    } else {
                        d.flex_shrink_0().w_full().h((room.width * shape).min(room.height * 0.45))
                    }
                })
                .child({
                    let (view, video) = (post.id.clone(), media.kind == MediaKind::Video);
                    div()
                        .id("social-opened-picture")
                        .debug_selector(|| "social-opened-picture".into())
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(s.post_picture(media, ObjectFit::Contain, look.px(48.), cx))
                        .when(!video, |d| {
                            d.cursor_pointer().on_click(
                                cx.listener(move |s, _, window, cx| s.view(&view, window, cx)),
                            )
                        })
                })
                .children(self.player(s, post, "social-opened", look, cx))
                .children(self.turns(s, post, "social-opened", 46., look, cx))
                .children(self.view_button(s, post, "social-opened", look, cx))
                .child(
                    div().absolute().top(look.px(14.)).left(look.px(14.)).child(
                        look.over_picture("social-close-post", "close", look.text(s, "back"), 40.)
                            .on_click(cx.listener(|s, _, window, cx| {
                                // What is under it shows the picture in the whole screen.
                                cx.stop_propagation();
                                s.close_post(window, cx);
                            })),
                    ),
                )
                .child(self.menu_over(s, post, "social-opened", look, cx))
        };
        let column = self.column(s, post, needs, bar, look, cx);
        // Over a picture there are only round buttons.
        let top = media.is_none().then(|| {
            let back = look
                .button("social-close-post", "installer-back", look.text(s, "back"), false)
                .on_click(cx.listener(|s, _, window, cx| s.close_post(window, cx)));
            let close = look
                .icon_button("social-close-all", "close", look.text(s, "close"))
                .on_click(cx.listener(|s, _, _, cx| s.close(cx)));
            look.row(0.)
                .justify_between()
                .flex_shrink_0()
                .h(look.px(TOP))
                .px(look.px(12.))
                .border_b_1()
                .border_color(look.border)
                .child(back)
                .child(close)
        });
        div()
            .id("social-opened")
            .debug_selector(|| "social-opened".into())
            .occlude()
            .map(|d| drags_thumb(d, |s| &mut s.talk_scroll, cx))
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette(cx).background))
            .children(top)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(!beside, |d| d.flex_col())
                    .children(media.map(frame))
                    .child(column.map(|d| {
                        if beside {
                            d.flex_shrink_0().w(look.px(TALK)).h_full()
                        } else {
                            d.w_full().flex_1().min_h_0()
                        }
                    })),
            )
    }

    pub(super) fn close_post(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_post(cx);
        window.focus(&self.focus);
        cx.notify();
    }

    /// Who posted, what was said and the field to say something.
    fn column(
        &self,
        s: &Shell,
        post: &Post,
        needs: &mut Needs,
        bar: Option<AnyElement>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let comments = s.comments(&post.id);
        needs.people.extend(comments.iter().map(|comment| comment.sender.clone()));
        let nothing = comments.is_empty().then(|| look.note(look.text(s, "no_comments")));
        let me = s.community.session.user_id.clone().unwrap_or_default();
        let talk = div()
            .id("social-talk")
            .debug_selector(|| "social-talk".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.talk_scroll.scroll)
            .p(look.px(14.))
            .flex()
            .flex_col()
            .gap(look.px(12.))
            .children(post.text.clone().map(|text| {
                let id = menu::post_menu_id("social-opened", &post.id);
                let words = Self::has_menu(div().child(text), id, cx);
                if post.media.is_empty() { look.large(words) } else { words }
            }))
            .child(
                self.actions(post, look, cx)
                    .mx(look.px(-8.))
                    .pb(look.px(8.))
                    .border_b_1()
                    .border_color(look.border),
            )
            .children(nothing)
            .children(comments.into_iter().map(|c| self.said(s, c, true, look, cx)));
        let line = || div().flex_shrink_0().border_color(look.border);
        div()
            .flex()
            .flex_col()
            .child(line().border_b_1().child(self.author(
                s,
                post,
                "social-opened",
                Corners::default(),
                look,
                cx,
            )))
            .child(div().relative().flex_1().min_h_0().child(talk).children(bar))
            .child(
                line()
                    .border_t_1()
                    .px(look.px(12.))
                    .py(look.px(10.))
                    .children(self.tray(s, None, look, cx).map(|tray| tray.mb(look.px(10.))))
                    .child(
                        look.row(10.)
                            .child(look.avatar(s, &me, 32.))
                            .child(self.write(s, look, cx).flex_1().min_w_0()),
                    ),
            )
    }
}
