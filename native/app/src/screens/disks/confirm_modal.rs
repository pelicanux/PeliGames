use super::*;

impl Shell {
    fn close_disk_confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.disks.confirm = None;
        if self.disks.editor.is_some() {
            self.disks.editor_focus.focus(window);
        } else if let Some(target) = self.disks.return_focus.take() {
            target.focus(window);
        }
        cx.notify();
    }

    fn close_disk_result(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.disks.result = None;
        if self.disks.editor.is_some() {
            self.disks.editor_focus.focus(window);
        } else if let Some(target) = self.disks.return_focus.take() {
            target.focus(window);
        }
        cx.notify();
    }

    pub(crate) fn disks_confirm_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let action = self.disks.confirm.clone()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;

        let (title, body, confirm_label, cancel_label, danger) = match &action {
            ConfirmAction::SaveAutomount {
                volume,
                storage_name,
                mount_at_startup,
                shared_between_systems,
            } => {
                let startup_label = if *mount_at_startup {
                    self.td("mount_confirmation_5")
                } else {
                    self.td("mount_confirmation_6")
                };
                let shared_note = if *shared_between_systems {
                    self.td("mount_confirmation_7")
                } else {
                    String::new()
                };
                let msg = self
                    .td("mount_confirmation_8")
                    .replace("{{value1}}", &volume.device)
                    .replace("{{value2}}", storage_name)
                    .replace("{{value3}}", storage_name)
                    .replace("{{value4}}", &startup_label)
                    .replace("{{value5}}", &shared_note);
                (
                    self.td("apply_automatic_mounting"),
                    msg,
                    self.td("authorize_and_save"),
                    self.td("cancel"),
                    false,
                )
            }
            ConfirmAction::RemoveFstab { entry, .. } => {
                let auto_note = if entry.automatic {
                    self.td("mount_confirmation_9")
                } else {
                    self.td("mount_confirmation_10")
                };
                let unmanaged_note = if !entry.managed {
                    self.td("mount_confirmation_11")
                } else {
                    String::new()
                };
                let msg = self
                    .td("mount_confirmation_12")
                    .replace("{{value1}}", &entry.source)
                    .replace("{{value2}}", &entry.mount_path)
                    .replace("{{value3}}", &entry.line)
                    .replace("{{value4}}", &auto_note)
                    .replace("{{value5}}", &unmanaged_note);
                (
                    self.td("remove_fstab_entry"),
                    msg,
                    self.td("authorize_and_remove"),
                    self.td("cancel"),
                    true,
                )
            }
        };

        let btn_color = if danger { 0xef4444 } else { 0x10b981 };
        let max_w = 450_f32.min(f32::from(window.viewport_size().width) - 32.);
        let max_h = (f32::from(window.viewport_size().height) - crate::screens::titlebar::height(cx) - 38.).max(240.);

        Some(
            div()
                .id("disk-confirm-backdrop")
                .debug_selector(|| "disk-confirm-backdrop".into())
                .absolute()
                .top(px(crate::screens::titlebar::height(cx) + 6.))
                .bottom_0()
                .left_0()
                .right_0()
                .bg(rgba(0x000000d0))
                .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, window, cx| {
                        s.close_disk_confirm(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("disk-confirm-modal")
                        .debug_selector(|| "disk-confirm-modal".into())
                        .occlude()
                        .track_focus(&self.disks.confirm_focus)
                        .relative()
                        .w(px(max_w))
                        .max_h(px(max_h))
                        .rounded(px(22.))
                        .clip_corners()
                        .overflow_hidden()
                        .border_1()
                        .border_color(Hsla::from(rgb(0xf59e0b)).opacity(0.45))
                        .bg(rgb(colors.surface))
                        .shadow_lg()
                        .child(self.disks.confirm_material.layer(colors))
                        .font_family(crate::widgets::typography::BODY)
                        .text_color(rgb(colors.text))
                        .flex()
                        .flex_col()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_key_down(cx.listener(|s, e: &KeyDownEvent, window, cx| {
                            if e.keystroke.key == "escape" {
                                s.close_disk_confirm(window, cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(
                            div()
                                .pt(px(20.))
                                .pb(px(12.))
                                .px(px(22.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    icon(cx, "runner-warning")
                                        .size(px(22.))
                                        .flex_shrink_0()
                                        .text_color(rgb(0xf59e0b)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(17. * scale))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                ),
                        )
                        .child(
                            div()
                                .id("disk-confirm-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .px(px(22.))
                                .pb(px(16.))
                                .text_size(px(13. * scale))
                                .line_height(px(19. * scale))
                                .text_color(rgb(colors.muted))
                                .child(body),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(22.))
                                .py(px(14.))
                                .border_t_1()
                                .border_color(colors.line)
                                .bg(if colors.light {
                                    rgba(0xdce4ee90)
                                } else {
                                    rgba(0x0c101890)
                                })
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(10.))
                                .child(
                                    button(cx, "disk-confirm-cancel", cancel_label)
                                        .debug_selector(|| "disk-confirm-cancel".into())
                                        .h(px(38.))
                                        .px(px(14.))
                                        .rounded(px(10.))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|s, _, window, cx| {
                                            s.close_disk_confirm(window, cx);
                                        })),
                                )
                                .child(
                                    button(cx, "disk-confirm-accept", confirm_label)
                                        .debug_selector(|| "disk-confirm-accept".into())
                                        .h(px(38.))
                                        .px(px(14.))
                                        .rounded(px(10.))
                                        .bg(Hsla::from(rgb(btn_color)).opacity(0.22))
                                        .border_color(Hsla::from(rgb(btn_color)).opacity(0.55))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|s, _, window, cx| {
                                            s.execute_confirmed_disk_action(window, cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn disks_result_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let dialog = self.disks.result.clone()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let max_w = 680_f32.min(f32::from(window.viewport_size().width) - 32.);
        let max_h = (f32::from(window.viewport_size().height) - crate::screens::titlebar::height(cx) - 38.).max(240.);

        Some(
            div()
                .id("disk-result-backdrop")
                .debug_selector(|| "disk-result-backdrop".into())
                .absolute()
                .top(px(crate::screens::titlebar::height(cx) + 6.))
                .bottom_0()
                .left_0()
                .right_0()
                .bg(rgba(0x000000d0))
                .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, window, cx| {
                        s.close_disk_result(window, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("disk-result-modal")
                        .debug_selector(|| "disk-result-modal".into())
                        .occlude()
                        .track_focus(&self.disks.result_focus)
                        .relative()
                        .w(px(max_w))
                        .max_h(px(max_h))
                        .rounded(px(22.))
                        .clip_corners()
                        .overflow_hidden()
                        .border_1()
                        .border_color(Hsla::from(rgb(0xef4444)).opacity(0.45))
                        .bg(rgb(colors.surface))
                        .shadow_lg()
                        .child(self.disks.result_material.layer(colors))
                        .font_family(crate::widgets::typography::BODY)
                        .text_color(rgb(colors.text))
                        .flex()
                        .flex_col()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_key_down(cx.listener(|s, e: &KeyDownEvent, window, cx| {
                            if matches!(e.keystroke.key.as_str(), "escape" | "enter") {
                                s.close_disk_result(window, cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(
                            div()
                                .pt(px(20.))
                                .pb(px(12.))
                                .px(px(22.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    icon(cx, "runner-warning")
                                        .size(px(22.))
                                        .flex_shrink_0()
                                        .text_color(rgb(0xef4444)),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_size(px(17. * scale))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(dialog.title),
                                ),
                        )
                        .child(
                            div()
                                .id("disk-result-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .px(px(22.))
                                .pb(px(16.))
                                .text_size(px(13. * scale))
                                .line_height(px(19. * scale))
                                .text_color(rgb(0xfca5a5))
                                .child(dialog.detail),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(22.))
                                .py(px(14.))
                                .border_t_1()
                                .border_color(colors.line)
                                .bg(if colors.light {
                                    rgba(0xdce4ee90)
                                } else {
                                    rgba(0x0c101890)
                                })
                                .flex()
                                .items_center()
                                .justify_end()
                                .child(
                                    button(cx, "disk-result-close", self.td("close"))
                                        .debug_selector(|| "disk-result-close".into())
                                        .h(px(38.))
                                        .px(px(16.))
                                        .rounded(px(10.))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|s, _, window, cx| {
                                            s.close_disk_result(window, cx);
                                        })),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}
