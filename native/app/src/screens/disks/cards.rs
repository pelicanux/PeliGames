use super::*;

fn card_action_button(
    cx: &App,
    id: String,
    icon_name: &'static str,
    busy: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    div()
        .id(SharedString::from(id.clone()))
        .debug_selector(move || id.clone())
        .focusable()
        .size(px(30.))
        .rounded(px(6.))
        .border_1()
        .border_color(colors.line)
        .bg(colors.card2)
        .flex()
        .items_center()
        .justify_center()
        .when(busy, |d| d.opacity(0.45))
        .when(!busy, |d| {
            d.cursor_pointer().hover(|s| {
                s.border_color(Hsla::from(rgb(colors.accent)).opacity(0.6))
                    .bg(Hsla::from(rgb(colors.accent)).opacity(0.14))
            })
        })
        .child(
            icon(cx, icon_name)
                .size(px(15.))
                .text_color(rgb(colors.text)),
        )
}

fn badge_pill(label: String, text_color: u32, bg_color: Hsla, scale: f32) -> Div {
    div()
        .px(px(7.))
        .py(px(2.))
        .rounded(px(999.))
        .bg(bg_color)
        .text_size(px(11. * scale))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(text_color))
        .child(label)
}

impl Shell {
    pub(super) fn render_disks_page(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let available_width =
            (f32::from(window.bounds().size.width) - self.sidebar_frame.slot - 66.).min(1424.);
        let cols = if available_width >= 780. {
            3
        } else if available_width >= 520. {
            2
        } else {
            1
        };

        let header = div()
            .mb(px(20.))
            .flex()
            .flex_wrap()
            .items_start()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(240.))
                    .child(
                        div()
                            .text_size(px(28. * scale))
                            .font_weight(FontWeight::BOLD)
                            .child(self.td("automatic_drive_mounting")),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(15. * scale))
                            .line_height(px(22. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.td(
                                "choose_a_storage_partition_one_name_sets_the_filesystem_label_gpt_partition_name_and_fol",
                            )),
                    ),
            )
            .child({
                let label = if self.disks.loading {
                    self.td("finding_drives")
                } else {
                    self.td("refresh_drives")
                };
                let disabled = self.disks.loading || self.disks.busy();
                button(cx, "disks-refresh", label)
                    .debug_selector(|| "disks-refresh".into())
                    .h(px(36.))
                    .px(px(14.))
                    .rounded(px(10.))
                    .when(disabled, |b| b.opacity(0.5))
                    .when(!disabled, |b| {
                        b.cursor_pointer().on_click(cx.listener(|s, _, _, cx| {
                            s.refresh_disks(cx);
                        }))
                    })
            });

        let feedback = div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .when_some(self.disks.error.clone(), |d, err| {
                d.mb(px(14.)).child(
                    div()
                        .p(px(12.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Hsla::from(rgb(0xef4444)).opacity(0.45))
                        .bg(Hsla::from(rgb(0xef4444)).opacity(0.10))
                        .text_size(px(13. * scale))
                        .line_height(px(18. * scale))
                        .text_color(rgb(0xfca5a5))
                        .child(err),
                )
            })
            .when_some(self.disks.info.clone(), |d, msg| {
                d.mb(px(14.)).child(
                    div()
                        .p(px(12.))
                        .rounded(px(10.))
                        .border_1()
                        .border_color(Hsla::from(rgb(0x10b981)).opacity(0.45))
                        .bg(Hsla::from(rgb(0x10b981)).opacity(0.10))
                        .text_size(px(13. * scale))
                        .line_height(px(18. * scale))
                        .text_color(rgb(0x6ee7b7))
                        .child(msg),
                )
            });

        let section_bg = if colors.opaque {
            rgb(colors.surface).into()
        } else {
            colors.card
        };

        let volumes_section = div()
            .id("disks-volumes-section")
            .debug_selector(|| "disks-volumes-section".into())
            .min_w_0()
            .p(px(20.))
            .rounded(px(16.))
            .border_1()
            .border_color(colors.line)
            .bg(section_bg)
            .backdrop_blur(px(colors.page_blur))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        icon(cx, "floppy")
                            .size(px(18.))
                            .text_color(rgb(colors.accent)),
                    )
                    .child(
                        div()
                            .text_size(px(17. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.td("available_partitions")),
                    ),
            )
            .child(if self.disks.volumes.is_empty() {
                div()
                    .py(px(16.))
                    .text_size(px(13.5 * scale))
                    .text_color(rgb(colors.muted))
                    .child(if self.disks.loading {
                        self.td("finding_drives")
                    } else {
                        self.td("no_storage_partitions_found")
                    })
                    .into_any_element()
            } else {
                let rows: Vec<Vec<usize>> = (0..self.disks.volumes.len())
                    .collect::<Vec<_>>()
                    .chunks(cols)
                    .map(|c| c.to_vec())
                    .collect();
                let mut grid = div().flex().flex_col().gap(px(12.));
                for chunk in rows {
                    let mut row = div().flex().flex_wrap().gap(px(12.));
                    for idx in chunk {
                        row = row.child(self.render_volume_card(idx, &self.disks.volumes[idx], cx));
                    }
                    grid = grid.child(row);
                }
                grid.into_any_element()
            });

        let fstab_section = div()
            .id("disks-fstab-section")
            .debug_selector(|| "disks-fstab-section".into())
            .mt(px(16.))
            .min_w_0()
            .p(px(20.))
            .rounded(px(16.))
            .border_1()
            .border_color(colors.line)
            .bg(section_bg)
            .backdrop_blur(px(colors.page_blur))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(17. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.td("entries_in_etc_fstab")),
                    )
                    .child(
                        div()
                            .text_size(px(13. * scale))
                            .line_height(px(19. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.td(
                                "data_mounts_under_mnt_the_x_removes_only_that_line_s_configuration_it_does_not_eject_the",
                            )),
                    ),
            )
            .child(if self.disks.fstab_entries.is_empty() {
                div()
                    .py(px(10.))
                    .text_size(px(13. * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.td("no_supported_data_entries_under_mnt"))
                    .into_any_element()
            } else {
                let mut list = div().flex().flex_col().gap(px(8.));
                for (idx, entry) in self.disks.fstab_entries.iter().enumerate() {
                    list = list.child(self.render_fstab_row(idx, entry, cx));
                }
                list.into_any_element()
            });

        div()
            .id("disks-settings-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(px(22.))
            .child(
                div()
                    .w(px(available_width))
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(feedback)
                    .child(volumes_section)
                    .child(fstab_section),
            )
            .into_any_element()
    }

    fn render_volume_card(
        &self,
        index: usize,
        volume: &Volume,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let free_label = self.td("free_space");
        let title = volume_title(volume, &free_label).to_string();
        let is_free_space = volume.preparation_kind == Some(PreparationKind::FreeSpace);
        let size_bytes = volume.extent_size.unwrap_or(volume.size);
        let configured = !volume.configured_path.is_empty() || volume.mount_at_startup;
        let busy = self.disks.busy();
        let operating_this = self.disks.operating.as_deref() == Some(&volume.id);

        let fs_label = if is_free_space {
            self.td("unallocated_space")
        } else if volume.filesystem.is_empty() {
            self.td("no_filesystem")
        } else {
            volume.filesystem.clone()
        };

        let mount_status = if let Some(first_mount) = volume.mounts.first() {
            first_mount.clone()
        } else if !volume.configured_path.is_empty() {
            format!("{} ({})", self.td("not_mounted"), volume.configured_path)
        } else {
            self.td("not_mounted")
        };

        let can_ops = !is_free_space
            && volume.operations_blocked_reason.is_empty()
            && !volume.uuid.is_empty();
        let is_mounted = !volume.mounts.is_empty();
        let needs_remount = is_mounted
            && !volume.configured_path.is_empty()
            && volume.mounts.first() != Some(&volume.configured_path);

        let vol_for_open = volume.clone();
        let vol_for_toggle = volume.clone();
        let vol_for_remount = volume.clone();

        div()
            .id(SharedString::from(format!("disk-volume-card-{index}")))
            .debug_selector(move || format!("disk-volume-card-{index}"))
            .w(px(240.))
            .min_h(px(112.))
            .p(px(14.))
            .rounded(px(12.))
            .border_1()
            .border_color(if configured {
                Hsla::from(rgb(colors.accent)).opacity(0.55)
            } else {
                colors.line.into()
            })
            .bg(if configured {
                Hsla::from(rgb(colors.accent)).opacity(0.08)
            } else {
                colors.card2.into()
            })
            .cursor_pointer()
            .hover(|s| {
                s.border_color(Hsla::from(rgb(colors.accent)).opacity(0.75))
                    .bg(Hsla::from(rgb(colors.accent)).opacity(0.12))
            })
            .on_click(cx.listener(move |s, _, window, cx| {
                s.open_disk_editor(vol_for_open.clone(), window, cx);
            }))
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(14.5 * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5 * scale))
                                    .text_color(rgb(colors.muted))
                                    .truncate()
                                    .child(format!(
                                        "{} · {}",
                                        volume.device,
                                        format_bytes(size_bytes)
                                    )),
                            ),
                    )
                    .when(can_ops, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .when(is_mounted || !volume.configured_path.is_empty(), |row| {
                                    let op = if is_mounted {
                                        StorageOperation::Unmount
                                    } else {
                                        StorageOperation::Mount
                                    };
                                    let icon_name = if is_mounted { "eject" } else { "folder" };
                                    row.child(
                                        card_action_button(
                                            cx,
                                            format!("disk-card-action-{index}"),
                                            icon_name,
                                            busy || operating_this,
                                        )
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            |_, _, cx| cx.stop_propagation(),
                                        )
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            cx.stop_propagation();
                                            s.run_disk_operation(vol_for_toggle.clone(), op, cx);
                                        })),
                                    )
                                })
                                .when(needs_remount, |row| {
                                    row.child(
                                        card_action_button(
                                            cx,
                                            format!("disk-card-remount-{index}"),
                                            "repair",
                                            busy || operating_this,
                                        )
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            |_, _, cx| cx.stop_propagation(),
                                        )
                                        .on_click(cx.listener(move |s, _, _, cx| {
                                            cx.stop_propagation();
                                            s.run_disk_operation(
                                                vol_for_remount.clone(),
                                                StorageOperation::Remount,
                                                cx,
                                            );
                                        })),
                                    )
                                }),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.))
                            .child(badge_pill(
                                fs_label,
                                colors.text,
                                rgba(0xffffff16).into(),
                                scale,
                            ))
                            .when(volume.mount_at_startup, |row| {
                                row.child(badge_pill(
                                    self.td("mount_at_startup"),
                                    0x6ee7b7,
                                    Hsla::from(rgb(0x10b981)).opacity(0.18),
                                    scale,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(11.5 * scale))
                            .text_color(if is_mounted {
                                rgb(colors.text)
                            } else {
                                rgb(colors.muted)
                            })
                            .truncate()
                            .child(mount_status),
                    ),
            )
            .into_any_element()
    }

    fn render_fstab_row(
        &self,
        index: usize,
        entry: &FstabEntry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let matching_volume = self
            .disks
            .volumes
            .iter()
            .find(|v| matches_fstab_entry(v, entry));
        let detected = matching_volume.is_some();

        let kind_badge = if entry.managed {
            badge_pill(
                self.td("managed_by_peligames"),
                0x6ee7b7,
                Hsla::from(rgb(0x10b981)).opacity(0.16),
                scale,
            )
        } else {
            badge_pill(
                self.td("existing_entry"),
                colors.muted,
                rgba(0xffffff14).into(),
                scale,
            )
        };
        let startup_text = if entry.automatic {
            self.td("mount_at_startup")
        } else {
            self.td("startup_disabled_noauto")
        };
        let missing_suffix = if detected {
            String::new()
        } else {
            self.td("drive_not_detected")
        };
        let entry_for_remove = entry.clone();
        let busy = self.disks.busy();

        div()
            .id(SharedString::from(format!("disk-fstab-row-{index}")))
            .debug_selector(move || format!("disk-fstab-row-{index}"))
            .p(px(12.))
            .rounded(px(10.))
            .border_1()
            .border_color(colors.line)
            .bg(colors.card2)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px(13.5 * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.mount_path.clone()),
                            )
                            .child(kind_badge),
                    )
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .truncate()
                            .child(format!(
                                "{} · {startup_text}{missing_suffix}",
                                entry.source
                            )),
                    ),
            )
            .child(
                card_action_button(
                    cx,
                    format!("disk-fstab-remove-{index}"),
                    "close",
                    busy,
                )
                .when(!busy, |btn| {
                    btn.on_click(cx.listener(move |s, _, window, cx| {
                        s.request_remove_fstab_confirmation(entry_for_remove.clone(), window, cx);
                    }))
                }),
            )
            .into_any_element()
    }
}
