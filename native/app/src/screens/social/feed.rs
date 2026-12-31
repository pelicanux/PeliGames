//! The list of the posts or, without one, why there is none and what to do about it.
use super::*;

/// A list as wide as two of these has two columns.
const COLUMN: f32 = 380.;

impl Social {
    /// Why there are no posts, with what to do about it.
    fn message(
        &self,
        s: &Shell,
        key: &str,
        button: Option<(&str, Event)>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let opening = s.community.gallery.working(&Work::Open);
        div()
            .py(look.px(70.))
            .px(look.px(24.))
            .flex()
            .flex_col()
            .items_center()
            .gap(look.px(18.))
            .text_center()
            .text_color(look.muted)
            .child(icon_colored("matrix-people", look.accent).size(look.px(40.)))
            .child(look.shared(s, key))
            .children(button.map(|(label, event)| {
                look.button("social-action", "matrix-people", look.shared(s, label), true)
                    .children(look.working(opening, 10., self.still))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(event.clone())))
            }))
    }

    pub(super) fn posts(
        &mut self,
        s: &Shell,
        needs: &mut Needs,
        bar: Option<AnyElement>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let change = Event::Change;
        let (key, button) = match s.gallery() {
            Gallery::Open => return self.feed(s, needs, bar, look, cx),
            Gallery::Disconnected => ("connect_matrix", Some(("open_matrix", Event::Connect))),
            Gallery::Loading => ("community_loading", None),
            Gallery::Missing { can_create: false } => ("gallery_missing", None),
            Gallery::Missing { can_create: true } => {
                ("gallery_create", Some(("create_gallery", change(GalleryChange::Create))))
            }
            Gallery::Outside => {
                ("gallery_outside", Some(("join_gallery", change(GalleryChange::Join))))
            }
        };
        self.message(s, key, button, look, cx)
    }

    fn feed(
        &mut self,
        s: &Shell,
        needs: &mut Needs,
        bar: Option<AnyElement>,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let posts = s.posts();
        let list = &self.scroll.scroll;
        let (end, here) = (list.max_offset().height, -list.offset().y);
        if end > px(0.) && end - here < look.px(900.) && self.shown <= posts.len() {
            self.shown += PAGE;
        }
        needs.posts = self.shown + PAGE;
        let list = div()
            .flex()
            .flex_col()
            .gap(look.px(GAP))
            .child(self.first_composer(s, needs, bar, look, cx))
            .child(self.around(s, look, needs, cx))
            .children(self.rooms(s, look, needs, cx));
        if posts.is_empty() {
            return list.child(self.message(s, "no_posts", None, look, cx));
        }
        let all = self.shown > posts.len();
        let shown = || posts.iter().take(self.shown);
        needs.whole.extend(self.gifs_in_sight(shown()));
        // One under the other or, in a wide panel, side by side.
        let count = ((look.wide + GAP) / (COLUMN + GAP)).floor().max(1.);
        let look = Look { wide: (look.wide - GAP * (count - 1.)) / count, ..look };
        let count = count as usize;
        let mut columns: Vec<_> = (0..count)
            .map(|_| div().flex_1().min_w_0().flex().flex_col().gap(look.px(GAP)))
            .collect();
        for (index, post) in shown().enumerate() {
            needs.pictures.extend(self.shown_of(post).and_then(PostMedia::picture).cloned());
            needs.people.push(post.author.clone());
            let card = self.card(s, post, needs, look, cx);
            columns[index % count].extend([card.into_any_element()]);
        }
        list.child(div().flex().items_start().gap(look.px(GAP)).children(columns)).when(all, |d| {
            let end = look.text(s, "end");
            d.child(look.note(end).py(look.px(10.)).text_center())
        })
    }
}
