//! DiscordPanel.tsx community widget port. Public widget content remains separate from account benefits.
use super::*;
use crate::widgets::{
    icons::icon_colored,
    scrollbar::{ScrollbarState, vertical_scrollbar},
};
use peligames_desktop::connections::DiscordWidget;
use std::collections::BTreeMap;
use std::sync::Arc;
const DISCORD_INVITE_URL: &str = "https://discord.gg/78XSB9bHst";
#[derive(Default)]
pub struct CommunityWidget {
    data: Option<DiscordWidget>,
    error: Option<String>,
    loading: bool,
    avatars: BTreeMap<String, Arc<RenderImage>>,
    scroll: ScrollbarState,
}
impl Shell {
    pub(crate) fn open_discord_panel(&mut self, cx: &mut Context<Self>) {
        self.discord_panel_open = !self.discord_panel_open;
        if !self.discord_panel_open || self.connections.widget.loading {
            cx.notify();
            return;
        }
        // UI tests use isolated fixtures and must not start public-network requests.
        if cfg!(test) {
            cx.notify();
            return;
        }
        self.connections.widget.loading = true;
        self.connections.widget.error = None;
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let source = host.clone();
            let result = cx
                .background_executor()
                .spawn(async move { source.discord_community_widget() })
                .await;
            let widget = result.as_ref().ok().cloned();
            let _ = this.update(cx, |s, cx| {
                s.connections.widget.loading = false;
                match result {
                    Ok(data) => s.connections.widget.data = Some(data),
                    Err(error) => s.connections.widget.error = Some(error),
                }
                cx.notify();
            });
            if let Some(widget) = widget {
                let avatars = cx
                    .background_executor()
                    .spawn(async move {
                        host.discord_community_avatars(&widget)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|(id, image)| {
                                (
                                    id,
                                    Arc::new(RenderImage::new(smallvec::smallvec![
                                        image::Frame::new(image)
                                    ])),
                                )
                            })
                            .collect()
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.connections.widget.avatars = avatars;
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }
    pub(crate) fn close_discord_panel_on_escape(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.discord_panel_open {
            return false;
        }
        self.discord_panel_open = false;
        cx.notify();
        true
    }
    fn open_discord_invite(&mut self, cx: &mut Context<Self>) {
        cx.open_url(DISCORD_INVITE_URL);
    }
    pub(crate) fn discord_panel_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.discord_panel_open {
            return None;
        }
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let widget = &self.connections.widget;
        let height = (f32::from(window.viewport_size().height) - 230.).clamp(150., 500.);
        let mut members = div()
            .id("discord-widget-members")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .track_scroll(&widget.scroll.scroll)
            .px(px(16.))
            .py(px(12.))
            .child(
                div()
                    .mb(px(12.))
                    .text_size(px(12. * scale))
                    .text_color(rgb(0x96989d))
                    .child("MEMBERS ONLINE"),
            );
        if let Some(data) = &widget.data {
            for (index, member) in data.members.iter().enumerate() {
                let avatar = widget.avatars.get(&member.id).cloned();
                members = members.child(
                    div()
                        .id(("discord-widget-member", index))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .py(px(4.))
                        .child(
                            div()
                                .size(px(22.))
                                .rounded_full()
                                .keep_corners()
                                .bg(rgb(0x5865f2))
                                .relative()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(if let Some(avatar) = avatar {
                                    img(avatar).size_full().rounded_full().keep_corners().into_any_element()
                                } else {
                                    div()
                                        .text_size(px(12.))
                                        .child(
                                            member
                                                .username
                                                .chars()
                                                .next()
                                                .unwrap_or('?')
                                                .to_string(),
                                        )
                                        .into_any_element()
                                })
                                .child(
                                    div()
                                        .absolute()
                                        .right_0()
                                        .bottom_0()
                                        .size(px(6.))
                                        .rounded_full()
                                        .bg(rgb(match member.status.as_str() {
                                            "idle" => 0xf0b232,
                                            "dnd" => 0xf23f43,
                                            _ => 0x23a55a,
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(13. * scale))
                                .text_ellipsis()
                                .text_color(rgb(0xb9bbbe))
                                .child(member.username.clone()),
                        )
                        .children(member.game.as_ref().map(|g| {
                            div()
                                .max_w(px(100.))
                                .text_size(px(11. * scale))
                                .text_ellipsis()
                                .text_color(rgb(0x72767d))
                                .child(g.name.clone())
                        })),
                );
            }
        } else if widget.loading {
            members = members.child(self.i18n.section("updater", "checking"));
        }
        if let Some(error) = &widget.error {
            members = members.child(
                div()
                    .text_color(rgb(0xff8f9c))
                    .text_size(px(12. * scale))
                    .child(error.clone()),
            );
        }
        let body = div()
            .h(px(height))
            .flex()
            .flex_col()
            .rounded(px(8.))
            .overflow_hidden()
            .bg(rgb(0x202225))
            .child(
                div()
                    .h(px(74.))
                    .flex_shrink_0()
                    .px(px(20.))
                    .rounded_t(px(8.))
                    .bg(rgb(0x5865f2))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .child(icon_colored("discord", white()).size(px(28.)))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(px(20.))
                                    .child("Discord"),
                            ),
                    )
                    .child(
                        div().text_size(px(12. * scale)).child(
                            widget
                                .data
                                .as_ref()
                                .map(|d| format!("{} Members Online", d.presence_count))
                                .unwrap_or_default(),
                        ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(members)
                    .children(vertical_scrollbar(
                        "discord-widget-scroll",
                        &widget.scroll,
                        0.,
                        |s, hover, _| s.connections.widget.scroll.hover = hover,
                        |s, y, _| s.connections.widget.scroll.start_thumb_drag(y),
                        self.preferences.reduce_motion,
                        cx,
                    )),
            )
            .child(
                div()
                    .h(px(42.))
                    .px(px(12.))
                    .bg(rgb(0x292b2f))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(0x72767d))
                            .child("Hang out with people who get it"),
                    )
                    .child(
                        button_frame(cx, "discord-widget-join")
                            .h(px(28.))
                            .bg(rgb(0x36393f))
                            .child("Join Discord")
                            .on_click(cx.listener(|s, _, _, cx| s.open_discord_invite(cx))),
                    ),
            );
        Some(
            div()
                .id("discord-panel-backdrop")
                .occlude()
                .absolute()
                .inset_0()
                .bg(rgba(0x04070fbf))
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.))
                .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                    if s.connections.widget.scroll.is_dragging() {
                        s.connections.widget.scroll.drag_to(f32::from(e.position.y));
                        cx.notify();
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.connections.widget.scroll.end_thumb_drag();
                        cx.notify();
                    }),
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    s.discord_panel_open = false;
                    cx.notify();
                }))
                .child(
                    div()
                        .id("discord-panel-modal")
                        .debug_selector(|| "discord-panel-modal".into())
                        .track_focus(&self.discord_panel_focus)
                        .w(px(410.))
                        .max_w_full()
                        .p(px(16.))
                        .rounded(px(16.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(colors.overlay)
                        .flex()
                        .flex_col()
                        .gap(px(16.))
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(17. * scale))
                                        .child(icon(cx, "discord").size(px(20.)))
                                        .child(
                                            self.i18n
                                                .section("ui-discord-panel", "peligames_community"),
                                        ),
                                )
                                .child(
                                    button_frame(cx, "discord-panel-close")
                                        .debug_selector(|| "discord-panel-close".into())
                                        .size(px(28.))
                                        .p_0()
                                        .rounded_full()
                                        .child(icon(cx, "close").size(px(14.)))
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.discord_panel_open = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(body)
                        .child(
                            div().flex().justify_end().child(
                                button_frame(cx, "discord-panel-join")
                                    .debug_selector(|| "discord-panel-join".into())
                                    .child(icon(cx, "discord").size(px(16.)))
                                    .child(self.i18n.section("ui-discord-panel", "join_server"))
                                    .on_click(cx.listener(|s, _, _, cx| s.open_discord_invite(cx))),
                            ),
                        ),
                )
                .into_any_element(),
        )
    }
}
