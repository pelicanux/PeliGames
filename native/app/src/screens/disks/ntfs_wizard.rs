use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NtfsWizardState {
    pub step: u8,
    pub backup_confirmed: bool,
    pub filesystem: String,
    pub attempted: bool,
    pub error: Option<String>,
}

impl NtfsWizardState {
    pub fn new(_volume: &Volume, _default_name: &str) -> Self {
        Self {
            step: 1,
            backup_confirmed: false,
            filesystem: "ext4".into(),
            attempted: false,
            error: None,
        }
    }
}

fn warning_box(
    label: String,
    accent: u32,
    text_color: u32,
    scale: f32,
) -> Div {
    div()
        .p(px(12.))
        .rounded(px(10.))
        .border_1()
        .border_color(Hsla::from(rgb(accent)).opacity(0.45))
        .bg(Hsla::from(rgb(accent)).opacity(0.10))
        .text_size(px(12.5 * scale))
        .line_height(px(18.5 * scale))
        .text_color(rgb(text_color))
        .child(label)
}

fn fs_radio_card(
    cx: &App,
    id: &'static str,
    title: &'static str,
    description: String,
    selected: bool,
    scale: f32,
) -> Stateful<Div> {
    let colors = palette(cx);
    div()
        .id(id)
        .debug_selector(move || id.into())
        .focusable()
        .flex_1()
        .min_w(px(180.))
        .p(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(if selected {
            Hsla::from(rgb(colors.accent)).opacity(0.75)
        } else {
            colors.line.into()
        })
        .bg(if selected {
            Hsla::from(rgb(colors.accent)).opacity(0.12)
        } else {
            colors.card2.into()
        })
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(14. * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(
                    div()
                        .size(px(16.))
                        .rounded_full()
                        .border_1()
                        .border_color(if selected {
                            rgb(colors.accent).into()
                        } else {
                            colors.line
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(selected, |d| {
                            d.child(div().size(px(8.)).rounded_full().bg(rgb(colors.accent)))
                        }),
                ),
        )
        .child(
            div()
                .text_size(px(11.5 * scale))
                .line_height(px(16. * scale))
                .text_color(rgb(colors.muted))
                .child(description),
        )
}

fn review_row(colors: crate::widgets::theme::Palette, scale: f32, key: String, val: String) -> Div {
    div()
        .py(px(6.))
        .border_b_1()
        .border_color(colors.line)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .text_size(px(12.5 * scale))
                .text_color(rgb(colors.muted))
                .child(key),
        )
        .child(
            div()
                .text_size(px(13. * scale))
                .font_weight(FontWeight::MEDIUM)
                .child(val),
        )
}

impl Shell {
    pub(super) fn render_ntfs_wizard(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (AnyElement, AnyElement) {
        let Some(editor) = &self.disks.editor else {
            return (div().into_any_element(), div().into_any_element());
        };
        let Some(wizard) = &editor.wizard else {
            return (div().into_any_element(), div().into_any_element());
        };
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let prep = editor.volume.preparation_kind;
        let busy = self.disks.saving;

        let body: AnyElement = match wizard.step {
            1 => {
                let (title, detail) = match prep {
                    Some(PreparationKind::Disk) => (
                        self.tw("prepare_this_empty_drive_for_games"),
                        self.tw("a_gpt_table_and_a_partition_using_the_available_drive_space_will_be_created_this_flow_on"),
                    ),
                    Some(PreparationKind::FreeSpace) => (
                        self.tw("create_a_partition_in_unallocated_space"),
                        self.tw("a_new_partition_will_be_created_only_in_this_free_space_existing_partitions_will_be_pres"),
                    ),
                    Some(PreparationKind::Partition) | None => (
                        self.tw("prepare_this_partition_for_linux_games"),
                        self.tw("only_the_selected_partition_will_be_formatted_other_partitions_on_the_same_drive_will_be"),
                    ),
                };
                let warn_headline = match prep {
                    Some(PreparationKind::Disk) => self.tw("preparation_changes_the_drive_partition_table_and_erases_any_data_on_it"),
                    Some(PreparationKind::FreeSpace) => self.tw("old_data_remaining_in_this_unallocated_space_may_be_erased"),
                    _ => self.tw("formatting_will_erase_all_data_on_this_partition"),
                };
                let warn_detail = if prep.is_some() {
                    self.tw("check_the_device_and_capacity_even_without_a_recognized_filesystem_recoverable_old_data_")
                } else {
                    self.tw("games_documents_photos_and_all_other_files_will_be_lost_if_it_contains_windows_that_inst")
                };
                let check_label = if prep.is_some() {
                    self.tw("i_verified_the_device_and_confirmed_this_space_is_empty_or_backed_up_i_authorize_its_pre")
                } else {
                    self.tw("i_verified_my_backup_on_another_drive_and_understand_that_all_data_on_this_partition_wil")
                };

                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .when(prep.is_none(), |d| {
                        d.child(
                            div()
                                .p(px(10.))
                                .rounded(px(10.))
                                .border_1()
                                .border_color(Hsla::from(rgb(0xf59e0b)).opacity(0.45))
                                .bg(Hsla::from(rgb(0xf59e0b)).opacity(0.10))
                                .text_size(px(12. * scale))
                                .line_height(px(17. * scale))
                                .text_color(rgb(0xfcd34d))
                                .child(self.tw("linux_can_recognize_ntfs_however_differences_in_permissions_links_and_filenames_may_caus")),
                        )
                    })
                    .child(
                        div()
                            .text_size(px(12.5 * scale))
                            .line_height(px(17.5 * scale))
                            .text_color(rgb(colors.text))
                            .child(detail),
                    )
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .line_height(px(17. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.tw("ext4_and_btrfs_are_linux_filesystems_windows_does_not_normally_access_them_without_addit")),
                    )
                    .child(
                        div()
                            .p(px(10.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(Hsla::from(rgb(0xef4444)).opacity(0.45))
                            .bg(Hsla::from(rgb(0xef4444)).opacity(0.10))
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(12.5 * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xfca5a5))
                                    .child(warn_headline),
                            )
                            .child(
                                div()
                                    .text_size(px(12. * scale))
                                    .line_height(px(17. * scale))
                                    .text_color(rgb(0xfecaca))
                                    .child(warn_detail),
                            ),
                    )
                    .child({
                        let checked = wizard.backup_confirmed;
                        div()
                            .id("disk-wizard-backup-toggle")
                            .debug_selector(|| "disk-wizard-backup-toggle".into())
                            .focusable()
                            .w_full()
                            .p(px(10.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(Hsla::from(rgb(colors.accent)).opacity(if checked {
                                0.65
                            } else {
                                0.30
                            }))
                            .bg(Hsla::from(rgb(colors.accent)).opacity(if checked {
                                0.10
                            } else {
                                0.04
                            }))
                            .cursor_pointer()
                            .hover(|s| {
                                s.border_color(Hsla::from(rgb(colors.accent)).opacity(0.6))
                                    .bg(Hsla::from(rgb(colors.accent)).opacity(0.08))
                            })
                            .on_click(cx.listener(|s, _, _, cx| {
                                if let Some(ed) = &mut s.disks.editor
                                    && let Some(wiz) = &mut ed.wizard
                                    && !s.disks.saving
                                {
                                    wiz.backup_confirmed = !wiz.backup_confirmed;
                                    cx.notify();
                                }
                            }))
                            .flex()
                            .items_start()
                            .gap(px(10.))
                            .child(
                                div()
                                    .mt(px(2.))
                                    .size(px(18.))
                                    .flex_shrink_0()
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(if checked {
                                        rgb(colors.accent).into()
                                    } else {
                                        rgba(0xffffff4d)
                                    })
                                    .bg(if checked {
                                        rgb(colors.accent).into()
                                    } else {
                                        rgba(0x00000040)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(0xffffff))
                                    .when(checked, |b| b.child("✓")),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(13. * scale))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(rgb(colors.text))
                                            .child(self.tw("confirm_2")),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12. * scale))
                                            .line_height(px(17. * scale))
                                            .text_color(rgb(colors.muted))
                                            .child(check_label),
                                    ),
                            )
                    })
                    .into_any_element()
            }
            2 => div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(15. * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.tw("choose_the_filesystem_and_name")),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13. * scale))
                                .font_weight(FontWeight::MEDIUM)
                                .child(self.tw("filesystem")),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(10.))
                                .child(
                                    fs_radio_card(
                                        cx,
                                        "disk-wizard-fs-ext4",
                                        "ext4",
                                        self.tw("a_simple_and_reliable_choice_for_a_game_library"),
                                        wizard.filesystem == "ext4",
                                        scale,
                                    )
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        if let Some(ed) = &mut s.disks.editor
                                            && let Some(wiz) = &mut ed.wizard
                                        {
                                            wiz.filesystem = "ext4".into();
                                            cx.notify();
                                        }
                                    })),
                                )
                                .child(
                                    fs_radio_card(
                                        cx,
                                        "disk-wizard-fs-btrfs",
                                        "Btrfs",
                                        self.tw("linux_filesystem_with_features_such_as_snapshots_and_compression_configured_separately"),
                                        wizard.filesystem == "btrfs",
                                        scale,
                                    )
                                    .on_click(cx.listener(|s, _, _, cx| {
                                        if let Some(ed) = &mut s.disks.editor
                                            && let Some(wiz) = &mut ed.wizard
                                        {
                                            wiz.filesystem = "btrfs".into();
                                            cx.notify();
                                        }
                                    })),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(13. * scale))
                                .font_weight(FontWeight::MEDIUM)
                                .child(self.tw("storage_name")),
                        )
                        .child(disk_input_field(
                            window,
                            cx,
                            &self.disks.storage_name_input,
                            busy,
                        ))
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .line_height(px(17. * scale))
                                .text_color(rgb(colors.muted))
                                .child(self.tw(
                                    "use_up_to_16_characters_starting_with_a_letter_or_number_allowed_unaccented_letters_numb",
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(12.5 * scale))
                                .text_color(rgb(colors.accent))
                                .child(format!(
                                    "{} /mnt/{}",
                                    self.tw("destination"),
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
                        "disk-wizard-startup-toggle",
                        self.tw("mount_at_system_startup"),
                        self.tw("the_partition_is_mounted_when_complete_even_if_startup_mounting_is_disabled"),
                        editor.mount_at_startup,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(ed) = &mut s.disks.editor {
                            ed.mount_at_startup = !ed.mount_at_startup;
                            cx.notify();
                        }
                    })),
                )
                .child(
                    crate::widgets::toggle::row(
                        cx,
                        "disk-wizard-shared-toggle",
                        self.tw("use_in_more_than_one_linux_system"),
                        self.tw("so_another_linux_installed_on_this_computer_ubuntu_cachyos_can_also_write_to_the_drive_a"),
                        editor.shared_between_systems,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(ed) = &mut s.disks.editor {
                            ed.shared_between_systems = !ed.shared_between_systems;
                            cx.notify();
                        }
                    })),
                )
                .into_any_element(),
            _ => {
                let review_title = match prep {
                    Some(PreparationKind::Disk) => self.tw("review_the_entire_drive_before_preparing"),
                    Some(PreparationKind::FreeSpace) => self.tw("review_unallocated_space_before_creating_the_partition"),
                    _ => self.tw("review_the_partition_before_erasing"),
                };
                let op_desc = match prep {
                    Some(PreparationKind::Disk) => self.tw("gpt_and_one_partition_on_the_empty_drive"),
                    Some(PreparationKind::FreeSpace) => self.tw("new_partition_only_in_unallocated_space"),
                    _ => self.tw("format_only_this_partition"),
                };
                let fs_value = if prep.is_some() {
                    format!("{}{}", self.tw("new_partition"), wizard.filesystem)
                } else {
                    wizard.filesystem.clone()
                };
                let danger_headline = match prep {
                    Some(PreparationKind::Disk) => self.tw("the_drive_above_will_be_prepared_and_formatted"),
                    Some(PreparationKind::FreeSpace) => self.tw("only_the_selected_unallocated_space_will_be_used_existing_partitions_will_be_preserved"),
                    _ => self.tw("all_data_on_the_partition_above_will_be_erased"),
                };
                let confirm_suffix = match prep {
                    Some(PreparationKind::Disk) => self.tw("to_authorize_preparing_and_formatting_this_entire_drive"),
                    Some(PreparationKind::FreeSpace) => self.tw("to_authorize_creating_and_formatting_a_new_partition_in_this_free_space"),
                    _ => self.tw("to_authorize_erasing_this_partition"),
                };
                let confirm_placeholder = match prep {
                    Some(PreparationKind::Disk) => self.tw("type_confirm_to_prepare_and_format_the_entire_drive"),
                    Some(PreparationKind::FreeSpace) => self.tw("type_confirm_to_create_a_partition_in_unallocated_space"),
                    _ => self.tw("type_confirm_to_erase_the_partition"),
                };
                self.disks
                    .wizard_confirm_input
                    .update(cx, |input, cx| input.set_placeholder(confirm_placeholder, cx));

                let expected_word = self.tw("confirm");
                let prompt = format!("{}\"{expected_word}\"{confirm_suffix}", self.tw("type"));

                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(15. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(review_title),
                    )
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(4.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(colors.line)
                            .bg(colors.card2)
                            .flex()
                            .flex_col()
                            .child(review_row(colors, scale, self.tw("device"), editor.volume.device.clone()))
                            .child(review_row(colors, scale, self.tw("operation"), op_desc))
                            .child(review_row(
                                colors,
                                scale,
                                self.tw("capacity"),
                                format_bytes(editor.volume.extent_size.unwrap_or(editor.volume.size)),
                            ))
                            .child(review_row(colors, scale, self.tw("filesystem_2"), fs_value))
                            .child(review_row(colors, scale, self.tw("name"), editor.storage_name.clone()))
                            .child(review_row(
                                colors,
                                scale,
                                self.tw("destination_2"),
                                format!("/mnt/{}", editor.storage_name),
                            ))
                            .child(review_row(
                                colors,
                                scale,
                                self.tw("mount_at_startup"),
                                if editor.mount_at_startup {
                                    self.tw("yes")
                                } else {
                                    self.tw("no")
                                },
                            ))
                            .child(review_row(
                                colors,
                                scale,
                                self.tw("more_than_one_linux_system"),
                                if editor.shared_between_systems {
                                    self.tw("yes")
                                } else {
                                    self.tw("no")
                                },
                            )),
                    )
                    .child(warning_box(
                        format!(
                            "{danger_headline}\n\n{}",
                            self.tw("close_games_and_files_on_this_drive_the_system_requests_administrator_authorization_when")
                        ),
                        0xef4444,
                        0xfca5a5,
                        scale,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(12.5 * scale))
                                    .line_height(px(18. * scale))
                                    .child(prompt),
                            )
                            .child(disk_input_field(
                                window,
                                cx,
                                &self.disks.wizard_confirm_input,
                                busy || wizard.attempted,
                            )),
                    )
                    .when(busy, |d| {
                        d.child(warning_box(
                            self.tw("waiting_for_authorization_or_preparing_the_partition"),
                            colors.accent,
                            colors.text,
                            scale,
                        ))
                    })
                    .when_some(wizard.error.clone(), |d, err| {
                        d.child(warning_box(
                            format!(
                                "{err}\n\n{}",
                                self.tw("close_this_wizard_and_refresh_drives_to_inspect_the_current_state_before_making_any_furt")
                            ),
                            0xef4444,
                            0xfca5a5,
                            scale,
                        ))
                    })
                    .into_any_element()
            }
        };

        let confirm_word = self
            .disks
            .wizard_confirm_input
            .read(cx)
            .content
            .trim()
            .to_string();
        let can_next = match wizard.step {
            1 => wizard.backup_confirmed,
            2 => is_valid_storage_name(&editor.storage_name),
            _ => {
                !wizard.attempted
                    && is_valid_storage_name(&editor.storage_name)
                    && confirm_word.eq_ignore_ascii_case(&self.tw("confirm"))
            }
        } && !busy;

        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child({
                let back_label = if wizard.step == 1 {
                    self.td("cancel")
                } else {
                    self.tw("back")
                };
                button(cx, "disk-wizard-back", back_label)
                    .debug_selector(|| "disk-wizard-back".into())
                    .h(px(34.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .when(busy, |b| b.opacity(0.45))
                    .when(!busy, |b| {
                        b.cursor_pointer().on_click(cx.listener(|s, _, window, cx| {
                            let step = s
                                .disks
                                .editor
                                .as_ref()
                                .and_then(|e| e.wizard.as_ref())
                                .map(|w| w.step)
                                .unwrap_or(1);
                            if step <= 1 {
                                s.close_disk_editor(Some(window), cx);
                            } else if let Some(ed) = &mut s.disks.editor
                                && let Some(wiz) = &mut ed.wizard
                            {
                                wiz.step -= 1;
                                s.disks.editor_scrollbar.scroll.set_offset(point(px(0.), px(0.)));
                                s.disks.editor_focus.focus(window);
                                cx.notify();
                            }
                        }))
                    })
            })
            .child(if wizard.step < 3 {
                let next_label = if wizard.step == 1 {
                    self.tw("yes_prepare_for_linux")
                } else {
                    self.tw("next")
                };
                button(cx, "disk-wizard-next", next_label)
                    .debug_selector(|| "disk-wizard-next".into())
                    .h(px(34.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .bg(Hsla::from(rgb(colors.accent)).opacity(if can_next { 0.22 } else { 0.08 }))
                    .border_color(Hsla::from(rgb(colors.accent)).opacity(if can_next {
                        0.55
                    } else {
                        0.2
                    }))
                    .when(!can_next, |b| b.opacity(0.45))
                    .when(can_next, |b| {
                        b.cursor_pointer().on_click(cx.listener(|s, _, window, cx| {
                            if let Some(ed) = &mut s.disks.editor
                                && let Some(wiz) = &mut ed.wizard
                                && wiz.step < 3
                            {
                                wiz.step += 1;
                                s.disks.editor_scrollbar.scroll.set_offset(point(px(0.), px(0.)));
                                s.disks.editor_focus.focus(window);
                                cx.notify();
                            }
                        }))
                    })
                    .into_any_element()
            } else {
                let submit_label = if prep.is_some() {
                    self.tw("prepare_and_format")
                } else {
                    self.tw("format_and_erase_this_partition")
                };
                button(cx, "disk-wizard-submit", submit_label)
                    .debug_selector(|| "disk-wizard-submit".into())
                    .h(px(34.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .bg(Hsla::from(rgb(0xef4444)).opacity(if can_next { 0.25 } else { 0.08 }))
                    .border_color(Hsla::from(rgb(0xef4444)).opacity(if can_next {
                        0.6
                    } else {
                        0.2
                    }))
                    .when(!can_next, |b| b.opacity(0.45))
                    .when(can_next, |b| {
                        b.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                            s.run_disk_wizard(cx);
                        }))
                    })
                    .into_any_element()
            });

        let body_el = div()
            .px(px(22.))
            .pt(px(10.))
            .pb(px(14.))
            .flex()
            .flex_col()
            .child(body)
            .into_any_element();

        (body_el, footer.into_any_element())
    }
}
