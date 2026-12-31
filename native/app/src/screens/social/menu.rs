//! What can be done with a post or with a comment, behind a button with three dots and with the
//! right button of the mouse.
use super::*;
use peligames_desktop::matrix::ChatMessage;
use std::time::Instant;

const WIDTH: f32 = 212.;

enum Act {
    /// It cannot be undone, and is only done when it is pressed twice. With it goes since when
    /// something like it is being done.
    Risky(Event, Option<Instant>),
    Ask(Event),
    Copy(String),
    Rewrite {
        comment: String,
        body: String,
    },
}

pub(super) struct Choice {
    id: String,
    icon: &'static str,
    label: &'static str,
    act: Act,
}

impl Choice {
    pub fn risky(
        id: String,
        icon: &'static str,
        label: &'static str,
        event: Event,
        since: Option<Instant>,
    ) -> Self {
        Self { id, icon, label, act: Act::Risky(event, since) }
    }

    pub fn ask(id: String, icon: &'static str, label: &'static str, event: Event) -> Self {
        Self { id, icon, label, act: Act::Ask(event) }
    }

    pub fn copy(id: String, label: &'static str, text: String) -> Self {
        Self { id, icon: "library-copy", label, act: Act::Copy(text) }
    }
}

/// The group that a comment is, for its button to be seen under the mouse.
pub(super) fn comment_group(id: &str) -> SharedString {
    format!("social-said-{id}").into()
}

pub(super) fn post_menu_id(prefix: &str, post: &str) -> String {
    format!("{prefix}-menu-{post}")
}

pub(super) fn said_menu_id(of: &str) -> String {
    format!("social-said-menu-{of}")
}

