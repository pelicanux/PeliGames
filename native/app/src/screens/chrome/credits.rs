use super::*;
impl Shell {
    pub(super) fn load_chrome_licenses(&mut self, cx: &mut Context<Self>) {
        if self.chrome_ui.pages.is_some() || self.chrome_ui.license_loading {
            return;
        }
        self.chrome_ui.license_loading = true;
        cx.spawn(async move |this, cx| {
            let pages = cx
                .background_executor()
                .spawn(async { peligames_desktop::credits::notices() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.chrome_ui.pages = Some(pages);
                s.chrome_ui.license_loading = false;
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn chrome_credits(&self, w: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = |k| self.i18n.section("credits", k);
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let accent = Hsla::from(rgb(colors.accent));
        let license = self.chrome_ui.license;
        let mut body = div()
            .id("credits-content")
            .debug_selector(|| "credits-content".into())
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.chrome_ui.scroll)
            .px(px(20.))
            .py(px(16.))
            .flex()
            .flex_col()
            .gap(px(14.));
        if self.chrome_ui.license {
            body = body
                .child(self.chrome_button("chrome-close", format!("← {}", t("backToCredits")), cx))
                .child(
                    div()
                        .text_size(px(12. * scale))
                        .text_color(rgb(colors.muted))
                        .child(t("originalNotice")),
                );
            if let Some(pages) = &self.chrome_ui.pages {
                let mut nav = div().flex().items_center().gap(px(6.));
                for (id, label) in [("license-first", "«"), ("license-prev", "‹")] {
                    nav = nav.child(
                        self.chrome_button(id, label.into(), cx)
                            .min_w(px(36.))
                            .when(self.chrome_ui.page == 0, |d| d.opacity(0.4)),
                    );
                }
                nav = nav.child(
                    div().flex_1().text_size(px(12.8 * scale)).child(
                        t("pageOf")
                            .replace("{page}", &(self.chrome_ui.page + 1).to_string())
                            .replace("{total}", &pages.len().to_string()),
                    ),
                );
                for (id, label) in [("license-next", "›"), ("license-last", "»")] {
                    nav = nav.child(
                        self.chrome_button(id, label.into(), cx)
                            .min_w(px(36.))
                            .when(self.chrome_ui.page + 1 == pages.len(), |d| d.opacity(0.4)),
                    );
                }
                body = body.child(nav).child(
                    div()
                        .id("license-text")
                        .debug_selector(|| "license-text".into())
                        .max_h(px((f32::from(w.viewport_size().height) - 370.).max(100.)))
                        .overflow_y_scroll()
                        .track_scroll(&self.chrome_ui.license_scroll)
                        .p(px(16.))
                        .rounded(px(9.))
                        .border_1()
                        .border_color(rgba(0x99a3c626))
                        .bg(if palette(cx).light { palette(cx).card } else { rgba(0x070a1466) })
                        .font_family("monospace")
                        .text_size(px(12.48 * scale))
                        .line_height(relative(1.65))
                        .child(pages[self.chrome_ui.page].clone()),
                );
            } else {
                body = body.child(t("loadingNotices"));
            }
            body = body.child(self.chrome_button("credits-source", t("viewSource"), cx));
        } else {
            let hero = div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(
                    div()
                        .size(px(64.))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(15.))
                        .border_1()
                        .border_color(accent.opacity(0.31))
                        .bg(accent.opacity(0.08))
                        .child(brand::logo(53.)),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap(px(9.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(24. * scale))
                                        .child("PeliGames"),
                                )
                                .child(
                                    div()
                                        .rounded_full()
                                        .border_1()
                                        .border_color(accent.opacity(0.32))
                                        .bg(accent.opacity(0.10))
                                        .px(px(8.))
                                        .py(px(2.))
                                        .text_color(rgb(colors.text))
                                        .text_size(px(11. * scale))
                                        .child(format!(
                                            "v{}",
                                            peligames_desktop::launcher_updates::version()
                                        )),
                                ),
                        )
                        .child(div().text_size(px(13. * scale)).child(t("devBy")))
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .text_color(rgb(colors.muted))
                                .child(t("description")),
                        ),
                );

            body = body
                .child(hero)
                .child(
                    credits_section(cx, "community", t("community"))
                        .child(self.chrome_credit_link(
                            "credits-support",
                            t("support"),
                            "LivePix".into(),
                            "donate",
                            cx,
                        ))
                        .child(
                            div()
                                .grid()
                                .grid_cols(if w.viewport_size().width < px(480.) {
                                    1
                                } else {
                                    2
                                })
                                .gap(px(8.))
                                .child(self.chrome_credit_link(
                                    "credits-youtube",
                                    "YouTube".into(),
                                    "@Pelicanux".into(),
                                    "youtube",
                                    cx,
                                ))
                                .child(self.chrome_credit_link(
                                    "credits-discord",
                                    "Discord".into(),
                                    t("community"),
                                    "discord",
                                    cx,
                                )),
                        ),
                )
                .child(credits_section(cx, "hub-grid", t("projects")).child(
                    self.chrome_credit_link(
                        "credits-project",
                        t("project"),
                        "pelicanux / PeliGames".into(),
                        "hub-grid",
                        cx,
                    ),
                ))
                .child(
                    credits_section(cx, "menu-document", t("licenses"))
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .line_height(px(18. * scale))
                                .text_color(rgb(colors.muted))
                                .child(t("launcherLicenseNotice")),
                        )
                        .child(
                            self.chrome_control("credits-licenses", t("readLicense"), cx)
                                .justify_between()
                                .hover(|d| d.bg(colors.card).border_color(accent.opacity(0.40)))
                                .child(icon(cx, "hub-right").size(px(14.))),
                        ),
                );
        }
        let content = div()
            .min_h_0()
            .flex()
            .flex_col()
            .child(body)
            .when(!license, |d| {
                d.child(
                    div()
                        .flex()
                        .justify_end()
                        .flex_shrink_0()
                        .border_t_1()
                        .border_color(colors.line)
                        .px(px(20.))
                        .py(px(12.))
                        .child(self.chrome_button(
                            "credits-dismiss",
                            self.i18n.section("launcherUpdate", "close"),
                            cx,
                        )),
                )
            });
        self.chrome_modal(
            if self.chrome_ui.license {
                t("licenses")
            } else {
                t("title")
            },
            if license { 620. } else { 570. },
            content.into_any_element(),
            w,
            cx,
        )
    }
    fn chrome_credit_link(
        &self,
        id: &str,
        title: String,
        detail: String,
        drawing: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        self.chrome_control(id, String::new(), cx)
            .flex_1()
            .min_w_0()
            .h_auto()
            .py(px(7.))
            .px(px(10.))
            .rounded(px(10.))
            .justify_start()
            .gap(px(12.))
            .bg(colors.card)
            .border_color(colors.line)
            .hover(|d| d.bg(colors.card2).border_color(accent.opacity(0.38)))
            .child(
                div()
                    .size(px(32.))
                    .flex_shrink_0()
                    .rounded(px(8.))
                    .bg(accent.opacity(0.10))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(cx, drawing).size(px(18.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(14.4 * self.preferences.scale))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12. * self.preferences.scale))
                            .text_color(rgb(colors.muted))
                            .child(detail),
                    ),
            )
            .child(icon(cx, "external").size(px(14.)))
            .into_any_element()
    }
}

fn credits_section(cx: &App, drawing: &str, label: String) -> Div {
    div().flex().flex_col().gap(px(7.)).child(
        div()
            .flex()
            .items_center()
            .gap(px(7.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(
                icon(cx, drawing)
                    .size(px(15.))
                    .text_color(rgb(palette(cx).accent)),
            )
            .child(label),
    )
}
