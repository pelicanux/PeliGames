//! What can be done with a post, behind a button over what it shows.
use super::*;

const BUTTON: f32 = 34.;
const WIDTH: f32 = 212.;

impl Social {
    /// The button of `post` and, while it is open, its menu. `prefix` tells apart the one of the
    /// list from the one of the open post.
    pub(super) fn menu(
        &self,
        s: &Shell,
        post: &Post,
        prefix: &str,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let id = format!("{prefix}-menu-{}", post.id);
        let open = self.menu.as_ref() == Some(&id);
        let over = post.media.is_some();
        let ink = if over { white() } else { look.muted };
        let accent = look.accent;
        let button = div()
            .id(SharedString::from(id.clone()))
            .debug_selector({
                let id = id.clone();
                move || id
            })
            .size(look.px(BUTTON))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .cursor_pointer()
            .when(over, |d| d.bg(black().opacity(0.58)))
            .when(open, |d| d.bg(accent.opacity(0.4)))
            .hover(move |d| d.bg(accent.opacity(0.4)))
            .tooltip(look.hint(look.text(s, "post_menu")))
            .child(icon_colored("community-menu", ink).size(look.px(19.)))
            .on_click(cx.listener(move |s, _, _, cx| {
                cx.stop_propagation();
                s.sure = None;
                s.menu = Some(id.clone());
                cx.notify();
            }));
        div()
            .relative()
            .flex_shrink_0()
            // What is under it opens the post.
            .occlude()
            .child(button)
            .children(open.then(|| self.choices(s, post, look, cx)))
    }

    /// Closes the menu. Returns whether it was open.
    pub(super) fn leave_menu(&mut self) -> bool {
        self.sure = None;
        self.menu.take().is_some()
    }

    fn choices(&self, s: &Shell, post: &Post, look: Look, cx: &Context<Self>) -> Div {
        let colors = palette(cx);
        let mine = s.community.session.user_id.as_deref() == Some(&post.author);
        let id = post.id.clone();
        let (key, icon, work, change) = if mine {
            ("delete", "library-trash", Work::Delete, GalleryChange::Delete { post: id })
        } else {
            ("report", "runner-warning", Work::Report, GalleryChange::Report { post: id })
        };
        let id = format!("social-{key}-{}", post.id);
        let sure = self.sure.as_ref() == Some(&id);
        let asked = |_: &_| self.asked.as_ref() == Some(&id);
        let since = s.community.gallery.working(&work).filter(asked);
        let label = if sure { "sure".to_owned() } else { format!("{key}_post") };
        let danger = Hsla::from(rgb(0xff6b7d));
        let selector = id.clone();
        let choice = look
            .row(10.)
            .id(SharedString::from(id.clone()))
            .debug_selector(move || selector)
            .relative()
            .h(look.px(38.))
            .px(look.px(11.))
            .rounded(look.px(8.))
            .cursor_pointer()
            .text_color(danger)
            .font_weight(FontWeight::MEDIUM)
            .when(sure, |d| d.bg(danger.opacity(0.18)))
            .hover(move |d| d.bg(danger.opacity(0.24)))
            .child(icon_colored(icon, danger).size(look.px(16.)))
            .child(look.text(s, &label))
            .children(look.working(since, 8., s.preferences.reduce_motion))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.press_risky(&id, &change, cx);
            }));
        let panel = div()
            .id("social-menu")
            .debug_selector(|| "social-menu".into())
            .occlude()
            .w(look.px(WIDTH))
            .p(look.px(6.))
            .rounded(look.px(12.))
            .border_1()
            .border_color(look.border)
            .bg(rgb(colors.surface))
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
            .child(choice);
        // It is over everything, also out of the list that is being scrolled.
        let floating = anchored().anchor(Corner::TopRight).snap_to_window_with_margin(px(8.));
        div()
            .absolute()
            .right_0()
            .top(look.px(BUTTON + 6.))
            .child(deferred(floating.child(panel)).with_priority(1))
    }
}