impl Social {
    /// Makes the right button open, under the mouse, the menu called `id`.
    pub(super) fn has_menu<E: InteractiveElement>(element: E, id: String, cx: &Context<Self>) -> E {
        element.on_mouse_down(
            MouseButton::Right,
            cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                s.sure = None;
                s.menu_at = Some(event.position);
                s.menu = Some(id.clone());
                cx.notify();
            }),
        )
    }

    /// The menu of `post`. `prefix` tells apart the one of the list from the one of the open post.
    pub(super) fn post_menu(
        &self,
        s: &Shell,
        post: &Post,
        prefix: &str,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let id = post_menu_id(prefix, &post.id);
        let mine = s.community.session.user_id.as_deref() == Some(&post.author);
        let of = post.id.clone();
        let gallery = &s.community.gallery;
        let copy = post.text.clone().map(|text| {
            let id = format!("{prefix}-copy-{of}");
            Choice::copy(id, "copy_text", text)
        });
        let choice = if mine {
            Choice::risky(
                format!("social-delete-{of}"),
                "library-trash",
                "delete_post",
                Event::Change(GalleryChange::Delete { post: of }),
                gallery.working(&Work::Delete),
            )
        } else {
            Choice::risky(
                format!("social-report-{of}"),
                "runner-warning",
                "report_post",
                Event::Change(GalleryChange::Report { post: of }),
                gallery.working(&Work::Report),
            )
        };
        let name = look.text(s, "post_menu");
        let button = if post.cover().is_some() {
            look.over_picture(id.clone(), "community-menu", name, 34.)
        } else {
            look.icon_button(id.clone(), "community-menu", name).rounded_full()
        };
        let choices = copy.into_iter().chain([choice]).collect();
        self.menu(s, id, button, choices, look, cx)
    }

    /// The menu of a comment, which is only seen with the mouse over the comment.
    pub(super) fn comment_menu(
        &self,
        s: &Shell,
        comment: &ChatMessage,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let of = comment.id.clone();
        let copy = Choice::copy(format!("social-copy-{of}"), "copy_text", comment.body.clone());
        let mine = s.community.session.user_id.as_ref() == Some(&comment.sender);
        if !mine {
            return self.hidden_menu(s, &comment.id, "comment_menu", vec![copy], look, cx);
        }
        let choices = vec![
            copy,
            Choice {
                id: format!("social-rewrite-{of}"),
                icon: "library-edit",
                label: "edit",
                act: Act::Rewrite { comment: of.clone(), body: comment.body.clone() },
            },
            Choice::risky(
                format!("social-erase-{of}"),
                "library-trash",
                "delete",
                Event::Change(GalleryChange::Delete { post: of }),
                s.community.gallery.working(&Work::Delete),
            ),
        ];
        self.hidden_menu(s, &comment.id, "comment_menu", choices, look, cx)
    }

    /// The menu of something that was said, which is only seen with the mouse over it.
    pub(super) fn hidden_menu(
        &self,
        s: &Shell,
        of: &str,
        name: &str,
        choices: Vec<Choice>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let id = said_menu_id(of);
        let button = look
            .icon_button(id.clone(), "community-menu", look.text(s, name))
            .rounded_full()
            .when(self.menu.as_ref() != Some(&id), |d| {
                d.opacity(0.).group_hover(comment_group(of), |d| d.opacity(1.))
            });
        self.menu(s, id, button, choices, look, cx)
    }

    /// Closes the menu. Returns whether it was open.
    pub(super) fn leave_menu(&mut self) -> bool {
        self.sure = None;
        self.menu.take().is_some()
    }

    /// `button` and, while it is open, what it has under it.
    pub(super) fn menu(
        &self,
        s: &Shell,
        id: String,
        button: Stateful<Div>,
        choices: Vec<Choice>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let open = self.menu.as_ref() == Some(&id);
        let accent = look.accent;
        let button = button.when(open, |d| d.bg(accent.opacity(0.4))).on_click(cx.listener(
            move |s, _, _, cx| {
                cx.stop_propagation();
                s.sure = None;
                s.menu_at = None;
                s.menu = Some(id.clone());
                cx.notify();
            },
        ));
        // What is under it opens the post.
        let holder = div().relative().flex_shrink_0().occlude().child(button);
        holder.when(open, |d| d.child(self.choices(s, choices, look, cx)))
    }

    fn choices(&self, s: &Shell, choices: Vec<Choice>, look: Look, cx: &Context<Self>) -> Div {
        let panel = div()
            .id("social-menu")
            .debug_selector(|| "social-menu".into())
            .occlude()
            .w(look.px(WIDTH))
            .p(look.px(6.))
            .rounded(look.px(12.))
            .border_1()
            .border_color(look.border)
            .bg(rgb(palette(cx).surface))
            .shadow(vec![BoxShadow {
                color: black().opacity(0.5),
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
            }])
            .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                s.leave_menu();
                cx.notify();
            }))
            .children(choices.into_iter().map(|choice| self.choice(s, choice, look, cx)));
        // It is over everything, also out of the list that is being scrolled.
        let floating = match self.menu_at {
            Some(at) => anchored().position(at),
            None => anchored().anchor(Corner::TopRight),
        };
        let floating = floating.snap_to_window_with_margin(px(8.));
        div()
            .absolute()
            .right_0()
            .top(relative(1.))
            .mt(look.px(6.))
            .child(deferred(floating.child(panel)).with_priority(1))
    }

    fn choice(&self, s: &Shell, choice: Choice, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        let Choice { id, icon, label, act } = choice;
        let sure = self.sure.as_ref() == Some(&id);
        let (color, ink, since) = match &act {
            Act::Risky(_, since) => {
                let danger = Hsla::from(rgb(0xff6b7d));
                (danger, danger, since.filter(|_| self.asked.as_ref() == Some(&id)))
            }
            _ => (look.accent, rgb(palette(cx).text).into(), None),
        };
        let selector = id.clone();
        look.row(10.)
            .id(SharedString::from(id.clone()))
            .debug_selector(move || selector)
            .relative()
            .h(look.px(38.))
            .px(look.px(11.))
            .rounded(look.px(8.))
            .cursor_pointer()
            .text_color(ink)
            .font_weight(FontWeight::MEDIUM)
            .when(sure, |d| d.bg(color.opacity(0.18)))
            .hover(move |d| d.bg(color.opacity(0.24)))
            .child(icon_colored(icon, ink).size(look.px(16.)))
            .child(look.text(s, if sure { "sure" } else { label }))
            .children(look.working(since, 8., s.preferences.reduce_motion))
            .on_click(cx.listener(move |s, _, window, cx| match &act {
                Act::Risky(event, _) => s.press_risky(&id, event, cx),
                Act::Ask(event) => {
                    s.leave_menu();
                    cx.emit(event.clone());
                    cx.notify();
                }
                Act::Copy(text) => {
                    s.leave_menu();
                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                    cx.notify();
                }
                Act::Rewrite { comment, body } => s.begin_edit(comment, body, window, cx),
            }))
    }
}
