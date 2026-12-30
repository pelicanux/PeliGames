//! What was said about a post, and the field to say something.
use super::{parts::name_of, *};
use peligames_desktop::matrix::ChatMessage;

impl Social {
    pub(super) fn toggle_thread(
        &mut self,
        post: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let open = self.thread.as_deref() != Some(post);
        self.thread = open.then(|| post.to_owned());
        self.editing = None;
        self.sure = None;
        self.comment.update(cx, |field, cx| field.clear(cx));
        let focus = if open { self.comment.focus_handle(cx) } else { self.focus.clone() };
        window.focus(&focus);
        cx.notify();
    }

    fn send_comment(&mut self, cx: &mut Context<Self>) {
        let text = self.comment.read(cx).content.trim().to_owned();
        if let Some(post) = self.thread.clone().filter(|_| !text.is_empty()) {
            cx.emit(Event::Change(GalleryChange::Comment { post, text }));
        }
    }

    fn begin_edit(
        &mut self,
        comment: &str,
        body: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing = Some(comment.to_owned());
        self.sure = None;
        self.edit.update(cx, |field, cx| field.set_content(body.to_owned(), cx));
        window.focus(&self.edit.focus_handle(cx));
        cx.notify();
    }

    fn send_edit(&mut self, cx: &mut Context<Self>) {
        let text = self.edit.read(cx).content.trim().to_owned();
        if let Some(comment) = self.editing.clone().filter(|_| !text.is_empty()) {
            cx.emit(Event::Change(GalleryChange::Edit { comment, text }));
        }
    }

    /// The last comment or, with the post open, all of them and the field.
    pub(super) fn talk(
        &self,
        s: &Shell,
        post: &Post,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let comments = s.comments(&post.id);
        let open = self.thread.as_ref() == Some(&post.id);
        let hidden = if open { 0 } else { comments.len().saturating_sub(1) };
        let count = comments.len();
        let block = div().px(look.px(14.)).pb(look.px(12.)).flex().flex_col().gap(look.px(10.));
        if count == 0 && !open {
            return block.pb(look.px(4.));
        }
        needs.people.extend(comments.iter().skip(hidden).map(|c| c.sender.clone()));
        let more = (count > 1).then(|| {
            let key = if open { "hide_comments" } else { "see_comments" };
            let label = look.text(s, key).replace("{n}", &count.to_string());
            let (id, thread) = (format!("social-more-{}", post.id), post.id.clone());
            let selector = id.clone();
            look.note(label)
                .id(SharedString::from(id))
                .debug_selector(move || selector)
                .cursor_pointer()
                .hover(move |d| d.text_color(look.accent))
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.toggle_thread(&thread, window, cx);
                }))
        });
        let still = s.preferences.reduce_motion;
        let since = s.community.gallery.working(&Work::Comment).filter(|_| self.editing.is_none());
        let field = open.then(|| {
            self.writer("social-write", &self.comment, look, cx, Self::send_comment)
                .children(look.working(since, 10., still))
        });
        block
            .children(more)
            .children(comments.into_iter().skip(hidden).map(|c| self.said(s, c, open, look, cx)))
            .children(field)
    }

    /// A field that sends with Enter or with its button.
    fn writer(
        &self,
        id: &'static str,
        field: &Entity<TextInput>,
        look: Look,
        cx: &Context<Self>,
        send: fn(&mut Self, &mut Context<Self>),
    ) -> Stateful<Div> {
        look.field(id, field, cx)
            .pr(look.px(5.))
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    send(s, cx);
                    cx.stop_propagation();
                }
            }))
            .child(look.icon_button(format!("{id}-send"), "check", String::new()).on_click(
                cx.listener(move |s, _, _, cx| {
                    send(s, cx);
                    cx.stop_propagation();
                }),
            ))
    }

    fn said(
        &self,
        s: &Shell,
        comment: &ChatMessage,
        open: bool,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let row = look.row(9.).items_start().child(look.avatar(s, &comment.sender, 26.));
        if self.editing.as_ref() == Some(&comment.id) {
            let since = s.community.gallery.working(&Work::Comment);
            let field = self
                .writer("social-edit", &self.edit, look, cx, Self::send_edit)
                .children(look.working(since, 10., s.preferences.reduce_motion));
            return row.child(div().flex_1().min_w_0().child(field));
        }
        let mine = s.community.session.user_id.as_ref() == Some(&comment.sender);
        let edited = comment.edited.then(|| look.shared(s, "edited"));
        let when: Vec<_> = Some(s.time_since(comment.ts)).into_iter().chain(edited).collect();
        let (id, body) = (comment.id.clone(), comment.body.clone());
        row.child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    look.row(7.)
                        .child(
                            div()
                                .truncate()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name_of(s, &comment.sender)),
                        )
                        .child(look.note(when.join(" · ")).flex_shrink_0()),
                )
                .child(div().child(comment.body.clone())),
        )
        .when(mine && open, |d| {
            let erase = GalleryChange::Delete { post: id.clone() };
            let trash = format!("social-erase-{id}");
            d.child(
                look.icon_button(
                    format!("social-rewrite-{id}"),
                    "library-edit",
                    look.text(s, "edit"),
                )
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.begin_edit(&id, &body, window, cx);
                })),
            )
            .child(self.risky(s, trash, "delete", erase, look, cx))
        })
    }
}
