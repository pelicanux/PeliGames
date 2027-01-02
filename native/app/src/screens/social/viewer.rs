//! A picture as big as it fits: of a post over the whole screen, where it is also seen closer, and
//! of the chat over the conversation first.
use super::*;
use peligames_desktop::matrix::{ChatMessage, chat::MediaKind};

/// How much bigger the picture is when it is seen closer.
const CLOSER: f32 = 2.5;

pub(super) struct Viewing {
    post: String,
    /// The message, when the picture is not of a post.
    sent: Option<Post>,
    /// The place that is seen closer, which follows the mouse. Each side goes from 0 to 1.
    closer: Option<Point<f32>>,
    /// Whether it takes the whole screen, and not only the place of the chat.
    whole: bool,
}

impl Social {
    pub(super) fn view(&mut self, post: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.viewing =
            Some(Viewing { post: post.to_owned(), sent: None, closer: None, whole: true });
        self.leave_menu();
        window.focus(&self.focus);
        cx.notify();
    }

    /// Shows the picture of a message of the chat over the conversation.
    pub(crate) fn view_sent(&mut self, sent: Post, window: &mut Window, cx: &mut Context<Self>) {
        let post = sent.id.clone();
        self.viewing = Some(Viewing { post, sent: Some(sent), closer: None, whole: false });
        window.focus(&self.focus);
        cx.notify();
    }

    /// Closes the picture of the chat, which does not follow the person to another page.
    pub(crate) fn leave_sent(&mut self) {
        self.viewing.take_if(|viewing| viewing.sent.is_some());
    }

    /// One step: from the whole screen, the picture of the chat goes back to the conversation.
    /// Returns whether there was a picture.
    pub(super) fn leave_picture(&mut self) -> bool {
        let Some(mut viewing) = self.viewing.take() else { return false };
        if viewing.whole && viewing.sent.is_some() {
            (viewing.whole, viewing.closer) = (false, None);
            self.viewing = Some(viewing);
        }
        true
    }

