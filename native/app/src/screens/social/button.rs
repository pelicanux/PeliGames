//! The round button that opens the community. It floats in the corner where the panel comes from,
//! which is not the one of the dock. The library has it in its toolbar instead.
use super::{parts::Name, *};
use crate::navigation::Route;

const SIDE: f32 = 52.;
const INSET: f32 = 22.;
/// Over the dock, when it is at the bottom.
const OVER_DOCK: f32 = 92.;
/// Over the field and the button that send a message.
const OVER_CHAT: f32 = 100.;

impl Shell {
    pub(crate) fn community_button(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let covered = self.community.settings.settings_modal.is_some()
            || self.community.channels.channel_settings_modal.is_some();
        let in_toolbar = matches!(self.route, Route::Library | Route::Install);
        if self.social.read(cx).is_open() || covered || in_toolbar {
            return None;
        }
        let look = Look::of(self.preferences.scale, cx);
        let (accent, dock) = (look.accent, self.dock_position());
        let name = look.text(self, "title");
        let bottom = if dock == Position::Bottom { OVER_DOCK } else { INSET };
        let chat = matches!(self.route, Route::Community);
        let bottom = bottom + if chat { OVER_CHAT } else { 0. };
        let glow = |strength: f32| {
            vec![BoxShadow {
                color: accent.opacity(strength),
                offset: point(px(0.), px(0.)),
                blur_radius: look.px(20.),
                spread_radius: px(0.),
            }]
        };
        Some(
            div()
                .id("social")
                .debug_selector(|| "social".into())
                .occlude()
                .focusable()
                .absolute()
                .bottom(look.px(bottom))
                .map(|d| {
                    let inset = look.px(INSET);
                    if dock == Position::Right { d.left(inset) } else { d.right(inset) }
                })
                .size(look.px(SIDE))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .border_1()
                .border_color(accent.opacity(0.55))
                .bg(look.surface)
                .shadow(glow(0.28))
                .cursor_pointer()
                .hover(move |d| d.border_color(accent).shadow(glow(0.6)))
                .tooltip(move |_, cx| cx.new(|_| Name(name.clone().into())).into())
                .child(icon_colored("matrix-people", accent).size(look.px(24.)))
                .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                    if ["enter", "space"].contains(&event.keystroke.key.as_str()) {
                        cx.stop_propagation();
                        s.toggle_social(window, cx);
                    }
                }))
                .on_click(cx.listener(|s, event: &ClickEvent, window, cx| {
                    if matches!(event, ClickEvent::Mouse(_)) {
                        s.toggle_social(window, cx);
                    }
                }))
                .into_any_element(),
        )
    }
}
