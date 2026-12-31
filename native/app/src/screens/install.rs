//! GameEntryModal and InstallGameView, including their App.css/modern.css overrides.
//! This stage ports presentation only; installation commands are deliberately unbound.
use crate::{
    state::Shell,
    widgets::{icons::icon, *},
};
use gpui::{prelude::*, *};

fn surface() -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .rounded(px(22.))
        .border_1()
        .border_color(rgba(0x96a0b42e))
        .bg(rgba(0x0c1018f5))
}
fn action_icon(add: bool) -> Div {
    if add {
        icons::action_badge("plusCircle", rgb(0x3ee0a6), rgb(0x06946a))
    } else {
        icons::action_badge("entry-download", rgb(0x5aa9ff), rgb(0x2058d8))
    }
}
impl Shell {
    pub(super) fn entry_text(&self, key: &str) -> String {
        self.i18n.section("gameModes", key)
    }

    pub fn game_entry_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.game_entry_open {
            return None;
        }
        let scale = self.preferences.scale;
        let choosing = self.battle_net.read(cx).choosing();
        let options = div().flex().gap(px(16.)).children([false, true].map(|add| {
            div()
                .id(if add { "entry-add" } else { "entry-install" })
                .debug_selector(move || if add { "entry-add" } else { "entry-install" }.into())
                .flex_1()
                .min_w_0()
                .min_h(px(88.))
                .p(px(16.))
                .flex()
                .items_center()
                .gap(px(12.))
                .rounded(px(14.))
                .border_1()
                .border_color(rgba(0x96a0b42e))
                .bg(rgba(0x96a0b40f))
                .text_size(px(15. * scale))
                .line_height(px(22.5 * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|s| {
                    s.border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.4))
                        .bg(Hsla::from(rgb(palette(cx).accent)).opacity(0.08))
                })
                .child(action_icon(add))
                .child(
                    div()
                        .debug_selector(move || {
                            if add {
                                "entry-add-label"
                            } else {
                                "entry-install-label"
                            }
                            .into()
                        })
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .child(self.entry_text(if add { "addGame" } else { "install" })),
                )
                .on_click(cx.listener(move |s, _, window, cx| {
                    s.game_entry_open = false;
                    s.open_installation_panel(add);
                    s.message = None;
                    s.game_name.focus_handle(cx).focus(window);
                    s.refresh_installation_runners(cx);
                    cx.notify();
                }))
        }));
        let launchers = div()
            .mt(px(22.))
            .pt(px(16.))
            .border_t_1()
            .border_color(rgba(0x96a0b424))
            .child(
                div()
                    .mb(px(14.))
                    .text_size(px(15.2 * scale))
                    .line_height(px(22.8 * scale))
                    .font_weight(FontWeight::BOLD)
                    .child(self.i18n.section("ui-game-entry-modal", "install_launcher")),
            )
            .child(
                div().flex().gap(px(10.)).children(
                    [
                        ("ubisoft-connect", "Ubisoft Connect"),
                        ("ea-app", "EA app"),
                        ("battle-net", "Battle.net"),
                    ]
                    .map(|(id, name)| {
                        div()
                            .id(id)
                            .debug_selector(move || format!("launcher-{id}"))
                            .flex_1()
                            .min_w_0()
                            .min_h(px(92.))
                            .py(px(12.))
                            .px(px(6.))
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(10.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(rgba(0x96a0b42e))
                            .bg(rgba(0x96a0b40a))
                            .text_size(px(12.8 * scale))
                            .line_height(px(19.2 * scale))
                            .cursor_pointer()
                            .hover(|s| {
                                s.border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.4))
                                    .bg(Hsla::from(rgb(palette(cx).accent)).opacity(0.08))
                            })
                            .child(icon(cx, id).size(px(38.)).text_color(rgb(0xcccccc)))
                            .child(name)
                            .on_click(cx.listener(move |s, _, window, cx| {
                                if id == "battle-net" {
                                    s.battle_net.update(cx, |state, cx| state.choose(cx));
                                } else {
                                    s.open_launcher_wizard(id, window, cx)
                                }
                            }))
                    }),
                ),
            );
        Some(
            div()
                .absolute()
                .top(px(44.))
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
                        s.game_entry_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    surface()
                        .id("game-entry-dialog")
                        .track_focus(&self.game_entry_focus)
                        .debug_selector(|| "game-entry-dialog".into())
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
                        .child(self.game_entry_material.layer(palette(cx)))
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
                                .when(choosing, |header| {
                                    header.child(
                                        div()
                                            .id("entry-back")
                                            .debug_selector(|| "entry-back".into())
                                            .flex_shrink_0()
                                            .size(px(27.))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded_full()
                                            .cursor_pointer()
                                            .hover(|s| s.bg(rgba(0xffffff12)))
                                            .child(icon(cx, "hub-left").size(px(14.)))
                                            .on_click(cx.listener(|s, _, _, cx| {
                                                s.battle_net.update(cx, |state, cx| state.leave(cx))
                                            })),
                                    )
                                })
                                .child(crate::widgets::dialog::title(
                                    if choosing {
                                        "Battle.net".into()
                                    } else {
                                        self.entry_text("entryTitle")
                                    },
                                    scale,
                                    palette(cx).accent,
                                ))
                                .child(
                                    div()
                                        .id("entry-close")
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
                                            s.game_entry_open = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .px(px(24.))
                                .pb(px(22.))
                                .map(|page| match choosing {
                                    true => page.child(self.battle_net_choice(cx)),
                                    false => page.child(options).child(launchers),
                                }),
                        ),
                )
                .into_any_element(),
        )
    }
}