    /// The picture that is open over the conversation of `room`, by its messages.
    pub(crate) fn picture_in_chat(
        &self,
        s: &Shell,
        messages: &[ChatMessage],
        look: Look,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let viewing = self.viewing.as_ref().filter(|viewing| !viewing.whole)?;
        let sent = viewing.sent.as_ref()?;
        let media = self.shown_of(sent)?;
        messages.iter().any(|message| message.id == sent.id).then_some(())?;
        let whole = look.over_picture(
            "matrix-picture-whole",
            "fullscreen",
            look.text(s, "view_picture"),
            40.,
        );
        let whole = whole.on_click(cx.listener(|s, _, _, cx| {
            cx.stop_propagation();
            if let Some(viewing) = &mut s.viewing {
                viewing.whole = true;
            }
            cx.notify();
        }));
        let close = look.over_picture("matrix-picture-close", "close", look.text(s, "close"), 40.);
        let close = close.on_click(cx.listener(|s, _, _, cx| {
            cx.stop_propagation();
            s.leave_sent();
            cx.notify();
        }));
        let buttons =
            div().absolute().top(look.px(12.)).right(look.px(12.)).flex().gap(look.px(8.));
        let picture = s.post_picture(media, ObjectFit::Contain, look.px(60.), cx);
        Some(
            div()
                .id("matrix-picture-open")
                .debug_selector(|| "matrix-picture-open".into())
                // The panel has it while it is open.
                .when(!self.is_open(), |d| d.track_focus(&self.focus))
                .occlude()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .bg(black().opacity(0.9))
                .cursor_pointer()
                .on_click(cx.listener(|s, _, _, cx| {
                    s.leave_sent();
                    cx.notify();
                }))
                .child(
                    div()
                        .size_full()
                        .p(look.px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(picture),
                )
                .child(buttons.occlude().child(whole).child(close)),
        )
    }

    /// What is in the whole screen, of these `posts` or of the chat.
    pub(super) fn viewed(&self, posts: &[Post]) -> Option<Post> {
        let viewing = self.viewing.as_ref()?;
        let post = posts.iter().find(|post| post.id == viewing.post);
        viewing.sent.as_ref().or(post).cloned()
    }

    /// Takes the whole screen for the picture and gives the window back as it was.
    pub(super) fn cover_screen(&mut self, window: &Window) {
        let cover = self.viewing.as_ref().is_some_and(|viewing| viewing.whole);
        if std::mem::replace(&mut self.covering, cover) != cover {
            if cover { self.window.enter(window) } else { self.window.leave(window) }
        }
        self.window.settle(window);
    }

    /// The post whose pictures the arrows turn.
    pub(super) fn in_front(&self) -> Option<&String> {
        self.viewing.as_ref().map(|viewing| &viewing.post).or(self.opened.as_ref())
    }

    /// The button over the picture of `post` that shows it in the whole screen.
    pub(super) fn view_button(
        &self,
        s: &Shell,
        post: &Post,
        prefix: &str,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<Div> {
        self.shown_of(post).filter(|media| media.kind != MediaKind::Video)?;
        let (id, post) = (format!("{prefix}-view-{}", post.id), post.id.clone());
        let button = look.over_picture(id, "fullscreen", look.text(s, "view_picture"), 36.);
        let button = button.on_click(cx.listener(move |s, _, window, cx| {
            // What is under it opens the post.
            cx.stop_propagation();
            s.view(&post, window, cx);
        }));
        let corner = div().absolute().bottom(look.px(10.)).right(look.px(10.));
        Some(corner.occlude().child(button))
    }

    /// The picture of the chat, while the panel is closed.
    pub(super) fn viewer_alone(
        &mut self,
        shell: &Entity<Shell>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut needs = Needs { whole: Default::default(), ..self.needs.clone() };
        let viewer = self.viewed(&[]).and_then(|post| {
            let s = shell.read(cx);
            let look = Look::of(s.preferences.scale, cx);
            self.viewer(s, &post, &mut needs, window.viewport_size(), look, cx)
        });
        if self.needs != needs {
            self.needs = needs;
            cx.emit(Event::Load);
        }
        div().when_some(viewer, |d, viewer| {
            d.absolute().inset_0().track_focus(&self.focus).child(viewer)
        })
    }

    pub(super) fn viewer(
        &self,
        s: &Shell,
        post: &Post,
        needs: &mut Needs,
        room: Size<Pixels>,
        look: Look,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        let viewing = self.viewing.as_ref()?;
        let media = self.shown_of(post)?;
        needs.whole.extend(media.picture().cloned());
        if !viewing.whole {
            return None;
        }
        let close = look.over_picture("social-view-close", "close", look.text(s, "close"), 46.);
        let close = close.on_click(cx.listener(|s, _, _, cx| {
            cx.stop_propagation();
            s.viewing = None;
            cx.notify();
        }));
        let picture = div().absolute().flex().items_center().justify_center();
        let picture = match viewing.closer {
            None => picture.inset_0(),
            Some(place) => picture
                .w(room.width * CLOSER)
                .h(room.height * CLOSER)
                .left(room.width * (1. - CLOSER) * place.x)
                .top(room.height * (1. - CLOSER) * place.y),
        };
        let part = move |at: Point<Pixels>| point(at.x / room.width, at.y / room.height);
        Some(
            div()
                .id("social-viewer")
                .debug_selector(|| "social-viewer".into())
                .occlude()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .bg(black())
                .on_mouse_move(cx.listener(move |s, event: &MouseMoveEvent, _, cx| {
                    if let Some(place) = s.viewing.as_mut().and_then(|one| one.closer.as_mut()) {
                        *place = part(event.position);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |s, event: &ClickEvent, _, cx| {
                    if let Some(viewing) = &mut s.viewing {
                        let closer = viewing.closer.is_none();
                        viewing.closer = closer.then(|| part(event.position()));
                        cx.notify();
                    }
                }))
                .child(picture.debug_selector(|| "social-viewed".into()).child(s.post_picture(
                    media,
                    ObjectFit::Contain,
                    look.px(60.),
                    cx,
                )))
                .children(self.turns(s, post, "social-view", 52., look, cx))
                .child(
                    div().absolute().top(look.px(16.)).right(look.px(16.)).occlude().child(close),
                ),
        )
    }
}
