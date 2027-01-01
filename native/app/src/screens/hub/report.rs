//! Add-on Hub report modal: reuses the Discord report bridge and PeliGames GitHub issues.
use super::*;
use crate::{
    screens::report_dialog as ui,
    widgets::{dialog, input::TextInput},
};
use peligames_desktop::reports::{self, Report, Submission};
use std::sync::Arc;

pub(crate) struct Mounted {
    pub token: Arc<()>,
    pub addon_id: String,
    pub addon_label: String,
    pub report: Option<Report>,
    pub error: Option<String>,
    pub title: Entity<TextInput>,
    pub description: Entity<TextInput>,
    pub discord: Entity<TextInput>,
    pub review: Option<Submission>,
    pub busy: bool,
    pub sending: bool,
    pub sent: bool,
    pub post: Option<String>,
    pub focus: FocusHandle,
    pub material: dialog::Material,
    pub copied: bool,
}

impl Shell {
    fn hrt(&self, key: &str) -> String {
        self.i18n.section("reports", key)
    }

    pub(super) fn open_hub_report(&mut self, addon_id: String, cx: &mut Context<Self>) {
        let entry = self
            .hub
            .overview
            .as_ref()
            .and_then(|o| o.entries().into_iter().find(|e| e.manifest.id == addon_id));
        let addon_label = entry
            .as_ref()
            .map(|e| format!("{} · v{}", e.manifest.name, e.manifest.version))
            .unwrap_or_else(|| self.ht("store"));
        let prefix = entry
            .as_ref()
            .map(|e| format!("Add-on · {}: ", e.manifest.name))
            .unwrap_or_else(|| "Add-on Hub: ".into());
        let field = |placeholder: String, max, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut input = TextInput::new(placeholder, cx);
                input.set_max_len(Some(max));
                input.compact_font_size = 13.;
                input
            })
        };
        let title = field(self.hrt("reportTitleLabel"), 100, cx);
        title.update(cx, |t, cx| t.set_content(prefix, cx));
        let description = field(self.hrt("reportDetailsLabel"), 1500, cx);
        let discord = field(self.hrt("reportDiscordLabel"), 40, cx);
        let focus = cx.focus_handle();
        self.hub.report = Some(Mounted {
            token: Arc::new(()),
            addon_id,
            addon_label,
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
            material: Default::default(),
            copied: false,
        });
        self.refresh_hub_report(cx);
    }

    pub(super) fn refresh_hub_report(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.hub.report.as_mut() else {
            return;
        };
        if m.sending || m.review.is_some() {
            return;
        }
        m.token = Arc::new(());
        let token = m.token.clone();
        let addon_id = m.addon_id.clone();
        m.busy = true;
        m.error = None;
        m.review = None;
        m.copied = false;
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.export_addon_report(&addon_id) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let Some(m) = s
                    .hub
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

    pub(super) fn close_hub_report(&mut self, cx: &mut Context<Self>) {
        if self.hub.report.as_ref().is_some_and(|m| m.sending) {
            return;
        }
        self.hub.report = None;
        cx.notify();
    }

    pub(super) fn submit_hub_report(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.hub.report.as_mut() else {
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
                    .hub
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

    pub(super) fn open_hub_report_github(&mut self, cx: &mut Context<Self>) {
        let Some(m) = self.hub.report.as_ref() else {
            return;
        };
        let title = m
            .review
            .as_ref()
            .map(|r| r.title.clone())
            .unwrap_or_else(|| m.title.read(cx).content.to_string());
        let details = m
            .review
            .as_ref()
            .map(|r| r.description.clone())
            .unwrap_or_else(|| m.description.read(cx).content.to_string());
        let snapshot = m
            .review
            .as_ref()
            .map(|r| r.report.clone())
            .or_else(|| m.report.as_ref().map(|r| r.content.clone()))
            .unwrap_or_default();
        let clipped: String = snapshot.chars().take(3500).collect();
        let body = format!(
            "### Descrição\n{}\n\n### Diagnóstico técnico\n```text\n{}\n```",
            if details.trim().is_empty() {
                "(preencha aqui)"
            } else {
                details.trim()
            },
            clipped.trim()
        );
        let url = format!(
            "https://github.com/pelicanux/PeliGames/issues/new?title={}&body={}",
            percent_encode(title.trim()),
            percent_encode(&body),
        );
        cx.open_url(&url);
    }

    pub(crate) fn hub_report_layer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.route != crate::navigation::Route::AddonHub {
            return None;
        }
        let m = self.hub.report.as_ref()?;
        let title = format!("{} · {}", self.ht("report"), m.addon_label);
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
                "hub-report-copy",
                if m.copied {
                    "interface-check"
                } else {
                    "library-copy"
                },
                self.hrt(if m.copied {
                    "reportCopied"
                } else {
                    "reportCopy"
                }),
                false,
                false,
            )
            .on_click(cx.listener(move |s, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                if let Some(m) = s.hub.report.as_mut() {
                    m.copied = true;
                }
                cx.notify();
            }));
            let refresh_disabled = m.busy || sending || review;
            let refresh = dialog::form::action(
                cx,
                "hub-report-refresh",
                "repair",
                self.hrt("reportRefresh"),
                false,
                refresh_disabled,
            )
            .when(!refresh_disabled, |button| {
                button.on_click(cx.listener(|s, _, _, cx| s.refresh_hub_report(cx)))
            });
            let tools = div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .child(copying)
                .child(refresh);
            body = body.child(ui::preview(cx, "hub-report-preview", report, text, tools));
        }
        let label = if sending {
            self.hrt("reportSending")
        } else if review {
            self.hrt("reportSend")
        } else {
            self.i18n.section("ui-report-modal", "review_submission")
        };
        let send_disabled = m.busy || sending || m.sent || m.report.is_none();
        let primary =
            dialog::form::action(cx, "hub-report-send", "discord", label, true, send_disabled)
                .when(!send_disabled, |b| {
                    b.on_click(cx.listener(|s, _, _, cx| s.submit_hub_report(cx)))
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
                    "hub-report-folder",
                    "folder",
                    self.hrt("reportFolder"),
                    false,
                    false,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    if let Err(error) = host.open_game_folder(&folder) {
                        if let Some(m) = s.hub.report.as_mut() {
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
                "hub-report-discord",
                "discord",
                self.hrt("reportInvite"),
                false,
                false,
            )
            .on_click(|_, _, cx| cx.open_url("https://discord.gg/78XSB9bHst")),
        );

        actions = actions.child(
            dialog::form::action(
                cx,
                "hub-report-github-open",
                "hub-externallink",
                self.ht("report_github"),
                false,
                sending,
            )
            .when(!sending, |b| {
                b.on_click(cx.listener(|s, _, _, cx| s.open_hub_report_github(cx)))
            }),
        );

        actions = actions.child(div().flex_1());
        if review && !m.sent {
            actions = actions.child(
                dialog::form::action(
                    cx,
                    "hub-report-edit",
                    "",
                    self.i18n.section("ui-report-modal", "back_to_editing"),
                    false,
                    sending,
                )
                .when(!sending, |b| {
                    b.on_click(cx.listener(|s, _, _, cx| {
                        if let Some(m) = s.hub.report.as_mut() {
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
                    "hub-report-post",
                    "hub-externallink",
                    self.hrt("reportOpenPost"),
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
                id: "hub-report-dialog",
                close_id: "hub-report-close",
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
            |shell, _, cx| shell.close_hub_report(cx),
        ))
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
