//! Where the name of a new channel, or of a temporary voice room, is written.
use super::*;

impl Shell {
    pub(super) fn channel_name_form(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale * letters();
        let accent = crate::widgets::palette(cx).accent;
        let t_list = |k| self.matrix_text("ui-matrix-channel-list", k);
        let busy =
            self.community.channels.busy || self.community.temporary.opening_since().is_some();
        div()
            .my(px(4.0))
            .p(px(6.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(ink_a(0xb4ffcd44))
            .bg(ink_a(0x0d151be6))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "enter" {
                    cx.stop_propagation();
                    s.use_channel_name(cx);
                }
            }))
            .child(
                div()
                    .px(px(6.0))
                    .py(px(3.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(ink_a(0xb4ffcd33))
                    .bg(ink(0x070b0f))
                    .text_color(ink(CRT_MINT))
                    .child(self.community.channels.create_channel_input.clone()),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("matrix-create-channel-submit")
                            .debug_selector(|| "matrix-create-channel-submit".into())
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(Hsla::from(rgb(accent)).opacity(0.25))
                            .border_1()
                            .border_color(rgb(accent))
                            .text_size(px(13.0 * scale))
                            .text_color(ink(CRT_MINT))
                            .on_click(cx.listener(|s, _, _, cx| s.use_channel_name(cx)))
                            .child(if busy { t_list("creating") } else { t_list("create") }),
                    )
                    .child(
                        div()
                            .id("matrix-create-channel-cancel")
                            .cursor_pointer()
                            .px(px(8.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(ink_a(0xb4ffcd33))
                            .text_size(px(13.0 * scale))
                            .text_color(ink(CRT_MUTED))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.community.channels.create_channel_kind = None;
                                s.community.channels.naming_temporary = false;
                                cx.notify();
                            }))
                            .child(t_list("cancel")),
                    ),
            )
    }

    fn use_channel_name(&mut self, cx: &mut Context<Self>) {
        if self.community.channels.naming_temporary {
            let name = self.community.channels.create_channel_input.read(cx).content.clone();
            self.open_temporary_room(&name, cx);
        } else {
            self.create_matrix_channel(cx);
        }
    }
}
