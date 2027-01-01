use super::*;

impl Shell {
    pub(crate) fn disks_editor_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let editor = self.disks.editor.clone()?;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let busy = self.disks.saving;
        let free_label = self.td("free_space");
        let vol_title = volume_title(&editor.volume, &free_label).to_string();
        let size_text = format_bytes(editor.volume.extent_size.unwrap_or(editor.volume.size));
        let fs_text = if editor.volume.preparation_kind == Some(PreparationKind::FreeSpace) {
            self.td("unallocated_space")
        } else if editor.volume.filesystem.is_empty() {
            self.td("no_filesystem")
        } else {
            editor.volume.filesystem.clone()
        };

        let is_wizard = editor.wizard.is_some();

        let header_divider = if let Some(wizard) = &editor.wizard {
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(3.))
                .children((1..=3u8).map(|n| {
                    div().flex_1().h(px(2.5)).bg(if n <= wizard.step {
                        rgb(colors.accent).into()
                    } else {
                        colors.line
                    })
                }))
                .into_any_element()
        } else {
            div().w_full().h(px(1.)).bg(colors.line).into_any_element()
        };

        let step_badge = editor.wizard.as_ref().map(|wizard| {
            div()
                .px(px(9.))
                .py(px(2.5))
                .rounded_full()
                .bg(Hsla::from(rgb(colors.accent)).opacity(0.14))
                .border_1()
                .border_color(Hsla::from(rgb(colors.accent)).opacity(0.35))
                .text_size(px(11. * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors.accent))
                .whitespace_nowrap()
                .child(format!("{} {} / 3", self.tw("step"), wizard.step))
        });

        let header = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .pt(px(12.))
                    .pb(px(10.))
                    .px(px(22.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(16. * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.td("edit_storage")),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(colors.muted))
                                    .truncate()
                                    .child(format!(
                                        "{vol_title} · {} · {fs_text} · {size_text}",
                                        editor.volume.device
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .children(step_badge)
                            .child(
                                div()
                                    .id("disk-editor-close-x")
                                    .debug_selector(|| "disk-editor-close-x".into())
                                    .focusable()
                                    .size(px(26.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(colors.line)
                                    .bg(colors.card2)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(!busy, |d| {
                                        d.cursor_pointer()
                                            .hover(|s| s.bg(rgba(0xffffff1a)))
                                            .on_click(cx.listener(|s, _, window, cx| {
                                                s.close_disk_editor(Some(window), cx);
                                            }))
                                    })
                                    .when(busy, |d| d.opacity(0.45))
                                    .child(icon(cx, "close").size(px(13.)).text_color(rgb(colors.text))),
                            ),
                    ),
            )
            .child(header_divider);

        let (body, footer) = if editor.wizard.is_some() {
            self.render_ntfs_wizard(window, cx)
        } else {
            self.render_standard_editor(window, &editor, cx)
        };

        let max_h = (f32::from(window.viewport_size().height) - crate::screens::titlebar::height(cx) - 22.).max(280.);
        let wizard_h = max_h.min(680.);
        let width = 680_f32.min(f32::from(window.viewport_size().width) - 32.);
        let scrollbar = crate::widgets::scrollbar::vertical_scrollbar(
            "disk-editor-scrollbar",
            &self.disks.editor_scrollbar,
            6.,
            |s, hover, _| s.disks.editor_scrollbar.hover = hover,
            |s, y, _| {
                s.disks.editor_scrollbar.start_thumb_drag(y);
                s.disks.editor_active_scrollbar = true;
            },
            self.preferences.reduce_motion,
            cx,
        );

        Some(
            div()
                .id("disk-editor-backdrop")
                .debug_selector(|| "disk-editor-backdrop".into())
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
                        s.close_disk_editor(Some(window), cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("disk-editor-modal")
                        .debug_selector(|| "disk-editor-modal".into())
                        .occlude()
                        .track_focus(&self.disks.editor_focus)
                        .relative()
                        .w(px(width))
                        .max_h(px(max_h))
                        .when(is_wizard, |d| d.h(px(wizard_h)))
                        .rounded(px(22.))
                        .clip_corners()
                        .overflow_hidden()
                        .border_1()
                        .border_color(Hsla::from(rgb(colors.accent)).opacity(0.45))
                        .bg(rgb(colors.surface))
                        .shadow_lg()
                        .child(self.disks.editor_material.layer(colors))
                        .font_family(crate::widgets::typography::BODY)
                        .text_color(rgb(colors.text))
                        .flex()
                        .flex_col()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_key_down(cx.listener(|s, e: &KeyDownEvent, window, cx| {
                            if e.keystroke.key == "escape" {
                                s.close_disk_editor(Some(window), cx);
                                cx.stop_propagation();
                            }
                        }))
                        .child(header)
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .child(
                                    div()
                                        .id("disk-editor-scroll")
                                        .w_full()
                                        .h_full()
                                        .overflow_y_scroll()
                                        .track_scroll(&self.disks.editor_scrollbar.scroll)
                                        .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
                                        .child(body),
                                )
                                .children(scrollbar),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .px(px(22.))
                                .py(px(10.))
                                .border_t_1()
                                .border_color(colors.line)
                                .bg(if colors.light {
                                    rgba(0xdce4ee90)
                                } else {
                                    rgba(0x0c101890)
                                })
                                .child(footer),
                        ),
                )
                .into_any_element(),
        )
    }

    fn render_standard_editor(
        &self,
        window: &Window,
        editor: &EditorState,
        cx: &mut Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let blocked = if (is_ntfs(&editor.volume) || editor.volume.preparation_kind.is_some())
            && !editor.volume.format_blocked_reason.is_empty()
        {
            editor.volume.format_blocked_reason.clone()
        } else {
            editor.volume.blocked_reason.clone()
        };
        let is_blocked = !blocked.is_empty();
        let valid_name = is_valid_storage_name(&editor.storage_name);
        let already_shared = editor.volume.shared_between_systems;
        let can_save = !is_blocked && valid_name && !self.disks.saving;

        let shared_hint = if already_shared {
            self.td("this_storage_is_already_open_to_other_linux_systems_any_account_can_write_to_it")
        } else {
            self.td("so_another_linux_installed_on_this_computer_can_write_here_too_on_save_every_current_fil")
        };

        let mut footer_hint =
            self.td("uses_uuid_to_identify_the_partition_and_nofail_so_a_disconnected_drive_does_not_block_st");
        if !editor.shared_between_systems {
            footer_hint.push_str(&self.td("existing_file_permissions_are_preserved"));
        }

        let body = div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .when(is_blocked, |d| {
                d.child(
                    div()
                        .p(px(12.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Hsla::from(rgb(0xf59e0b)).opacity(0.45))
                        .bg(Hsla::from(rgb(0xf59e0b)).opacity(0.10))
                        .text_size(px(13. * scale))
                        .line_height(px(19. * scale))
                        .text_color(rgb(0xfcd34d))
                        .child(blocked),
                )
            })
            .when(!is_blocked, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13. * scale))
                                .font_weight(FontWeight::MEDIUM)
                                .child(self.td("storage_name")),
                        )
                        .child(disk_input_field(
                            window,
                            cx,
                            &self.disks.storage_name_input,
                            self.disks.saving,
                        ))
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .line_height(px(17. * scale))
                                .text_color(rgb(colors.muted))
                                .child(self.td(
                                    "use_up_to_16_characters_and_start_the_name_with_a_letter_or_number_allowed_unaccented_le",
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(12.5 * scale))
                                .text_color(rgb(colors.accent))
                                .child(format!(
                                    "{} /mnt/{}",
                                    self.td("mount_folder"),
                                    if editor.storage_name.is_empty() {
                                        "..."
                                    } else {
                                        &editor.storage_name
                                    }
                                )),
                        ),
                )
                .child(
                    crate::widgets::toggle::row(
                        cx,
                        "disk-startup-toggle",
                        self.td("mount_at_system_startup"),
                        String::new(),
                        editor.mount_at_startup,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(ed) = &mut s.disks.editor
                            && !s.disks.saving
                        {
                            ed.mount_at_startup = !ed.mount_at_startup;
                            cx.notify();
                        }
                    })),
                )
                .child(
                    crate::widgets::toggle::row(
                        cx,
                        "disk-shared-toggle",
                        self.td("use_in_more_than_one_linux_system"),
                        shared_hint,
                        editor.shared_between_systems,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(ed) = &mut s.disks.editor
                            && !s.disks.saving
                        {
                            ed.shared_between_systems = !ed.shared_between_systems;
                            cx.notify();
                        }
                    })),
                )
                .child(
                    div()
                        .p(px(12.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(colors.card2)
                        .text_size(px(12. * scale))
                        .line_height(px(18. * scale))
                        .text_color(rgb(colors.muted))
                        .child(footer_hint),
                )
            })
            .into_any_element();

        let footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(10.))
            .child(
                button(cx, "disk-editor-cancel", self.td("close"))
                    .debug_selector(|| "disk-editor-cancel".into())
                    .h(px(38.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .when(self.disks.saving, |b| b.opacity(0.45))
                    .when(!self.disks.saving, |b| {
                        b.cursor_pointer().on_click(cx.listener(|s, _, window, cx| {
                            s.close_disk_editor(Some(window), cx);
                        }))
                    }),
            )
            .when(!is_blocked, |row| {
                let save_label = if self.disks.saving {
                    self.td("applying")
                } else {
                    self.td("save_automatic_mounting")
                };
                row.child(
                    button(cx, "disk-editor-save", save_label)
                        .debug_selector(|| "disk-editor-save".into())
                        .h(px(38.))
                        .px(px(14.))
                        .rounded(px(10.))
                        .bg(Hsla::from(rgb(0x10b981)).opacity(if can_save {
                            0.22
                        } else {
                            0.08
                        }))
                        .border_color(Hsla::from(rgb(0x10b981)).opacity(if can_save {
                            0.55
                        } else {
                            0.2
                        }))
                        .when(!can_save, |b| b.opacity(0.45))
                        .when(can_save, |b| {
                            b.cursor_pointer().on_click(cx.listener(|s, _, window, cx| {
                                s.request_save_automount_confirmation(window, cx);
                            }))
                        }),
                )
            })
            .into_any_element();

        (body, footer)
    }
}
