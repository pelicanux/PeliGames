//! The address of the person in the profile, for a friend to add it.
use super::*;
use crate::widgets::{copied::Copied, icons::icon_colored, palette};

impl Shell {
    pub(super) fn address_row(&self, scale: f32, cx: &Context<Self>) -> Option<Div> {
        let user = self.community.session.user_id.clone()?;
        let accent = Hsla::from(rgb(palette(cx).accent));
        let text = |key| self.i18n.section("social", key);
        let copied = self.community.settings.address_copied.is_shown();
        let (icon, label) =
            if copied { ("check", "address_copied") } else { ("library-copy", "copy") };
        let copy = div()
            .id("ms-copy-address")
            .debug_selector(|| "ms-copy-address".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .py(px(6.))
            .rounded(px(6.))
            .border_1()
            .border_color(accent)
            .bg(accent.opacity(0.2))
            .cursor_pointer()
            .hover(move |d| d.bg(accent.opacity(0.35)))
            .text_size(px(15.5 * scale))
            .text_color(rgb(CRT_MINT))
            .child(icon_colored(icon, rgb(CRT_MINT)).size(px(15. * scale)))
            .child(text(label));
        let address = div()
            .min_w_0()
            .truncate()
            .text_size(px(15.5 * scale))
            .text_color(rgb(CRT_MINT))
            .child(user.clone());
        let title = div()
            .text_size(px(16.5 * scale))
            .text_color(rgb(CRT_MINT))
            .child(self.i18n.section("ui-matrix-settings", "my_address"));
        let row = div().flex().items_center().gap(px(12.)).child(address).child(copy.on_click(
            cx.listener(move |s, _, _, cx| {
                Copied::copy(s, user.clone(), |s| &mut s.community.settings.address_copied, cx);
            }),
        ));
        Some(div().flex().flex_col().gap(px(8.)).child(title).child(row))
    }
}
