//! Feedback on the media card while its action fetches the next view.
use super::*;
use crate::widgets::pelican_loading::pelican_loading;

impl Panel {
    pub(super) fn media_loading_overlay(&self, action_id: &str, cx: &App) -> Stateful<Div> {
        div()
            .id(SharedString::from(format!("native-media-loading-{action_id}")))
            .debug_selector(|| "native-media-loading".into())
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .bg(rgba(0x070b14a6))
            .text_color(rgb(0xe2e8f0))
            .text_size(px(13.))
            .child(pelican_loading(cx, px(76.), self.reduce_motion))
            .child(self.label("Carregando…", "Loading…"))
    }
}
