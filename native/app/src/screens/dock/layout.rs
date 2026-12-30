//! Layout of dock entries and category separators.
use super::reorder::Handle;
use super::*;
use crate::widgets::pixel;

fn drop_marker(colors: crate::widgets::theme::Palette, horizontal: bool) -> Div {
    let accent = Hsla::from(rgb(colors.accent));
    div()
        .absolute()
        .top(px(2.))
        .bottom(px(2.))
        .left(px(2.))
        .when(horizontal, |d| d.right(px(2.)))
        .when(!horizontal, |d| d.w(px(47.)))
        .rounded(px(10.))
        .border_1()
        .border_color(glass::accent_rim(colors))
        .bg(accent.opacity(0.10))
}
use peligames_desktop::sidebar::Mode;

/// The padding of the sidebar goes inside the list, which would cut the light around an icon.
pub(super) const LIGHT_ROOM: f32 = 12.;

fn separator_dot(color: Hsla) -> Div {
    div().size(px(4.)).rounded_full().bg(color)
}

fn group(label: String, opacity: f32, first: bool, rail: bool, dot_color: Hsla, ink: u32) -> Div {
    // ModernShell keeps h6 and its text mounted; opacity must not affect layout.
    div()
        .debug_selector(move || {
            if first {
                "sidebar-play-group".into()
            } else {
                "sidebar-section-group".into()
            }
        })
        .relative()
        .flex_shrink_0()
        .mt(px(if first { 4. } else { 14. }))
        .mb(px(6.))
        .mx(px(12.))
        .h(px(16.5))
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(16.5))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(ink))
                .whitespace_nowrap()
                .opacity(opacity)
                .child(label.to_uppercase()),
        )
        .when(rail, |b| {
            b.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(separator_dot(dot_color.opacity(1. - opacity))),
            )
        })
}

impl Shell {
    pub(crate) fn dock_contents(
        &self,
        horizontal: bool,
        mode: Mode,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let colors = palette(cx);
        let dot_color = Hsla::from(rgb(colors.muted)).opacity(0.52);
        let entries = self.dock_entries();
        let mut order: Vec<_> = (0..entries.len()).collect();
        let reorder = self.dock.reorder.as_ref();
        if let Some(reorder) = reorder {
            reorder.preview(&mut order);
        }
        let list = order.into_iter().enumerate().fold(
            div()
                .id("sidebar-scroll")
                .flex_1()
                .track_scroll(&self.dock.scrollbar.scroll)
                .on_drag_move::<Handle>(cx.listener(
                    move |s, event: &DragMoveEvent<Handle>, _, cx| {
                        s.move_dock_reorder(event.event.position, cx);
                    },
                ))
                .on_drop(cx.listener(|s, _: &Handle, window, cx| {
                    s.finish_dock_reorder(window.mouse_position(), cx);
                }))
                .min_h_0()
                .min_w_0()
                .flex()
                .gap(px(4.))
                .when(horizontal, |d| d.items_center().overflow_x_scroll())
                .when(!horizontal, |d| {
                    d.flex_col().overflow_y_scroll().px(px(LIGHT_ROOM))
                }),
            |list, (position, index)| match &entries[index] {
                Entry::App(app) => {
                    let info = self.dock_app_info(*app);
                    let badge = if *app == DockApp::Library {
                        self.games.len()
                    } else {
                        0
                    };
                    let social = *app == DockApp::Social;
                    let cover = social.then(|| self.community_cover(horizontal, cx)).flatten();
                    let item = self.nav_item(
                        info.target,
                        info.icon,
                        info.name,
                        info.description,
                        badge,
                        cover,
                        cx,
                    );
                    let item = if social {
                        self.community_entry(item, horizontal, cx)
                    } else {
                        item
                    };
                    let item = self.dock_app_actions(item, *app, info.icon, false, cx);
                    let item = item.when(self.can_drag_dock(), |item| {
                        self.dock_reorder_handle(
                            item,
                            Handle::Pinned {
                                index,
                                icon: Some(info.icon),
                            },
                            horizontal,
                            cx,
                        )
                    });
                    if reorder.is_some_and(|drag| drag.shows_icon_at(index)) {
                        list.child(
                            div()
                                .relative()
                                .flex_shrink_0()
                                .child(item.opacity(0.))
                                .child(drop_marker(colors, horizontal)),
                        )
                    } else {
                        list.child(item.into_any_element())
                    }
                }
                _ => {
                    let name = self.dock_group_name(&entries[index]);
                    let key = SharedString::from(format!("dock-separator-{index}"));
                    let separator = div()
                        .id(key)
                        .flex_shrink_0()
                        .when(horizontal, |d| {
                            let anchor = self
                                .hints
                                .register(format!("dock-separator-{index}"), name.clone());
                            d.relative()
                                .w(px(16.))
                                .h(px(44.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(separator_dot(dot_color))
                                .child(crate::widgets::hint::anchor(anchor))
                                .on_hover(cx.listener(move |s, over, _, cx| {
                                    let key = format!("dock-separator-{index}");
                                    if *over {
                                        s.begin_hint(&key, false, cx);
                                    } else {
                                        s.hints.leave(&key);
                                    }
                                    cx.notify();
                                }))
                        })
                        .when(!horizontal && name.is_empty(), |d| {
                            d.py(px(8.))
                                .flex()
                                .justify_center()
                                .child(separator_dot(dot_color))
                        })
                        .when(!horizontal && !name.is_empty(), |d| {
                            d.child(group(
                                name,
                                self.sidebar_frame.labels,
                                position == 0,
                                mode == Mode::Rail,
                                dot_color,
                                if pixel::active(cx) { pixel::NOTE } else { 0x6b7088 },
                            ))
                        })
                        .when(self.can_drag_dock(), |d| {
                            self.dock_reorder_handle(
                                d.cursor_grab(),
                                Handle::Pinned { index, icon: None },
                                horizontal,
                                cx,
                            )
                        })
                        .when(self.can_customize_dock(), |d| {
                            let source = std::rc::Rc::new(std::cell::Cell::new(Bounds::default()));
                            d.relative()
                                .child(crate::widgets::hint::anchor(source.clone()))
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |s, _, window, cx| {
                                        s.open_dock_separator(index, source.get(), window, cx);
                                        cx.stop_propagation();
                                    }),
                                )
                        });
                    let separator =
                        separator.when(reorder.is_some_and(|drag| drag.starts_at(index)), |d| {
                            d.rounded(px(8.))
                                .bg(Hsla::from(rgb(colors.accent)).opacity(0.22))
                        });
                    list.child(separator)
                }
            },
        );
        let end = div()
            .id("dock-end")
            .flex_shrink_0()
            .when(horizontal, |d| d.w(px(14.)).h_full())
            .when(!horizontal, |d| d.h(px(14.)).w_full());
        let scrollbar = if horizontal {
            None
        } else {
            crate::widgets::scrollbar::vertical_scrollbar(
                "dock-scrollbar",
                &self.dock.scrollbar,
                LIGHT_ROOM - 8.,
                |s, over, _| s.dock.scrollbar.hover = over,
                |s, y, _| s.dock.scrollbar.start_thumb_drag(y),
                self.preferences.reduce_motion,
                cx,
            )
        };
        div()
            .id("dock-track")
            .relative()
            .when(!horizontal, |d| d.mx(px(-LIGHT_ROOM)))
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .child(list.child(end))
            .children(scrollbar)
            .children(self.dock_pin_marker(cx))
            .children(self.dock_reorder_icon(horizontal, cx))
    }
}
