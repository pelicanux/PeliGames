//! The dialog over the page with the two ways to play Battle.net games.
use crate::{
    state::Shell,
    widgets::{icons::icon, *},
};
use gpui::{prelude::*, *};

fn surface(cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .rounded(px(22.))
        .border_1()
        .border_color(rgba(0x96a0b42e))
        .bg(if palette(cx).light { rgba(0xfafafff5) } else { rgba(0x0c1018f5) })
}

impl Shell {
    pub(crate) fn choosing_battle_net(&self, cx: &App) -> bool {
        self.battle_net.read(cx).choosing()
    }

    pub(crate) fn close_battle_net_choice(&mut self, cx: &mut Context<Self>) {
        self.battle_net.update(cx, |state, cx| state.leave(cx));
    }

    pub(crate) fn focus_battle_net_choice(&self, window: &mut Window, cx: &App) {
        let state = self.battle_net.read(cx);
        if state.choosing() && !state.focus.contains_focused(window, cx) {
            state.focus.focus(window);
        }
    }

    pub(crate) fn battle_net_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.choosing_battle_net(cx) {
            return None;
        }
        let scale = self.preferences.scale;
        let choice = self.battle_net_choice(cx);
        let state = self.battle_net.read(cx);
        let material = state.material.layer(palette(cx));
        Some(
            div()
                .absolute()
                .top(px(crate::screens::titlebar::height(cx)))
                .bottom_0()
                .left_0()
                .right_0()
                .p(px(16.))
                .occlude()
                .bg(rgba(0x00000099))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.close_battle_net_choice(cx);
                    }),
                )
                .child(
                    surface(cx)
                        .id("battle-net-dialog")
                        .track_focus(&state.focus)
                        .debug_selector(|| "battle-net-dialog".into())
                        // In this order the height counts the lines of the real width.
                        .w(px(500.))
                        .max_w(relative(0.9))
                        .font_family(crate::widgets::typography::BODY)
                        .relative()
                        .bg(transparent_black())
                        .border_color(transparent_black())
                        .shadow(vec![BoxShadow {
                            color: rgba(0x00000040).into(),
                            offset: point(px(0.), px(10.)),
                            blur_radius: px(28.),
                            spread_radius: px(0.),
                        }])
                        .child(material)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .relative()
                                .min_h(px(68.))
                                .pt(px(20.))
                                .pb(px(16.))
                                .pl(px(24.))
                                .pr(px(68.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(crate::widgets::dialog::title(
                                    "Battle.net".into(),
                                    scale,
                                    palette(cx).accent,
                                ))
                                .child(
                                    div()
                                        .id("battle-net-close")
                                        .absolute()
                                        .top(px(9.))
                                        .right(px(10.))
                                        .size(px(27.))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(
                                            Hsla::from(rgb(palette(cx).accent)).opacity(0.4),
                                        )
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(rgba(0xffffff12)))
                                        .child(icon(cx, "close").size(px(14.)))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.close_battle_net_choice(cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .px(px(24.))
                                .pb(px(22.))
                                .child(choice),
                        ),
                )
                .into_any_element(),
        )
    }
}
