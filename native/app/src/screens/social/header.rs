//! The top of the panel: who the person is, or where in the panel the person is.
use super::*;

impl Social {
    pub(super) fn header(
        &self,
        s: &Shell,
        needs: &mut Needs,
        look: Look,
        cx: &Context<Self>,
    ) -> Div {
        let close = look
            .icon_button("social-close", "close", look.text(s, "close"))
            .on_click(cx.listener(|s, _, _, cx| s.close(cx)));
        let frame = |header: Div, high: f32| {
            header
                .flex_shrink_0()
                .h(look.px(high))
                .px(look.px(16.))
                .border_b_1()
                .border_color(palette(cx).line)
        };
        let title = match self.view {
            View::Posts if s.community.session.user_id.is_some() => {
                let post = self.post_button(s, look, cx);
                return frame(self.profile(s, post, close, look, needs, cx), 60.);
            }
            View::Chat(_) => return frame(self.chat_header(s, close, look, needs, cx), 60.),
            View::Posts => "title",
            View::Members(_) => "members",
            View::Compose => "new_post",
        };
        let back = (!matches!(self.view, View::Posts)).then(|| self.back(s, look, cx));
        let title = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(look.px(17.))
            .font_weight(FontWeight::BOLD)
            .child(look.text(s, title));
        frame(look.row(12.), 58.).children(back).child(title).child(close)
    }

    pub(super) fn back(&self, s: &Shell, look: Look, cx: &Context<Self>) -> Stateful<Div> {
        look.icon_button("social-back", "installer-back", look.text(s, "back"))
            .on_click(cx.listener(|s, _, _, cx| s.leave_view(cx)))
    }
}
