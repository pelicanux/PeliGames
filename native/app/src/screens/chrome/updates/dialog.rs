//! AppUpdateModal.tsx: the offered version, its package and the steps of the update.
use super::{Operation, Updater, speed};
use crate::{
    screens::chrome::Modal,
    state::Shell,
    widgets::{dialog::form, icons::icon_colored, palette, progress_ring::progress_ring},
};
use gpui::{prelude::*, *};
use peligames_desktop::launcher_updates::{Package, Progress, UpdateInfo};

/// Codes with a text of their own; any other failure is one of the connection.
pub(super) const ERRORS: [&str; 15] = [
    "network",
    "rateLimit",
    "invalidRelease",
    "noRelease",
    "upToDate",
    "noPackage",
    "checksumMissing",
    "checksum",
    "apply",
    "download",
    "manualInstall",
    "pkexecFailed",
    "authCancelled",
    "packageInstallFailed",
    "restartFailed",
];

pub(super) struct Button {
    pub(super) id: &'static str,
    label: String,
    primary: bool,
    pub(super) enabled: bool,
}

impl Updater {
    /// While it downloads or installs, the dialog stays open.
    pub(in crate::screens::chrome) fn holds_dialog(&self) -> bool {
        matches!(
            self.operation,
            Operation::Downloading(_) | Operation::Installing
        )
    }
}

impl Shell {
    fn update_text(&self, key: &str) -> String {
        self.i18n.section("launcherUpdate", key)
    }

    pub(in crate::screens) fn update_error_text(&self, error: &str) -> String {
        let (code, detail) = error.split_once('|').unwrap_or((error, ""));
        let known = ERRORS.iter().find(|known| **known == code);
        let message = self.update_text(known.unwrap_or(&"network"));
        if detail.is_empty() {
            message
        } else {
            format!("{message}\n{detail}")
        }
    }

    pub(in crate::screens::chrome) fn open_update_dialog(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chrome_ui.popup = None;
        self.chrome_ui.modal = Some(Modal::Update);
        w.focus(&self.chrome_focus("chrome-close", cx));
        self.launcher_updates.update(cx, |updater, cx| {
            if updater.info.is_none() {
                updater.check(false, cx);
            }
        });
    }

    /// Whether the dialog may close. The next opening starts at the first step.
    pub(in crate::screens::chrome) fn leave_update_dialog(&self, cx: &mut Context<Self>) -> bool {
        self.launcher_updates.update(cx, |updater, _| {
            let leaves = !updater.holds_dialog();
            if leaves {
                updater.confirming = false;
            }
            leaves
        })
    }

    /// Escape goes back from the confirmation before it closes the dialog.
    pub(in crate::screens::chrome) fn leave_update_confirmation(
        &self,
        cx: &mut Context<Self>,
    ) -> bool {
        self.chrome_ui.modal == Some(Modal::Update)
            && self.launcher_updates.update(cx, |updater, cx| {
                cx.notify();
                std::mem::take(&mut updater.confirming)
            })
    }

    pub(in crate::screens::chrome) fn update_action(
        &mut self,
        id: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.launcher_updates.update(cx, |updater, cx| match id {
            "update-check" => updater.check(true, cx),
            "update-download" => updater.download(cx),
            "update-cancel" => updater.cancel_download(),
            "update-restart" => updater.confirming = updater.downloaded.is_some(),
            "update-later" => updater.confirming = false,
            "update-install" => updater.install(cx),
            "update-show" => {
                if let Some(package) = &updater.downloaded {
                    cx.reveal_path(&package.path);
                }
            }
            _ => {}
        });
        // The pressed button may be gone in the next step.
        w.focus(&self.chrome_focus("chrome-close", cx));
    }

