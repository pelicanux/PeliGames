//! Searchable application grid.
use super::*;

impl Shell {
    pub(super) fn open_dock_launcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dock_edit_open() {
            self.close_dock_layer();
        } else {
            let placeholder = self.dock_text("Buscar aplicativos…", "Search applications…");
            let query = cx.new(|cx| {
                let mut input = TextInput::new(placeholder, cx);
                input.compact_chrome = true;
                input.compact_font_size = 13.;
                input
            });
            cx.observe(&query, |_, _, cx| cx.notify()).detach();
            window.focus(&query.focus_handle(cx));
            self.hints.close();
            self.dock.launcher = Some(query);
        }
        cx.notify();
    }

    pub(super) fn dock_launcher(
        &self,
        query: &Entity<TextInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let term = query.read(cx).content.trim().to_lowercase();
        let pinned = self.dock_entries();
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let reduce_motion = self.preferences.reduce_motion;
        let mut tiles = div().grid().grid_cols(4).gap(px(10.)).p(px(4.));
        let mut count = 0;
        for app in DockApp::ALL {
            if pinned.contains(&Entry::App(app)) {
                continue;
            }
            let info = self.dock_app_info(app);
            if !term.is_empty()
                && !info.name.to_lowercase().contains(&term)
                && !info.description.to_lowercase().contains(&term)
            {
                continue;
            }
            count += 1;
            let target = info.target;
            let id = format!("dock-app-{app:?}");
            let hover = self.nav_motion.borrow_mut().sample(
                &id,
                self.dock.launcher_hover == Some(app),
                self.animation_epoch.elapsed().as_secs_f64(),
                reduce_motion,
            );
            // The card grows inside a fixed grid cell so nearby hover targets stay put.
            let scale = if reduce_motion { 1. } else { hover.scale };
            let inset = relative((1. - scale) / 2.);
            let lit = hover.background;
            let card = div()
                .absolute()
                .top(inset)
                .right(inset)
                .bottom(inset)
                .left(inset)
                .rounded(px(13. * scale))
                .border_1()
                .border_color(glass::tile_border(colors).blend(accent.opacity(0.72 * lit)))
                .bg(glass::tile_fill(colors, 0.18))
                .when(lit > 0., |card| {
                    card.shadow(vec![glass::shadow(accent.opacity(0.18 * lit), 0., 0., 6.)])
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .rounded(px(12. * scale))
                                .bg(accent.opacity(0.20 * lit)),
                        )
                });
            // Keep the icon's raster origin fixed while its paint transform animates.
            let contents = div()
                .absolute()
                .inset_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(7.))
                .px(px(4.))
                .child(crate::widgets::icons::nav_icon(
                    cx,
                    info.icon,
                    false,
                    1.10 * scale,
                    lit,
                    0.,
                ))
                .child(
                    div()
                        .max_w_full()
                        .truncate()
                        .text_center()
                        .h(px(18.))
                        .line_height(px(18.))
                        .text_size(px(12. * scale))
                        .child(info.name),
                );
            let tile = div()
                .id(SharedString::from(id))
                .relative()
                .min_w_0()
                .h(px(75.))
                .rounded(px(13.))
                .border_1()
                .border_color(transparent_black())
                .cursor_pointer()
                .focusable()
                .tab_index(0)
                .focus(|d| d.border_color(accent))
                .child(card)
                .child(contents)
                .on_hover(cx.listener(move |s, over, _, cx| {
                    if *over {
                        s.dock.launcher_hover = Some(app);
                    } else if s.dock.launcher_hover == Some(app) {
                        s.dock.launcher_hover = None;
                    }
                    cx.notify();
                }))
                .on_click(cx.listener(move |s, _, _, cx| s.activate_dock_app(target, cx)));
            tiles = tiles.child(self.dock_app_actions(tile, app, info.icon, true, cx));
        }
        if count == 0 {
            tiles = div()
                .py(px(14.))
                .text_color(rgb(colors.muted))
                .child(self.dock_text("Nenhum aplicativo encontrado", "No applications found"));
        }
        let body = div()
            .flex()
            .flex_col()
            .min_h_0()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .h(px(36.))
                    .flex_shrink_0()
                    .rounded_full()
                    .px(px(10.))
                    .border_1()
                    .border_color(glass::tile_border(colors))
                    .bg(glass::tile_fill(colors, 0.30))
                    .child(
                        crate::widgets::icons::icon(cx, "hub-search")
                            .size(px(17.))
                            .text_color(rgb(colors.muted)),
                    )
                    .child(div().flex_1().min_w_0().child(query.clone())),
            )
            .child(
                div()
                    .id("dock-launcher-scroll")
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(tiles),
            )
            .when(self.can_customize_dock(), |d| {
                d.child(
                    crate::widgets::button_frame(cx, "dock-launcher-settings")
                        .tab_index(0)
                        .focusable()
                        .flex_shrink_0()
                        .min_h(px(38.))
                        .rounded_full()
                        .bg(glass::accent_fill(colors, 0.15))
                        .border_color(glass::accent_rim(colors))
                        .hover(|button| button.bg(glass::accent_fill(colors, 0.21)))
                        .focus(|button| button.border_color(accent))
                        .child(
                            crate::widgets::icons::icon(cx, "hub-settings")
                                .size(px(17.))
                                .text_color(accent),
                        )
                        .child(
                            div()
                                .flex_1()
                                .child(self.dock_text("Mais opções", "More options")),
                        )
                        .child(
                            crate::widgets::icons::icon(cx, "hub-right")
                                .size(px(17.))
                                .text_color(accent),
                        )
                        .on_click(cx.listener(|s, _, _, cx| s.open_dock_settings(cx))),
                )
            });
        self.dock_panel(
            self.dock_text("Atalhos", "Shortcuts"),
            body,
            Panel::Launcher,
            cx,
        )
    }
}
