//! The pictures of a post that has more than one, which are turned with the buttons at the sides.
use super::*;

impl Social {
    /// What `post` shows now.
    pub(super) fn shown_of<'a>(&self, post: &'a Post) -> Option<&'a PostMedia> {
        post.media.get(post.place(self.turned_to(&post.id)))
    }

    fn turned_to(&self, post: &str) -> usize {
        self.turned.get(post).copied().unwrap_or_default()
    }

    /// Where the picture before or after the one of `post` is.
    fn beside(&self, post: &Post, before: bool) -> Option<usize> {
        let here = post.place(self.turned_to(&post.id));
        let there = if before { here.checked_sub(1)? } else { here + 1 };
        (there < post.media.len()).then_some(there)
    }

    /// The buttons at the sides of the picture of `post`, and which one it is.
    pub(super) fn turns(
        &self,
        s: &Shell,
        post: &Post,
        prefix: &str,
        side: f32,
        look: Look,
        cx: &Context<Self>,
    ) -> Vec<Div> {
        let button = |before: bool| {
            let there = self.beside(post, before)?;
            let (key, icon) = if before { ("previous", "hub-left") } else { ("next", "hub-right") };
            let id = format!("{prefix}-{key}-{}", post.id);
            let post = post.id.clone();
            let button = look
                .over_picture(id, icon, look.text(s, &format!("{key}_picture")), side)
                .on_click(cx.listener(move |s, _, _, cx| {
                    // What is under it opens the post.
                    cx.stop_propagation();
                    s.turned.insert(post.clone(), there);
                    cx.notify();
                }));
            let place = div().absolute().top_0().bottom_0().flex().items_center();
            let place = if before { place.left(look.px(12.)) } else { place.right(look.px(12.)) };
            Some(place.child(div().occlude().child(button)))
        };
        let count = post.count(self.turned_to(&post.id)).map(|count| {
            let count = div()
                .px(look.px(10.))
                .py(look.px(3.))
                .rounded_full()
                .bg(black().opacity(0.58))
                .text_color(white())
                .text_size(look.px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(count);
            let line = div().absolute().left_0().right_0().bottom(look.px(12.));
            line.flex().justify_center().child(count)
        });
        [button(true), button(false), count].into_iter().flatten().collect()
    }

    /// Turns the pictures of the open post with the arrows, while nothing is being written.
    pub(super) fn turn_with(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = match event.keystroke.key.as_str() {
            "left" => true,
            "right" => false,
            _ => return,
        };
        if !self.focus.is_focused(window) || event.keystroke.modifiers.modified() {
            return;
        }
        let (Some(shell), Some(open)) = (self.shell.upgrade(), self.in_front()) else {
            return;
        };
        let post = shell.read(cx).posts().into_iter().find(|post| post.id == *open);
        if let Some((post, there)) = post.and_then(|post| {
            let there = self.beside(&post, before)?;
            Some((post, there))
        }) {
            self.turned.insert(post.id, there);
            cx.notify();
        }
        cx.stop_propagation();
    }
}