    pub(in crate::screens::chrome) fn chrome_update(
        &self,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let updater = self.launcher_updates.read(cx);
        let title = self.update_text(if updater.confirming {
            "confirmTitle"
        } else {
            "title"
        });
        let body = if updater.confirming {
            self.update_body().child(self.update_text(
                if updater.info.as_ref().is_some_and(|info| info.appimage) {
                    "confirmAppImage"
                } else {
                    "confirmPackage"
                },
            ))
        } else {
            self.update_steps(updater, cx)
        };
        let buttons = self.update_buttons(updater);
        let line = palette(cx).line;
        let actions = buttons
            .into_iter()
            .map(|button| self.update_button(button, cx))
            .collect::<Vec<_>>();
        let content = div().min_h_0().flex().flex_col().child(body).child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(8.))
                .px(px(20.))
                .py(px(12.))
                .border_t_1()
                .border_color(line)
                .children(actions),
        );
        self.chrome_modal(title, 560., content.into_any_element(), w, cx)
    }

    fn update_body(&self) -> Stateful<Div> {
        div()
            .id("launcher-update-dialog")
            .debug_selector(|| "launcher-update-dialog".into())
            .p(px(24.))
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.))
            .text_size(px(14. * self.preferences.scale))
    }

    fn update_steps(&self, updater: &Updater, cx: &App) -> Stateful<Div> {
        let colors = palette(cx);
        let muted = |text: String| {
            div()
                .text_size(px(13.6 * self.preferences.scale))
                .text_color(rgb(colors.muted))
                .child(text)
        };
        let mut body = self.update_body().child(muted(format!(
            "{} v{}",
            self.update_text("current"),
            peligames_desktop::launcher_updates::version()
        )));
        if let Some(info) = &updater.info {
            body = body.child(match (&info.latest, info.available) {
                (None, _) => self.update_text("noRelease"),
                (Some(latest), true) => format!("{} {latest}", self.update_text("available")),
                (Some(_), false) => self.update_text("upToDate"),
            });
            if info.available {
                body = body
                    .children(
                        info.experimental
                            .then(|| muted(self.update_text("experimental"))),
                    )
                    .children((!info.notes.is_empty()).then(|| self.update_notes(info, cx)));
                body = match info.package() {
                    Some(package) => body.child(self.update_package(info, package, cx)),
                    None => body.child(self.update_text("noPackage")),
                };
                if info.package().is_some() && !info.installs_itself() {
                    body = body.child(muted(self.update_text("manualInstall")));
                }
            }
        }
        match updater.operation {
            Operation::Checking => body = body.child(self.update_text("checking")),
            Operation::Installing => body = body.child(self.update_text("applying")),
            Operation::Downloading(progress) => {
                body = body.child(self.update_progress(progress, cx));
            }
            Operation::Idle => {}
        }
        if updater.downloaded.is_some() && updater.operation == Operation::Idle {
            body = body.child(self.update_text("ready"));
        }
        body.children(updater.error.as_ref().map(|error| {
            div()
                .debug_selector(|| "launcher-update-error".into())
                .text_color(rgb(0xf87171))
                .child(self.update_error_text(error))
        }))
    }

    fn update_notes(&self, info: &UpdateInfo, cx: &App) -> impl IntoElement {
        div()
            .id("launcher-update-notes")
            .flex_shrink_0()
            .max_h(px(240.))
            .overflow_y_scroll()
            .p(px(12.))
            .rounded(px(9.))
            .border_1()
            .border_color(palette(cx).line)
            .font_family("monospace")
            .text_size(px(12.5 * self.preferences.scale))
            .child(info.notes.clone())
    }

    fn update_package(&self, info: &UpdateInfo, package: &Package, cx: &App) -> impl IntoElement {
        let colors = palette(cx);
        let accent = Hsla::from(rgb(colors.accent));
        let scale = self.preferences.scale;
        let format = info.format.trim_start_matches('.').to_uppercase();
        div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(13.6 * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.update_text("automaticPackage")),
            )
            .child(
                div()
                    .debug_selector(|| "launcher-update-package".into())
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .p(px(14.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.card)
                    .child(
                        div()
                            .flex_shrink_0()
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(accent.opacity(0.25))
                            .bg(accent.opacity(0.12))
                            .text_color(accent)
                            .text_size(px(11.2 * scale))
                            .font_weight(FontWeight::BOLD)
                            .child(format),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.6 * scale))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(package.name.clone()),
                            )
                            .child(
                                div()
                                    .mt(px(4.))
                                    .text_size(px(11.3 * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(format!("{:.1} MB", package.size as f64 / 1048576.)),
                            ),
                    )
                    .child(
                        icon_colored("check", rgb(0x24deb0))
                            .size(px(16.))
                            .flex_shrink_0(),
                    ),
            )
    }

    fn update_progress(&self, progress: Progress, cx: &App) -> impl IntoElement {
        let colors = palette(cx);
        let scale = self.preferences.scale;
        div()
            .debug_selector(|| "launcher-update-progress".into())
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .relative()
                    .size(px(56.))
                    .flex_shrink_0()
                    .child(progress_ring(progress.percent, 56., rgb(colors.text)))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.8 * scale))
                            .child(format!("{}%", progress.percent)),
                    ),
            )
            .child(
                div().child(self.update_text("downloading")).child(
                    div()
                        .mt(px(5.))
                        .text_size(px(11.7 * scale))
                        .text_color(rgb(colors.muted))
                        .child(speed(progress.bytes_per_second, &self.preferences.language)),
                ),
            )
    }

    pub(super) fn update_buttons(&self, updater: &Updater) -> Vec<Button> {
        let idle = updater.operation == Operation::Idle;
        let button = |id, label, primary, enabled| Button {
            id,
            label,
            primary,
            enabled,
        };
        let text = |key| self.update_text(key);
        let chrome = |key| self.i18n.section("native-chrome", key);
        if updater.confirming {
            return vec![
                button("update-later", text("later"), false, true),
                button("update-install", text("installNow"), true, true),
            ];
        }
        let free = !updater.holds_dialog();
        let mut buttons = vec![button("update-releases", text("releases"), false, free)];
        if updater.downloading().is_some() {
            buttons.push(button("update-dismiss", text("close"), false, false));
            buttons.push(button(
                "update-cancel",
                chrome("cancel_download"),
                false,
                true,
            ));
            return buttons;
        }
        if updater.downloaded.is_none() {
            buttons.push(button("update-check", chrome("check"), false, idle));
        }
        buttons.push(button("update-dismiss", text("close"), false, free));
        let Some(info) = updater.offer().filter(|info| info.package().is_some()) else {
            return buttons;
        };
        match (updater.downloaded.is_some(), info.installs_itself()) {
            (false, _) => {
                buttons.push(button(
                    "update-download",
                    text("downloadButton"),
                    true,
                    idle,
                ));
            }
            (true, true) => {
                buttons.push(button("update-show", text("showFile"), false, idle));
                buttons.push(button("update-restart", text("restart"), true, idle));
            }
            (true, false) => buttons.push(button("update-show", text("showFile"), true, idle)),
        }
        buttons
    }

    fn update_button(&self, button: Button, cx: &mut Context<Self>) -> AnyElement {
        if !button.enabled {
            return form::action(cx, button.id, "", button.label, button.primary, true)
                .h(px(34.))
                .into_any_element();
        }
        let accent = Hsla::from(rgb(palette(cx).accent));
        self.chrome_control(button.id, button.label, cx)
            .map(|control| {
                if button.primary {
                    control
                        .bg(accent.opacity(0.20))
                        .border_color(accent.opacity(0.55))
                        .hover(move |d| d.bg(accent.opacity(0.30)))
                } else {
                    let card = palette(cx).card;
                    control.hover(move |d| d.bg(card))
                }
            })
            .into_any_element()
    }
}
