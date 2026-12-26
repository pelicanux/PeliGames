use super::*;
impl Shell {
    pub(super) fn check_chrome_update(&mut self, manual: bool, cx: &mut Context<Self>) {
        if self.chrome_ui.checking {
            return;
        }
        self.chrome_ui.checking = true;
        self.chrome_ui.update_error = None;
        let host = self.services.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let started = Instant::now();
            let result = cx
                .background_executor()
                .spawn(async move { host.check_launcher_update() })
                .await;
            if manual {
                cx.background_executor()
                    .timer(Duration::from_secs(3).saturating_sub(started.elapsed()))
                    .await;
            }
            let _ = this.update(cx, |s, cx| {
                s.chrome_ui.checking = false;
                match result {
                    Ok(info) => {
                        let version = info.latest.as_deref().filter(|_| info.available);
                        s.notify_component_update("launcher", version, cx);
                        s.chrome_ui.update = Some(info);
                    }
                    Err(error) => {
                        s.chrome_ui.update_error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn chrome_update(&self, w: &Window, cx: &mut Context<Self>) -> AnyElement {
        let t = |k| self.i18n.section("launcherUpdate", k);
        let colors = palette(cx);
        let mut body = div()
            .id("launcher-update-dialog")
            .debug_selector(|| "launcher-update-dialog".into())
            .p(px(24.))
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.))
            .text_size(px(14. * self.preferences.scale));
        if let Some(info) = &self.chrome_ui.update {
            body = body
                .child(div().text_color(rgb(colors.muted)).child(format!(
                    "{} v{}",
                    t("current"),
                    info.current
                )))
                .child(if info.latest.is_none() {
                    t("noRelease")
                } else if info.available {
                    format!(
                        "{} {}",
                        t("available"),
                        info.latest.as_deref().unwrap_or("")
                    )
                } else {
                    t("upToDate")
                });
            if info.experimental {
                body = body.child(t("experimental"));
            }
            if info.available && !info.notes.is_empty() {
                body = body.child(
                    div()
                        .id("launcher-update-notes")
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .p(px(12.))
                        .rounded(px(9.))
                        .border_1()
                        .border_color(colors.line)
                        .font_family("monospace")
                        .text_size(px(12.5 * self.preferences.scale))
                        .child(info.notes.clone()),
                );
            }
        }
        body = body.child(
            div()
                .text_color(rgb(colors.muted))
                .child(self.i18n.section("native-chrome", "isolated_update")),
        );
        if self.chrome_ui.checking {
            body = body.child(t("checking"));
        }
        if let Some(error) = &self.chrome_ui.update_error {
            body = body.child(div().text_color(rgb(0xf87171)).child(t(error)));
        }
        body = body.child(
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(8.))
                .child(self.chrome_button("update-releases", t("releases"), cx))
                .child(
                    self.chrome_button(
                        "update-check",
                        self.i18n.section("native-chrome", "check"),
                        cx,
                    )
                    .when(self.chrome_ui.checking, |d| d.opacity(0.45)),
                )
                .child(self.chrome_button("update-dismiss", t("close"), cx)),
        );
        self.chrome_modal(t("title"), 560., body.into_any_element(), w, cx)
    }
}
