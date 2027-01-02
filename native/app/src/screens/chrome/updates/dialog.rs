//! AppUpdateModal.tsx: the offered version, its package and the steps of the update.
use super::{Operation, Updater, notes, speed};
use crate::{
    screens::chrome::Modal,
    state::Shell,
    widgets::{
        brand,
        dialog::form,
        icons::icon_colored,
        palette,
        progress_button::progress_button,
        progress_outline::Progress as Line,
        scrollbar::vertical_scrollbar,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::launcher_updates::{Progress, UpdateInfo};
use std::time::Instant;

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
        let buttons = self.update_buttons(updater);
        let confirming = updater.confirming;
        let appimage = updater.info.as_ref().is_some_and(|info| info.appimage);
        let title = self.update_text(if confirming { "confirmTitle" } else { "title" });
        let body = if confirming {
            let text = if appimage { "confirmAppImage" } else { "confirmPackage" };
            self.update_body().child(self.update_text(text))
        } else {
            self.update_steps(w, cx)
        };
        let line = palette(cx).line;
        let mut actions = buttons
            .into_iter()
            .map(|button| self.update_button(button, cx))
            .collect::<Vec<_>>();
        let releases = actions.remove(0);
        let content = div().min_h_0().flex().flex_col().child(body).child(
            div()
                .flex_shrink_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .px(px(20.))
                .py(px(12.))
                .border_t_1()
                .border_color(line)
                .child(releases)
                .child(div().flex_1())
                .children(actions),
        );
        self.chrome_modal(title, 620., content.into_any_element(), w, cx)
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

    fn update_steps(&self, w: &Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let scrollbar = self.update_notes_scrollbar(cx);
        let cx = &*cx;
        let updater = self.launcher_updates.read(cx);
        let colors = palette(cx);
        let muted = |text: String| {
            div()
                .text_size(px(13. * self.preferences.scale))
                .text_color(rgb(colors.muted))
                .child(text)
        };
        let mut body = self.update_body().child(self.update_versions(updater, cx));
        if let Some(info) = updater.offer() {
            let experimental = info.experimental.then(|| muted(self.update_text("experimental")));
            let notes = (!info.notes.is_empty())
                .then(|| self.update_notes(updater, scrollbar, w, cx));
            let manual = (info.package().is_some() && !info.installs_itself())
                .then(|| muted(self.update_text("manualInstall")));
            body = body.children(experimental).children(notes).children(manual);
        }
        if updater.operation == Operation::Installing {
            body = body.child(self.update_text("applying"));
        }
        if updater.downloaded.is_some() && updater.operation == Operation::Idle {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon_colored("check", rgb(0x24deb0)).size(px(16.)).flex_shrink_0())
                    .child(self.update_text("ready")),
            );
        }
        body.children(updater.error.as_ref().map(|error| {
            div()
                .debug_selector(|| "launcher-update-error".into())
                .text_color(rgb(if colors.light { 0xb42318 } else { 0xf87171 }))
                .child(self.update_error_text(error))
        }))
    }

    /// The package that would be downloaded and its size.
    fn update_package(&self, info: &UpdateInfo) -> String {
        let Some(package) = info.package() else {
            return self.update_text("noPackage");
        };
        let format = if info.appimage {
            "AppImage".into()
        } else {
            info.format.trim_start_matches('.').to_uppercase()
        };
        let portuguese = self.preferences.language.starts_with("pt");
        format!("{format} · {}", crate::widgets::transfer::size(package.size, portuguese))
    }

    /// How the version in use compares with the published ones, in one sentence.
    pub(in crate::screens) fn update_standing(&self, updater: &Updater) -> String {
        if updater.checking() {
            return self.update_text("checking");
        }
        if let Some(latest) = updater.offer().and_then(|info| info.latest.as_ref()) {
            return self.update_text("canUpdate").replace("{{version}}", latest);
        }
        self.update_text(match &updater.info {
            Some(UpdateInfo { latest: None, .. }) => "noRelease",
            Some(_) => "upToDate",
            None if updater.check_failed => "network",
            None => "neverChecked",
        })
    }

    /// The version in use, the one that takes its place and what would be downloaded.
    fn update_versions(&self, updater: &Updater, cx: &App) -> Div {
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let installed = format!("v{}", peligames_desktop::launcher_updates::version());
        let offered = updater.offer().and_then(|info| info.latest.clone());
        let detail = match updater.offer() {
            Some(info) if !updater.checking() => self.update_package(info),
            _ => self.update_standing(updater),
        };
        let versions = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(px(21. * scale))
            .font_weight(FontWeight::BOLD)
            .child(
                div()
                    .when(offered.is_some(), |d| d.text_color(rgb(colors.muted)))
                    .child(installed),
            )
            .when_some(offered, |d, offered| {
                d.child(icon_colored("hub-right", rgb(colors.muted)).size(px(16.)))
                    .child(div().text_color(rgb(colors.accent)).child(offered))
            });
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(16.))
            .child(brand::logo(52.).flex_shrink_0())
            .child(
                div().flex_1().min_w_0().child(versions).child(
                    div()
                        .debug_selector(|| "launcher-update-package".into())
                        .mt(px(3.))
                        .text_size(px(13. * scale))
                        .text_color(rgb(colors.muted))
                        .child(detail),
                ),
            )
    }

    fn update_notes_scrollbar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let scroll = self.launcher_updates.read(cx).notes_scroll.clone();
        let held = scroll.clone();
        vertical_scrollbar(
            "launcher-update-notes-scroll",
            &scroll,
            5.,
            |_, _, _| {},
            move |_, y, _| held.clone().start_thumb_drag(y),
            self.preferences.reduce_motion,
            cx,
        )
    }

    fn update_notes(
        &self,
        updater: &Updater,
        scrollbar: Option<AnyElement>,
        w: &Window,
        cx: &App,
    ) -> impl IntoElement {
        let colors = palette(cx);
        let height = (f32::from(w.viewport_size().height) - 400.).clamp(140., 380.);
        let notes = updater.offer().map_or("", |info| &info.notes);
        div()
            .relative()
            .flex_shrink_0()
            .rounded(px(14.))
            .border_1()
            .border_color(colors.line)
            .bg(colors.card)
            .child(
                div()
                    .id("launcher-update-notes")
                    .debug_selector(|| "launcher-update-notes".into())
                    .max_h(px(height))
                    .overflow_y_scroll()
                    .track_scroll(&updater.notes_scroll.scroll)
                    .py(px(14.))
                    .pl(px(16.))
                    .pr(px(22.))
                    .child(notes::view(notes, self.preferences.scale, cx)),
            )
            .children(scrollbar)
    }

    /// The download in the button that started it. Under the pointer, it offers to stop.
    fn update_progress(&self, progress: Progress, cx: &mut Context<Self>) -> AnyElement {
        let updater = self.launcher_updates.read(cx);
        let label = if updater.cancelled() {
            self.update_text("cancelling")
        } else if updater.stopping {
            self.i18n.section("native-chrome", "cancel_download")
        } else {
            let speed = speed(progress.bytes_per_second, &self.preferences.language);
            format!("{}% · {speed}", progress.percent)
        };
        let to = progress.percent as f32 / 100.;
        let line = Line::Known { from: to, to, since: Instant::now() };
        let still = self.preferences.reduce_motion || palette(cx).performance;
        let button = progress_button(cx, "update-cancel", label, line, still)
            .cursor_pointer()
            .on_hover(cx.listener(|s, over: &bool, _, cx| {
                s.launcher_updates.update(cx, |updater, cx| {
                    updater.stopping = *over;
                    cx.notify();
                });
            }));
        div()
            .debug_selector(|| "launcher-update-progress".into())
            .child(self.chrome_acts(button, "update-cancel", cx))
            .into_any_element()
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
        if updater.offer().is_none() {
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
        if let Some(progress) = self.launcher_updates.read(cx).downloading()
            && button.id == "update-cancel"
        {
            return self.update_progress(progress, cx);
        }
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
