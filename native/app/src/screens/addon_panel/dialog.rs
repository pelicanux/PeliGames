//! Shared modal surface for native add-on controls.
use super::*;

impl Panel {
    fn active_dialog(&self) -> Option<&Control> {
        let view = self.view.as_ref()?;
        let sections = match &view.subpage {
            Some(subpage) => &subpage.sections,
            None => {
                &view
                    .categories
                    .iter()
                    .find(|category| category.id == self.category)?
                    .sections
            }
        };
        sections
            .iter()
            .flat_map(|section| &section.controls)
            .find(|control| matches!(control, Control::Dialog { .. }))
    }

    pub fn dialog_close_action(&self) -> Option<String> {
        match self.active_dialog()? {
            Control::Dialog { close_id, .. } => Some(close_id.clone()),
            _ => None,
        }
    }

    pub(super) fn dialog_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Some(Control::Dialog {
            title,
            icon: icon_name,
            close_id,
            close_label,
            wide,
            controls,
            footer,
        }) = self.active_dialog().cloned()
        else {
            self.dialog_focus = None;
            return None;
        };
        if self.dialog_focus.is_none() {
            let focus = cx.focus_handle();
            focus.focus(window);
            self.dialog_focus = Some(focus);
        }
        let focus = self.dialog_focus.as_ref()?.clone();
        let viewport = window.viewport_size();
        let p = palette(cx);
        let installing = self.nexus_installing();
        let backdrop_close = close_id.clone();
        let key_close = close_id.clone();
        let mut body = div()
            .id("native-addon-dialog-body")
            .min_h_0()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(10.));
        if wide {
            body = body.flex_1().px(px(20.));
        }
        if let Some(error) = &self.error {
            body = body.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(0xf08080))
                    .child(error.clone()),
            );
        }
        for control in controls {
            body = body.child(self.control(control, cx));
        }
        let footer = if footer.is_empty() && !installing {
            None
        } else {
            let mut bar = div()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(8.))
                .flex_shrink_0()
                .px(px(20.))
                .py(px(10.))
                .border_t_1()
                .border_color(p.line);
            if installing {
                bar = bar.child(div().flex_1().min_w_0().child(self.render_nexus_install_progress(cx)));
            }
            for control in footer {
                bar = bar.child(self.control(control, cx));
            }
            Some(bar)
        };
        let panel = div()
            .id("native-addon-dialog")
            .track_focus(&focus)
            .occlude()
            .w(px(if wide { 1080. } else { 718. }))
            .when(wide, |d| d.h((viewport.height - px(84.)).max(px(120.))))
            .max_w_full()
            .max_h((viewport.height - px(if wide { 84. } else { 110. })).max(px(100.)))
            .flex()
            .flex_col()
            .rounded(px(16.))
            .border_1()
            .border_color(p.line)
            .bg(rgb(p.surface))
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .p(px(12.))
                    .border_b_1()
                    .border_color(p.line)
                    .child(icon(cx, &icon_name).text_color(rgb(p.accent)))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .child(title),
                    )
                    .child(
                        button_frame(cx, "native-addon-dialog-close")
                            .size(px(28.))
                            .px_0()
                            .rounded_full()
                            .tab_index(0)
                            .when(installing, |d| d.opacity(0.4))
                            .child(icon(cx, "hub-close").size(px(13.)))
                            .tooltip(move |_, cx| {
                                cx.new(|_| crate::screens::hub::Tip(close_label.clone()))
                                    .into()
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if !s.nexus_installing() {
                                    s.trigger_action(close_id.clone(), cx);
                                }
                            })),
                    ),
            )
            .child(body)
            .children(footer)
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    if !s.nexus_installing() {
                        s.trigger_action(key_close.clone(), cx);
                    }
                    cx.stop_propagation();
                }
            }));
        let overlay = div()
            .id("native-addon-dialog-overlay")
            .occlude()
            .w(viewport.width)
            .h((viewport.height - px(48.)).max(px(100.)))
            .px(px(16.))
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000ad))
            .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
            .on_click(cx.listener(move |s, _, _, cx| {
                if !s.nexus_installing() {
                    s.trigger_action(backdrop_close.clone(), cx);
                }
            }))
            .child(panel.on_click(|_, _, cx| cx.stop_propagation()));
        Some(
            anchored()
                .position(point(px(0.), px(48.)))
                .child(overlay)
                .into_any_element(),
        )
    }
}
