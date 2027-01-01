//! FeatureReportSection + ReportModal. Context and reviewed payload stay frozen.
use super::*;
use crate::{
    screens::report_dialog as ui,
    widgets::{dialog, input::TextInput},
};
use peligames_desktop::reports::{self, Context as ReportContext, Report, Submission};
pub(super) struct ReportState {
    token: Arc<()>,
    context: ReportContext,
    report: Option<Report>,
    error: Option<String>,
    title: Entity<TextInput>,
    description: Entity<TextInput>,
    discord: Entity<TextInput>,
    review: Option<Submission>,
    busy: bool,
    sending: bool,
    sent: bool,
    post: Option<String>,
    focus: FocusHandle,
    return_focus: FocusHandle,
    material: dialog::Material,
    copied: bool,
}
impl Shell {
    fn rt(&self, key: &str) -> String {
        self.i18n.section("reports", key)
    }
    pub(super) fn feature_report_button(&self, cx: &mut gpui::Context<Self>) -> Stateful<Div> {
        ui::trigger(cx, "details-report", self.rt("reportError"))
            .on_click(cx.listener(|s, _, w, cx| s.open_feature_report(w, cx)))
    }
    pub(super) fn open_feature_report(&mut self, w: &mut Window, cx: &mut gpui::Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        use super::settings_state::OptionsCategory;
        let options_category_label = match self.details_runtime.settings.options_category {
            OptionsCategory::Advanced => "Avançado",
            OptionsCategory::Overlay => "Overlay PeliGames",
            OptionsCategory::Maintenance => "Ajustes",
            _ => "Opções de execução",
        };
        let addon = self.details_runtime.workspace.addon.as_deref();
        let category = match self.tab {
            GameTab::Home
                if self.details_runtime.home_section
                    == super::workspace_home::HomeSection::Options =>
            {
                options_category_label
            }
            GameTab::Options => options_category_label,
            GameTab::Advanced => "Avançado",
            GameTab::Addon if addon == Some("mangohud") => "Monitoramento",
            _ => return,
        };
        let context = ReportContext {
            name: game.info.name.clone(),
            path: game.id().into(),
            category: category.into(),
            launcher: game.info.launcher.clone(),
            proton: self
                .details_runtime
                .metadata
                .as_ref()
                .and_then(|m| m.proton.clone())
                .unwrap_or_default(),
            advanced: serde_json::to_value(&self.details_runtime.settings.draft)
                .unwrap_or_default(),
        };
        let field = |placeholder: String, max, cx: &mut gpui::Context<Self>| {
            cx.new(|cx| {
                let mut input = TextInput::new(placeholder, cx);
                input.set_max_len(Some(max));
                input.compact_font_size = 13.;
                input
            })
        };
        let title = field(self.rt("reportTitleLabel"), 100, cx);
        title.update(cx, |t, cx| {
            t.set_content(format!("{} · {}: ", context.name, context.category), cx)
        });
        let description = field(self.rt("reportDetailsLabel"), 1500, cx);
        let discord = field(self.rt("reportDiscordLabel"), 40, cx);
        let focus = cx.focus_handle();
        let return_focus = w.focused(cx).unwrap_or_else(|| focus.clone());
        w.focus(&focus);
        self.details_runtime.report = Some(ReportState {
            token: Arc::new(()),
            context,
            report: None,
            error: None,
            title,
            description,
            discord,
            review: None,
            busy: true,
            sending: false,
            sent: false,
            post: None,
            focus,
            return_focus,
            material: Default::default(),
            copied: false,
        });
        self.refresh_feature_report(cx);
    }
    fn refresh_feature_report(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(m) = self.details_runtime.report.as_mut() else {
            return;
        };
        if m.sending || m.review.is_some() {
            return;
        }
        m.token = Arc::new(());
        let token = m.token.clone();
        let context = m.context.clone();
        m.busy = true;
        m.error = None;
        m.review = None;
        m.copied = false;
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.export_feature_report(&context) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let Some(m) = s
                    .details_runtime
                    .report
                    .as_mut()
                    .filter(|m| Arc::ptr_eq(&m.token, &token))
                else {
                    return;
                };
                m.busy = false;
                match result {
                    Ok(report) => m.report = Some(report),
                    Err(e) => m.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    fn close_feature_report(&mut self, w: &mut Window, cx: &mut gpui::Context<Self>) {
        if self
            .details_runtime
            .report
            .as_ref()
            .is_some_and(|m| m.sending)
        {
            return;
        }
        if let Some(m) = self.details_runtime.report.take() {
            w.focus(&m.return_focus);
        }
        cx.notify();
    }
    fn submit_feature_report(&mut self, cx: &mut gpui::Context<Self>) {
        let Some(m) = self.details_runtime.report.as_mut() else {
            return;
        };
        if m.busy || m.sent || m.sending {
            return;
        }
        if m.review.is_none() {
            let Some(report) = &m.report else { return };
            match reports::prepare_report_submission(
                m.title.read(cx).content.to_string(),
                m.description.read(cx).content.to_string(),
                m.discord.read(cx).content.to_string(),
                env!("CARGO_PKG_VERSION").into(),
                report.content.clone(),
            ) {
                Ok(review) => {
                    m.review = Some(review);
                    m.error = None;
                }
                Err(e) => m.error = Some(e),
            }
            cx.notify();
            return;
        }
        let submission = m.review.clone().unwrap();
        let token = m.token.clone();
        let host = self.services.clone();
        m.sending = true;
        m.error = None;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.send_reviewed_report(submission) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let Some(m) = s
                    .details_runtime
                    .report
                    .as_mut()
                    .filter(|m| Arc::ptr_eq(&m.token, &token))
                else {
                    return;
                };
                m.sending = false;
                match result {
                    Ok(post) => {
                        m.sent = true;
                        m.post = post;
                    }
                    Err(e) => m.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(crate) fn feature_report_layer(
        &mut self,
        _window: &mut Window,
        cx: &mut gpui::Context<Self>,
    ) -> Option<AnyElement> {
        let m = self.details_runtime.report.as_ref()?;
        let title = format!("{} · {}", self.rt("reportError"), m.context.category);
        let sending = m.sending;
        let review = m.review.is_some();
        let mut body = ui::form(
            self,
            ui::Form {
                title: &m.title,
                description: &m.description,
                discord: &m.discord,
                review: m.review.as_ref(),
                error: m.error.as_deref(),
                busy: m.busy,
                sent: m.sent,
            },
            cx,
        );
        if let Some(report) = &m.report {
            let text = m
                .review
                .as_ref()
                .map_or(&report.content, |review| &review.report)
                .clone();
            let copy = text.clone();
            let copying = dialog::form::action(
                cx,
                "report-copy",
                if m.copied {
                    "interface-check"
                } else {
                    "library-copy"
                },
                self.rt(if m.copied {
                    "reportCopied"
                } else {
                    "reportCopy"
                }),
                false,
                false,
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                if let Some(m) = s.details_runtime.report.as_mut() {
                    m.copied = true;
                }
                cx.notify();
            }));
            let refresh_disabled = m.busy || sending || review;
            let refresh = dialog::form::action(
                cx,
                "report-refresh",
                "repair",
                self.rt("reportRefresh"),
                false,
                refresh_disabled,
            )
            .when(!refresh_disabled, |button| {
                button.on_click(cx.listener(|s, _, _, cx| s.refresh_feature_report(cx)))
            });
            let tools = div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .child(copying)
                .child(refresh);
            body = body.child(ui::preview(
                cx,
                "feature-report-preview",
                report,
                text,
                tools,
            ));
        }
        let label = if sending {
            self.rt("reportSending")
        } else if review {
            self.rt("reportSend")
        } else {
            self.i18n.section("ui-report-modal", "review_submission")
        };
        let send_disabled = m.busy || sending || m.sent || m.report.is_none();
        let primary =
            dialog::form::action(cx, "report-send", "discord", label, true, send_disabled)
                .when(!send_disabled, |b| {
                    b.on_click(cx.listener(|s, _, _, cx| s.submit_feature_report(cx)))
                });
        let mut actions = div().flex().flex_wrap().items_center().gap(px(8.));
        if let Some(folder) = m
            .report
            .as_ref()
            .and_then(|report| report.path.parent())
            .map(|path| path.to_string_lossy().into_owned())
        {
            let host = self.services.clone();
            actions = actions.child(
                dialog::form::action(
                    cx,
                    "report-folder",
                    "folder",
                    self.rt("reportFolder"),
                    false,
                    false,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Err(error) = host.open_game_folder(&folder) {
                        if let Some(m) = s.details_runtime.report.as_mut() {
                            m.error = Some(error);
                        }
                        cx.notify();
                    }
                })),
            );
        }
        actions = actions.child(
            dialog::form::action(
                cx,
                "report-discord",
                "discord",
                self.rt("reportInvite"),
                false,
                false,
            )
            .on_click(|_, _, cx| cx.open_url("https://discord.gg/78XSB9bHst")),
        );

        actions = actions.child(div().flex_1());
        if review && !m.sent {
            actions = actions.child(
                dialog::form::action(
                    cx,
                    "report-edit",
                    "",
                    self.i18n.section("ui-report-modal", "back_to_editing"),
                    false,
                    sending,
                )
                .when(!sending, |b| {
                    b.on_click(cx.listener(|s, _, _, cx| {
                        if let Some(m) = s.details_runtime.report.as_mut() {
                            m.review = None;
                        }
                        cx.notify();
                    }))
                }),
            );
        }
        if let Some(url) = m.post.clone() {
            actions = actions.child(
                dialog::form::action(
                    cx,
                    "report-post",
                    "hub-externallink",
                    self.rt("reportOpenPost"),
                    true,
                    false,
                )
                .on_click(move |_, _, cx| cx.open_url(&url)),
            );
        } else if !m.sent {
            actions = actions.child(primary);
        }
        let top = px(crate::screens::titlebar::height(cx));
        Some(dialog::form::modal(
            cx,
            dialog::form::Frame {
                id: "feature-report-dialog",
                close_id: "report-close",
                icon: "bug",
                top,
                title,
                focus: &m.focus,
                material: &m.material,
                busy: sending,
                scroll_body: true,
            },
            body,
            actions,
            Self::close_feature_report,
        ))
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use super::Report;
    use crate::{
        navigation::{GameTab, Route},
        state::Shell,
    };
    use gpui::{Modifiers, TestAppContext, px, size};
    #[gpui::test]
    fn report_uses_current_tab_freezes_review_and_closes_without_sending(cx: &mut TestAppContext) {
        let (root, host) = super::super::tests::fixture("report-flow");
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            s.route = Route::Game(0);
            cx.notify();
        });
        cx.simulate_resize(size(px(1280.), px(1000.)));
        cx.run_until_parked();
        view.update(cx, |s, cx| {
            s.tab = GameTab::Options;
            cx.notify();
        });
        cx.run_until_parked();
        let button = cx.debug_bounds("details-report").unwrap();
        cx.simulate_click(button.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("feature-report-dialog").is_some());
        view.update(cx, |s, cx| {
            let m = s.details_runtime.report.as_mut().unwrap();
            assert_eq!(m.context.category, "Opções de execução");
            // Controlled snapshot: the UI test never reads personal logs or sends a request.
            m.report = Some(Report {
                path: root.join("logs/reports/fixture.txt"),
                content: "PELIGAMES — RELATÓRIO\nJogo: Fixture\nFPS: 120".into(),
                truncated: false,
            });
            m.busy = false;
            m.title.update(cx, |input, cx| {
                input.set_content("Fixture report".into(), cx)
            });
            s.submit_feature_report(cx);
            let m = s.details_runtime.report.as_mut().unwrap();
            assert!(m.review.is_some());
            assert!(!m.sending);
            let snapshot = m.review.as_ref().unwrap().report.clone();
            m.report.as_mut().unwrap().content = "changed after review".into();
            assert_eq!(m.review.as_ref().unwrap().report, snapshot);
            cx.notify();
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).details_runtime.report.is_none()));
        let _ = std::fs::remove_dir_all(root);
    }
}
