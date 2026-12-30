//! The panel of the shortcuts: the search, the shelf and the way to more options.
use super::*;

impl Shell {
    pub(super) fn open_dock_launcher(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dock_edit_open() {
            self.close_dock_layer();
        } else {
            let placeholder = self.dock_text("Buscar atalhos…", "Search shortcuts…");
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
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let shelf = self.dock_shelf(&term, cx).unwrap_or_else(|| {
            div()
                .py(px(14.))
                .text_color(rgb(colors.muted))
                .child(self.dock_text("Nenhum atalho encontrado", "No shortcuts found"))
        });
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
                    .child(shelf),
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
            self.dock_launcher_text()[0].clone(),
            body,
            Panel::Launcher,
            cx,
        )
    }
}
