use super::*;

impl Shell {
    pub(super) fn proton_card(
        &self,
        d: &Distribution,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let family = d.family;
        let state = &self.protons.cards[index(family)];
        let release = state.release.as_ref();
        let downloading = self.protons.active == Some(family);
        let enabled = !self.protons.busy() && !state.checking;
        let status = if downloading {
            self.proton_text("installing")
        } else if state.checking {
            self.proton_text("checking")
        } else {
            match release {
                None => self.proton_text("not_checked"),
                Some(r) if r.current.is_none() => self.i18n.section("runners", "notInstalled"),
                Some(r) if r.needs_update => self.proton_text("update_available"),
                _ => self.i18n.section("updater", "updated"),
            }
        };
        let mut card = div()
            .id(SharedString::from(format!("proton-card-{}", family.id())))
            .debug_selector(move || format!("proton-card-{}", family.id()))
            .flex()
            .flex_col()
            .min_w_0()
            .min_h(px(196. * scale))
            .p(px(12.))
            .rounded(px(16.))
            .border_1()
            .border_color(palette(cx).line)
            .bg(palette(cx).card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(10.))
                    .pb(px(7.))
                    .border_b_1()
                    .border_color(palette(cx).line)
                    .child(
                        div()
                            .size(px(34.))
                            .flex_shrink_0()
                            .rounded(px(10.))
                            .bg(rgba(0xffffff0d))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                crate::widgets::artwork::artwork(d.artwork)
                                    .size(px(25.))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(100.))
                            .child(
                                div()
                                    .text_size(px(15. * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_height(px(19. * scale))
                                    .child(proton_display_name(family)),
                            )
                            .child(copy(cx, d.author.into(), 12. * scale)),
                    )
                    .child(
                        div()
                            .px(px(7.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(palette(cx).line)
                            .text_size(px(12. * scale))
                            .text_color(rgb(
                                if release.is_some_and(|r| r.current.is_some() && !r.needs_update) {
                                    0x84c8ac
                                } else {
                                    0x9aa1b8
                                },
                            ))
                            .child(status),
                    ),
            );
        if let Some(note) = d.note {
            card = card.child(
                copy(cx, self.proton_text(note), 12. * scale)
                    .line_height(px(16. * scale))
                    .mt(px(7.)),
            );
        }
        card = card.child(div().my(px(8.)).flex().flex_col().gap(px(3.)).children(
            [false, true].map(|available| {
                div()
                    .flex()
                    .items_start()
                    .gap(px(12.))
                    .child(div().w(px(80.)).flex_shrink_0().child(copy(
                        cx,
                        self.proton_text(if available { "available" } else { "installed" }),
                        13. * scale,
                    )))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x(px(8.))
                            .text_size(px(13. * scale))
                            .line_height(px(18. * scale))
                            .child(if available {
                                release.map(|r| r.latest.clone()).unwrap_or("—".into())
                            } else {
                                release
                                    .and_then(|r| r.current.clone())
                                    .unwrap_or(self.proton_text("none"))
                            })
                            .when(
                                available && release.is_some_and(|r| r.asset.size > 0),
                                |s| {
                                    s.child(
                                        div()
                                            .text_size(px(12. * scale))
                                            .text_color(rgb(palette(cx).muted))
                                            .child(format_transfer_bytes(
                                                release.unwrap().asset.size as f64,
                                            )),
                                    )
                                },
                            ),
                    )
            }),
        ));
        let mut actions = if downloading {
            let enabled = !self.protons.cancelling;
            div().flex().flex_wrap().gap(px(8.)).child(
                action(
                    cx,
                    format!("runner-cancel-{}", family.id()),
                    self.i18n.section(
                        "runners",
                        if self.protons.cancelling {
                            "cancelling"
                        } else {
                            "cancel"
                        },
                    ),
                    "runner-stop",
                    false,
                    enabled,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled {
                        s.protons.cancelling = true;
                        s.protons.operations.cancel();
                        cx.notify();
                    }
                })),
            )
        } else {
            let current = release.and_then(|r| r.current.as_ref()).is_some();
            let install_enabled = enabled && release.is_some_and(|r| r.needs_update);
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .when(!current || release.is_some_and(|r| r.needs_update), |s| {
                    s.child(
                        action(
                            cx,
                            format!("runner-install-{}", family.id()),
                            self.proton_text(if current { "update" } else { "install" }),
                            "runner-download",
                            true,
                            install_enabled,
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if install_enabled {
                                s.install_proton(family, cx);
                            }
                        })),
                    )
                })
                .child(
                    action(
                        cx,
                        format!("runner-check-{}", family.id()),
                        self.proton_text(if state.checking {
                            "checking"
                        } else {
                            "check_for_updates"
                        }),
                        "runner-repair",
                        false,
                        enabled,
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if enabled {
                            s.check_proton(family, cx);
                        }
                    })),
                )
        };
        if self.protons.progress_family == Some(family) {
            if let Some(p) = &self.protons.progress {
                card = card.child(self.proton_progress(cx, p, scale));
            } else if downloading {
                card = card.child(div().py(px(12.)).child(copy(
                    cx,
                    self.proton_text("preparing_download"),
                    13. * scale,
                )));
            }
        }
        if let Some(message) = &state.message {
            card = card.child(
                div()
                    .mt(px(12.))
                    .child(copy(cx, message.clone(), 13. * scale)),
            );
        }
        if let Some(path) = release.and_then(|r| r.installed_path.clone()) {
            actions = actions.child(
                action(
                    cx,
                    format!("runner-path-{}", family.id()),
                    self.proton_text("open_install_location"),
                    "details-folder",
                    false,
                    !downloading,
                )
                .on_click(move |_, _, cx| {
                    if !downloading {
                        cx.open_with_system(std::path::Path::new(&path));
                    }
                }),
            );
        }
        if let Some(version) = release.and_then(|r| r.current.clone()) {
            actions = actions.child(
                action(
                    cx,
                    format!("runner-remove-{}", family.id()),
                    self.proton_text("remove"),
                    "runner-trash",
                    false,
                    enabled,
                )
                .text_color(rgb(0xe7a1a1))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if enabled {
                        s.protons.confirmation = Some(Confirmation::Remove {
                            family,
                            version: version.clone(),
                        });
                        cx.notify();
                    }
                })),
            );
        }

        card.child(div().flex_grow()).child(actions)
    }
    fn proton_progress(&self, cx: &App, p: &Progress, scale: f32) -> Div {
        let complete = p.phase == "complete";
        let percent = if p.total > 0 {
            (p.downloaded as f32 / p.total as f32).clamp(0., 1.)
        } else {
            0.
        };
        div()
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(7.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(13. * scale))
                            .text_color(rgb(if complete { 0x68ba91 } else { 0xf2f3f8 }))
                            .child(self.i18n.section(
                                "runners",
                                if self.protons.cancelling {
                                    "cancelling"
                                } else {
                                    p.phase
                                },
                            )),
                    )
                    .when(p.phase == "downloading" && p.total > 0, |s| {
                        s.child(format!("{:.0}%", percent * 100.))
                    }),
            )
            .when(!complete, |s| {
                s.child(
                    div()
                        .flex()
                        .justify_between()
                        .child(copy(
                            cx,
                            format!(
                                "{} / {}",
                                format_transfer_bytes(p.downloaded as f64),
                                format_transfer_bytes(p.total as f64)
                            ),
                            12. * scale,
                        ))
                        .child(copy(
                            cx,
                            format!("{}/s", format_transfer_bytes(p.speed_bytes_per_sec)),
                            12. * scale,
                        )),
                )
                .child(
                    div()
                        .h(px(5.))
                        .w_full()
                        .rounded_full()
                        .bg(rgba(0x8c96aa26))
                        .child(
                            div()
                                .h_full()
                                .w(relative(if p.phase == "downloading" {
                                    percent
                                } else {
                                    1.
                                }))
                                .rounded_full()
                                .bg(rgb(0x68ba91)),
                        ),
                )
            })
    }
}
