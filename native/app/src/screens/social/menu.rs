//! What can be done with a post or with an own comment, behind a button with three dots.
use super::*;
use peligames_desktop::matrix::ChatMessage;

const WIDTH: f32 = 212.;

enum Act {
    /// It cannot be undone, and is only done when it is pressed twice.
    Risky(GalleryChange, Work),
    Rewrite {
        comment: String,
        body: String,
    },
}

struct Choice {
    id: String,
    icon: &'static str,
    label: &'static str,
    act: Act,
}

/// The group that a comment is, for its button to be seen under the mouse.
pub(super) fn comment_group(id: &str) -> SharedString {
    format!("social-said-{id}").into()
}

impl Social {
    /// The menu of `post`. `prefix` tells apart the one of the list from the one of the open post.
    pub(super) fn post_menu(
        &self,
        s: &Shell,
        post: &Post,
        prefix: &str,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let id = format!("{prefix}-menu-{}", post.id);
        let mine = s.community.session.user_id.as_deref() == Some(&post.author);
        let of = post.id.clone();
        let choice = if mine {
            Choice {
                id: format!("social-delete-{of}"),
                icon: "library-trash",
                label: "delete_post",
                act: Act::Risky(GalleryChange::Delete { post: of }, Work::Delete),
            }
        } else {
            Choice {
                id: format!("social-report-{of}"),
                icon: "runner-warning",
                label: "report_post",
                act: Act::Risky(GalleryChange::Report { post: of }, Work::Report),
            }
        };
        let name = look.text(s, "post_menu");
        let button = if post.cover().is_some() {
            look.over_picture(id.clone(), "community-menu", name, 34.)
        } else {
            look.icon_button(id.clone(), "community-menu", name).rounded_full()
        };
        self.menu(s, id, button, vec![choice], look, cx)
    }

    /// The menu of an own comment, which is only seen with the mouse over the comment.
    pub(super) fn comment_menu(
        &self,
        s: &Shell,
        comment: &ChatMessage,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let of = comment.id.clone();
        let id = format!("social-said-menu-{of}");
        let button = look
            .icon_button(id.clone(), "community-menu", look.text(s, "comment_menu"))
            .rounded_full()
            .when(self.menu.as_ref() != Some(&id), |d| {
                d.opacity(0.).group_hover(comment_group(&of), |d| d.opacity(1.))
            });
        let choices = vec![
            Choice {
                id: format!("social-rewrite-{of}"),
                icon: "library-edit",
                label: "edit",
                act: Act::Rewrite { comment: of.clone(), body: comment.body.clone() },
            },
            Choice {
                id: format!("social-erase-{of}"),
                icon: "library-trash",
                label: "delete",
                act: Act::Risky(GalleryChange::Delete { post: of }, Work::Delete),
            },
        ];
        self.menu(s, id, button, choices, look, cx)
    }

    /// Closes the menu. Returns whether it was open.
    pub(super) fn leave_menu(&mut self) -> bool {
        self.sure = None;
        self.menu.take().is_some()
    }

    /// `button` and, while it is open, what it has under it.
    fn menu(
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
        let floating = anchored().anchor(Corner::TopRight).snap_to_window_with_margin(px(8.));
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
            Act::Risky(_, work) => {
                let danger = Hsla::from(rgb(0xff6b7d));
                let asked = |_: &_| self.asked.as_ref() == Some(&id);
                (danger, danger, s.community.gallery.working(work).filter(asked))
            }
            Act::Rewrite { .. } => (look.accent, rgb(palette(cx).text).into(), None),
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
                Act::Risky(change, _) => s.press_risky(&id, change, cx),
                Act::Rewrite { comment, body } => s.begin_edit(comment, body, window, cx),
            }))
    }
}
