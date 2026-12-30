//! A post opened over the window: the picture, and beside it what was said about it.
use super::*;

/// The column with the comments, beside the picture.
const TALK: f32 = 360.;
/// A window with less room than this has the comments under the picture.
const BESIDE: f32 = 820.;
const LOWEST: f32 = 460.;
const AROUND: f32 = 28.;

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
        self.editing = None;
        self.sure = None;
        self.comment.update(cx, |field, cx| field.clear(cx));
        self.talk_scroll.scroll.set_offset(Point::default());
        let focus = if write { self.comment.focus_handle(cx) } else { self.focus.clone() };
        window.focus(&focus);
        cx.notify();
    }

    pub(super) fn opened_post(
        &self,
        s: &Shell,
        needs: &mut Needs,
        bar: Option<AnyElement>,
        window: &Window,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let post = self.opened.as_ref()?;
        let post = s.posts().into_iter().find(|p| p.id == *post)?;
        needs.whole = Some(post.picture.clone());
        needs.people.push(post.author.clone());

        let picture = s.community.media.picture(&post.picture);
        let shape = picture.map_or(16. / 9., |picture| {
            let size = picture.size(0);
            size.width.0 as f32 / size.height.0.max(1) as f32
        });
        let view = window.viewport_size();
        let around = AROUND * look.scale;
        let width = f32::from(view.width) - 2. * around;
        let height = f32::from(view.height) - titlebar::HEIGHT - 2. * around;
        let beside = width > BESIDE * look.scale;
        let talk = TALK * look.scale;
        // As large as the window lets the whole picture be.
        let (wide, high) = if beside {
            let wide = (width - talk).min(height * shape);
            (wide + talk, (wide / shape).max(LOWEST * look.scale).min(height))
        } else {
            (width, height)
        };

        let round = look.px(16.);
        let corners = if beside {
            Corners { top_left: round, bottom_left: round, ..Default::default() }
        } else {
            Corners { top_left: round, top_right: round, ..Default::default() }
        };
        let frame = div()
            .rounded_tl(corners.top_left)
            .rounded_tr(corners.top_right)
            .rounded_bl(corners.bottom_left)
            .clip_corners()
            .flex()
            .items_center()
            .justify_center()
            .bg(black())
            .map(|d| {
                if beside {
                    d.flex_1().min_w_0().h_full()
                } else {
                    d.flex_shrink_0().w_full().h(px((wide / shape).min(high * 0.45)))
                }
            })
            .child(match picture {
                Some(picture) => img(picture.clone())
                    .size_full()
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => loading_ring(cx, look.px(40.), s.preferences.reduce_motion),
            });
        let column = self.column(s, &post, needs, bar, look, cx);
        let dialog = div()
            .id("social-opened")
            .debug_selector(|| "social-opened".into())
            .occlude()
            .map(|d| Self::moves_thumb(d, |s| &mut s.talk_scroll, cx))
            .flex()
            .when(!beside, |d| d.flex_col())
            .w(px(wide))
            .h(px(high))
            .rounded(round)
            .border_1()
            .border_color(look.border)
            .bg(rgb(palette(cx).background))
            .child(frame)
            .child(column.map(|d| {
                if beside { d.flex_shrink_0().w(px(talk)).h_full() } else { d.flex_1().min_h_0() }
            }));
        Some(
            div()
                .id("social-around-post")
                .debug_selector(|| "social-around-post".into())
                .occlude()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000d8))
                .text_color(rgb(palette(cx).text))
                .text_size(look.px(13.))
                .line_height(look.px(19.))
                .child(dialog)
                .on_click(cx.listener(|s, _, window, cx| s.close_post(window, cx)))
                .into_any_element(),
        )
    }

    fn close_post(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_post();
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
        let back = look
            .button("social-close-post", "installer-back", look.text(s, "back"), false)
            .on_click(cx.listener(|s, _, window, cx| s.close_post(window, cx)));
        let comments = s.comments(&post.id);
        needs.people.extend(comments.iter().map(|comment| comment.sender.clone()));
        let nothing = (comments.is_empty() && post.caption.is_none())
            .then(|| look.note(look.text(s, "no_comments")));
        let talk = div()
            .id("social-talk")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.talk_scroll.scroll)
            .p(look.px(14.))
            .flex()
            .flex_col()
            .gap(look.px(12.))
            .children(post.caption.clone().map(|caption| div().child(caption)))
            .children(nothing)
            .children(comments.into_iter().map(|c| self.said(s, c, true, look, cx)));
        let line = || div().flex_shrink_0().border_color(look.border);
        div()
            .flex()
            .flex_col()
            .child(look.row(0.).flex_shrink_0().p(look.px(12.)).child(back))
            .child(line().border_b_1().child(self.author(s, post, Corners::default(), look, cx)))
            .child(div().relative().flex_1().min_h_0().child(talk).children(bar))
            .child(line().border_t_1().child(self.actions(post, look, cx)))
            .child(
                div()
                    .flex_shrink_0()
                    .px(look.px(12.))
                    .pb(look.px(12.))
                    .child(self.write(s, look, cx)),
            )
    }
}
