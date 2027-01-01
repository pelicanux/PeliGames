//! Requests from other programs: focus the launcher, show a game or pass a link to an add-on.
use crate::{
    state::Shell,
    widgets::{
        dialog::{Material, form},
        palette, typography,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    addons::LinkFailure,
    launch_request, maintenance,
    startup::{LaunchReport, Notes, OpenRequest, OpenRequests},
};
use std::{path::PathBuf, time::Duration};

/// A reset is confirmed only after the launcher stays open for this long.
const PROFILE_CHECK: Duration = Duration::from_secs(10);

#[derive(Default)]
pub(crate) struct State {
    report: Option<ReportDialog>,
    /// Waits for the library scan; a newer request replaces it.
    showing: Option<Task<()>>,
    receiving: Option<Task<()>>,
}

struct ReportDialog {
    report: LaunchReport,
    focus: FocusHandle,
    material: Material,
}

impl Shell {
    fn startup_text(&self, key: &str) -> String {
        self.i18n.section("native-startup", key)
    }

    pub(crate) fn serve_open_requests(
        &mut self,
        mut requests: OpenRequests,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let handle = window.window_handle();
        self.open_requests.receiving = Some(cx.spawn(async move |this, cx| {
            while let Some(request) = requests.next().await {
                let answered = handle.update(cx, |_, window, cx| {
                    cx.activate(true);
                    window.activate_window();
                    this.update(cx, |shell, cx| shell.answer_open_request(request, window, cx))
                });
                if !matches!(answered, Ok(Ok(()))) {
                    break;
                }
            }
        }));
    }

    pub(crate) fn answer_open_request(
        &mut self,
        request: OpenRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            OpenRequest::FullScreen => self.enter_full_screen(window, cx),
            request => self.handle_open_request(request, cx),
        }
    }

    pub(crate) fn handle_open_request(&mut self, request: OpenRequest, cx: &mut Context<Self>) {
        match request {
            // The whole screen belongs to the window.
            OpenRequest::Focus | OpenRequest::FullScreen => {}
            OpenRequest::ShowGame(id) => self.show_requested_game(id, cx),
            OpenRequest::AddonLink { addon_id, link } => self.pass_addon_link(addon_id, link, cx),
            OpenRequest::Unsupported(value) => {
                let message = self
                    .startup_text("unsupported_request")
                    .replace("{value}", &value);
                self.push_notice("error", None, message, None, cx);
            }
        }
    }

    fn show_requested_game(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.library_runtime.loaded {
            self.library_runtime.loaded = true;
            self.rescan_library(cx);
        }
        self.open_requests.showing = Some(cx.spawn(async move |this, cx| {
            let mut told = false;
            loop {
                let done = this.update(cx, |shell, cx| {
                    // Positions change while the library is scanned.
                    if shell.library_scanning || shell.launch_teleport.is_some() {
                        return false;
                    }
                    // The page in use is not taken away; the game opens as soon as it is left.
                    if shell.navigation_blocked(cx)
                        || shell.installation_holds_page(cx)
                        || shell.appimage.read(cx).busy()
                    {
                        if !std::mem::replace(&mut told, true) {
                            let message = shell.startup_text("game_waiting");
                            shell.push_notice("info", None, message, None, cx);
                        }
                        return false;
                    }
                    shell.show_game(&id, cx);
                    true
                });
                if done.unwrap_or(true) {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
            }
        }));
    }

    fn show_game(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(index) = launch_request::requested_game(&self.games, id) else {
            let message = self.startup_text("game_not_found");
            self.push_notice("error", None, message, None, cx);
            return;
        };
        self.welcome.update(cx, |tour, cx| tour.dismiss(cx));
        if !self.showing_details_of(index) {
            self.library_open(index, cx);
        }
    }

    fn pass_addon_link(&mut self, addon_id: String, link: String, cx: &mut Context<Self>) {
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let addon = addon_id.clone();
            let result = cx
                .background_executor()
                .spawn(async move { services.open_addon_link(&addon_id, &link) })
                .await;
            if let Err(failure) = result {
                let text = match failure {
                    LinkFailure::NotReceived => "link_not_delivered",
                    LinkFailure::Refused => "link_refused",
                    LinkFailure::Unanswered => "link_unanswered",
                };
                let _ = this.update(cx, |shell, cx| {
                    let message = shell
                        .startup_text(text)
                        .replace("{addon}", &addon);
                    shell.push_notice("error", Some(&addon), message, None, cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn show_startup_notes(
        &mut self,
        notes: Notes,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(report) = notes.report {
            let focus = cx.focus_handle();
            window.focus(&focus);
            self.open_requests.report = Some(ReportDialog {
                report,
                focus,
                material: Material::default(),
            });
        }
        if let Some(error) = notes.cleanup_error {
            self.notify_reset_cleanup(error, cx);
        }
        if notes.confirm_profile {
            let root = self.services.root().to_path_buf();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PROFILE_CHECK).await;
                let result = cx
                    .background_executor()
                    .spawn(async move { maintenance::confirm_new_profile(&root) })
                    .await;
                let _ = this.update(cx, |shell, cx| match result {
                    Ok(kept) => shell.notify_kept_files(&kept, cx),
                    Err(error) => shell.notify_reset_cleanup(error, cx),
                });
            })
            .detach();
        }
    }

    fn notify_kept_files(&mut self, kept: &[PathBuf], cx: &mut Context<Self>) {
        for path in kept {
            let message = self
                .startup_text("previous_files_kept")
                .replace("{path}", &path.to_string_lossy());
            self.push_notice("info", None, message, None, cx);
        }
    }

    fn notify_reset_cleanup(&mut self, error: String, cx: &mut Context<Self>) {
        let source = self
            .i18n
            .section("ui-reset-startup-gate", "reset_cleanup");
        self.push_notice("error", Some(&source), error, None, cx);
    }

    fn close_launch_report(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.open_requests.report = None;
        cx.notify();
    }

    pub(crate) fn launch_report_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let dialog = self.open_requests.report.as_ref()?;
        let colors = palette(cx);
        let text = |key: &str| self.i18n.section("pelinstall", key);
        let body = div()
            .font_family(typography::BODY)
            .flex()
            .flex_col()
            .gap(px(12.))
            .line_height(relative(1.5))
            .child(text("the_executable_did_not_start_correctly_open_peligames_to"))
            .child(
                div()
                    .text_color(rgb(0xff6b7a))
                    .child(dialog.report.error.clone()),
            )
            .children(dialog.report.log.as_ref().map(|log| {
                div()
                    .text_color(rgb(colors.muted))
                    .child(format!("Log: {log}"))
            }));
        let actions = div().flex().justify_end().child(
            form::action(cx, "launch-report-dismiss", "", text("close"), true, false)
                .focusable()
                .tab_index(0)
                .on_click(cx.listener(|shell, _, window, cx| shell.close_launch_report(window, cx))),
        );
        let top = px(crate::screens::titlebar::height(cx));
        Some(form::modal_with_width(
            cx,
            form::Frame {
                id: "launch-report-dialog",
                close_id: "launch-report-close",
                icon: "menu-gamepad",
                top,
                title: self.startup_text("could_not_run"),
                focus: &dialog.focus,
                material: &dialog.material,
                busy: false,
                scroll_body: true,
            },
            body,
            actions,
            |shell, window, cx| shell.close_launch_report(window, cx),
            px(560.),
        ))
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests;
