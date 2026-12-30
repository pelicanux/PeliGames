//! What was said about a post, and the field to say something.
use super::*;
use peligames_desktop::matrix::ChatMessage;

/// How many comments a post of the list shows.
const LAST: usize = 3;

impl Social {
    fn send_comment(&mut self, cx: &mut Context<Self>) {
        let text = self.comment.read(cx).content.trim().to_owned();
        if let Some(post) = self.opened.clone().filter(|_| !text.is_empty()) {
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

    /// The last comments, for the list of the posts. All of them are in the opened post.
    pub(super) fn last_said(
        &self,
        s: &Shell,
        post: &Post,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let comments = s.comments(&post.id);
        let count = comments.len();
        if count == 0 {
            return None;
        }
        let last = &comments[count.saturating_sub(LAST)..];
        needs.people.extend(last.iter().map(|comment| comment.sender.clone()));
        let more = (count > LAST).then(|| {
            let label = look.text(s, "see_comments").replace("{n}", &count.to_string());
            let (id, post) = (format!("social-more-{}", post.id), post.id.clone());
            let selector = id.clone();
            look.note(label)
                .id(SharedString::from(id))
                .debug_selector(move || selector)
                .cursor_pointer()
                .hover(move |d| d.text_color(look.accent))
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.open_post(&post, false, window, cx);
                }))
        });
        let block = div().px(look.px(14.)).pb(look.px(12.)).flex().flex_col().gap(look.px(10.));
        Some(block.children(more).children(last.iter().map(|c| self.said(s, c, false, look, cx))))
    }

    /// The field to say something about the opened post.
    pub(super) fn write(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        let since = s.community.gallery.working(&Work::Comment).filter(|_| self.editing.is_none());
        self.writer("social-write", &self.comment, look, cx, Self::send_comment)
            .children(look.working(since, 10., s.preferences.reduce_motion))
    }

    /// The button of the emojis, for the comment that is being written.
    pub(super) fn emoji_button(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        let open = self.tray == Some(Tray::Emojis);
        look.tool("social-comment-emoji", "matrix-emoji", look.text(s, "emoji"), open)
            .on_click(cx.listener(|s, _, window, cx| s.turn_tray(Tray::Emojis, window, cx)))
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

    /// A comment. With the post open it is whole, and the own ones can be changed.
    pub(super) fn said(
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
                        .child(look.name(
                            s,
                            s.community.short_name(&comment.sender),
                            s.member_card(&comment.sender),
                            cx,
                        ))
                        .child(look.note(when.join(" · ")).flex_shrink_0()),
                )
                .child(div().when(!open, |d| d.line_clamp(2)).child(comment.body.clone())),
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
            .child(self.eraser(s, trash, erase, look, cx))
        })
    }

    /// Deletes a comment when it is pressed twice.
    fn eraser(
        &self,
        s: &Shell,
        id: String,
        change: GalleryChange,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        const ICON: &str = "library-trash";
        let asked = |_: &_| self.asked.as_ref() == Some(&id);
        let since = s.community.gallery.working(&Work::Delete).filter(asked);
        let button = if self.sure.as_ref() == Some(&id) {
            look.button(id.clone(), ICON, look.text(s, "sure"), true)
        } else {
            look.icon_button(id.clone(), ICON, look.text(s, "delete"))
        };
        let since = look.working(since, 8., s.preferences.reduce_motion);
        button
            .relative()
            .children(since)
            .on_click(cx.listener(move |s, _, _, cx| s.press_risky(&id, &change, cx)))
    }
}
