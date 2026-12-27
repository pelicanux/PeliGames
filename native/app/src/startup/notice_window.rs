//! Small window shown when the launcher or a game shortcut could not open.
use crate::{
    i18n::Translations,
    widgets::{dialog::form, icons, palette, typography},
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    maintenance,
    preferences::Preferences,
    startup::{self, Blocked, OpenRequests, Reason},
};
use std::{path::Path, time::Duration};

pub(super) const SIZE: Size<Pixels> = size(px(600.), px(490.));

const NEW_PROFILE: &str = "startup-new-profile";

pub(super) struct NoticeWindow {
    reason: Reason,
    /// Copies an interrupted reset keeps, and why the new profile cannot be opened, if so.
    copies: Vec<String>,
    refusal: Option<String>,
    /// Kept while this window stands for the launcher: later launches bring it forward, and
    /// what they asked for waits for the launcher.
    requests: Option<OpenRequests>,
    error: Option<String>,
    busy: bool,
    i18n: Translations,
    scale: f32,
    focus: FocusHandle,
    _requests_task: Task<()>,
}

/// Texts and main action of one reason.
struct Content {
    card: Option<(&'static str, String, Option<String>)>,
    title: String,
    hints: Vec<String>,
    error: String,
    log: Option<String>,
    secondary: (&'static str, String),
    primary: (&'static str, String),
}

impl NoticeWindow {
    pub fn new(
        blocked: Blocked,
        preferences: &Preferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let mut notice = Self {
            reason: blocked.reason,
            copies: Vec::new(),
            refusal: None,
            requests: blocked.requests,
            error: None,
            busy: false,
            i18n: Translations::new(&preferences.language),
            scale: preferences.scale,
            focus,
            _requests_task: Self::follow_requests(window, cx),
        };
        notice.inspect_reset();
        notice
    }

    /// A refused action may have moved files, so this follows each of them.
    fn inspect_reset(&mut self) {
        if let Reason::Reset { root, .. } = &self.reason {
            self.copies = maintenance::reset_copies(root)
                .into_iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect();
            self.refusal = maintenance::new_profile_refusal(root);
        }
    }

    fn follow_requests(window: &Window, cx: &mut Context<Self>) -> Task<()> {
        let handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let Ok(received) = this.update(cx, |notice, _| {
                    notice
                        .requests
                        .as_mut()
                        .is_some_and(|requests| requests.received())
                }) else {
                    return;
                };
                if received {
                    let _ = handle.update(cx, |_, window, cx| {
                        cx.activate(true);
                        window.activate_window();
                    });
                }
            }
        })
    }

    fn content(&self) -> Content {
        let text = |key: &str| self.i18n.section("pelinstall", key);
        let reset = |key: &str| self.i18n.section("ui-reset-startup-gate", key);
        let close = || ("startup-close", text("close"));
        let or_busy = |label: String| {
            if self.busy { text("please_wait") } else { label }
        };
        match &self.reason {
            Reason::Shortcut(report) => Content {
                card: Some((
                    "menu-gamepad",
                    Path::new(&report.entry)
                        .file_name()
                        .map_or_else(|| text("executable"), |n| n.to_string_lossy().into_owned()),
                    Some(report.entry.clone()),
                )),
                title: text("the_game_did_not_start"),
                hints: vec![text(
                    "the_executable_did_not_start_correctly_open_peligames_to",
                )],
                error: report.error.clone(),
                log: report.log.clone(),
                secondary: close(),
                primary: ("startup-open-launcher", text("open_in_peligames")),
            },
            Reason::Storage { root, error } => Content {
                card: Some((
                    "details-folder",
                    text("file_organization"),
                    Some(root.to_string_lossy().into_owned()),
                )),
                title: text("your_files_were_not_reorganized_yet"),
                hints: vec![
                    text("this_version_keeps_its_settings_in_new_folders_nothing"),
                    text("close_older_peligames_versions_and_the_games_it_opened"),
                ],
                error: error.clone(),
                log: None,
                secondary: close(),
                primary: ("startup-retry", or_busy(text("try_again"))),
            },
            Reason::Reset { error, .. } => Content {
                card: None,
                title: reset("recover_reset"),
                hints: vec![
                    reset("a_previous_maintenance_operation_was_interrupted_previous_files_were_preserved_you_can_r"),
                    reset("restoring_restarts_the_app_and_preserves_the_new_configuration_until_recovery_is_validat"),
                ],
                error: error.clone(),
                log: None,
                secondary: (NEW_PROFILE, reset("try_new_configuration")),
                primary: ("startup-restore", or_busy(reset("restore_and_restart"))),
            },
            Reason::Unavailable(error) => Content {
                card: None,
                title: self.i18n.section("native-startup", "could_not_open"),
                hints: Vec::new(),
                error: error.clone(),
                log: None,
                secondary: close(),
                primary: ("startup-restart", or_busy(text("try_again"))),
            },
        }
    }

    fn act(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        match (id, self.reason.clone()) {
            ("startup-close", _) => window.remove_window(),
            ("startup-open-launcher", Reason::Shortcut(report)) => {
                match startup::show_in_launcher(&report.entry) {
                    Ok(()) => window.remove_window(),
                    Err(error) => self.fail(error, cx),
                }
            }
            ("startup-retry", _) => self.then_restart(startup::retry_storage, cx),
            ("startup-restart", _) => self.then_restart(|| Ok(()), cx),
            ("startup-restore", Reason::Reset { root, .. }) => {
                self.then_restart(move || startup::restore_profile(&root), cx)
            }
            (NEW_PROFILE, Reason::Reset { root, .. }) => {
                self.open_new_profile(root, window, cx)
            }
            _ => {}
        }
    }

    fn fail(&mut self, error: String, cx: &mut Context<Self>) {
        self.busy = false;
        self.error = Some(error);
        self.inspect_reset();
        cx.notify();
    }

    /// Success opens the launcher again in a new process; only a refusal stays in this window.
    fn then_restart(
        &mut self,
        action: impl FnOnce() -> Result<(), String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let mut requests = self.requests.take();
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (result, requests) = cx
                .background_executor()
                .spawn(async move {
                    let result = action().and_then(|()| startup::restart(requests.as_mut()));
                    (result, requests)
                })
                .await;
            let _ = this.update(cx, |notice, cx| match result {
                Ok(()) => cx.quit(),
                Err(error) => {
                    notice.requests = requests;
                    notice.fail(error, cx);
                }
            });
        })
        .detach();
    }

    fn open_new_profile(
        &mut self,
        root: std::path::PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(requests) = self.requests.take() else {
            return;
        };
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { startup::open_new_profile(root, requests) })
                .await;
            let _ = this.update_in(cx, |notice, window, cx| match result {
                Ok(opening) => {
                    // The next window opens first, so the application does not end here.
                    super::present(opening, cx);
                    window.remove_window();
                }
                Err((error, requests)) => {
                    notice.requests = Some(requests);
                    notice.fail(error, cx);
                }
            });
        })
        .detach();
    }

    fn control(
        &self,
        id: &'static str,
        drawing: &str,
        label: String,
        action: fn(&mut Window),
        cx: &App,
    ) -> impl IntoElement {
        let colors = palette(cx);
        div()
            .id(id)
            .debug_selector(move || id.into())
            .focusable()
            .tab_index(0)
            .cursor_pointer()
            .size(px(32.))
            .rounded(px(10.))
            .border_1()
            .border_color(colors.line)
            .bg(colors.card)
            .text_color(rgb(colors.muted))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .hover(|d| {
                d.border_color(rgb(colors.accent))
                    .text_color(rgb(colors.text))
            })
            .tooltip(move |_, cx| cx.new(|_| ControlHint(label.clone())).into())
            .child(icons::icon(cx, drawing).size(px(15.)))
            .on_click(move |_, window, _| action(window))
    }

    fn button(
        &self,
        (id, label): (&'static str, String),
        primary: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let disabled = self.busy || (id == NEW_PROFILE && self.refusal.is_some());
        form::action(cx, id, "", label, primary, disabled)
            .flex_1()
            .h(px(40.))
            .rounded(px(12.))
            .text_size(px(13. * self.scale))
            .font_weight(FontWeight::SEMIBOLD)
            .when(!disabled, |button| {
                button.focusable().tab_index(0).on_click(
                    cx.listener(move |notice, _, window, cx| notice.act(id, window, cx)),
                )
            })
    }
}

struct ControlHint(String);
impl Render for ControlHint {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(cx);
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(colors.line)
            .bg(rgb(colors.surface))
            .text_color(rgb(colors.text))
            .text_size(px(12.))
            .child(self.0.clone())
    }
}

impl Render for NoticeWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = palette(cx);
        let scale = self.scale;
        let content = self.content();
        let muted = |text: String| {
            div()
                .text_size(px(13. * scale))
                .line_height(relative(1.5))
                .text_color(rgb(colors.muted))
                .child(text)
        };
        let header = div()
            .flex()
            .flex_shrink_0()
            .h(px(52.))
            .pl(px(18.))
            .pr(px(12.))
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(colors.line)
            .child(
                div()
                    .id("startup-titlebar-drag")
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_grab()
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                    .text_size(px(15. * scale))
                    .font_weight(FontWeight::BOLD)
                    .child("PeliGames"),
            )
            .child(self.control(
                "startup-window-minimize",
                "minimize",
                self.i18n.section("ui-window-controls", "minimize"),
                |window| window.minimize_window(),
                cx,
            ))
            .child(self.control(
                "startup-window-close",
                "close",
                self.i18n.section("pelinstall", "close"),
                Window::remove_window,
                cx,
            ));
        let card = content.card.map(|(glyph, name, detail)| {
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(14.))
                .py(px(12.))
                .rounded(px(14.))
                .border_1()
                .border_color(colors.line)
                .bg(colors.card)
                .child(
                    icons::icon(cx, glyph)
                        .size(px(24.))
                        .flex_shrink_0()
                        .text_color(rgb(colors.accent)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(15. * scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name),
                        )
                        .children(detail.map(|detail| muted(detail).truncate())),
                )
                .when(matches!(self.reason, Reason::Shortcut(_)), |card| {
                    card.child(
                        div()
                            .text_size(px(12. * scale))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(0xff6b7a))
                            .child(self.i18n.section("pelinstall", "failed")),
                    )
                })
        });
        let error = div()
            .id("startup-error")
            .debug_selector(|| "startup-error".into())
            .px(px(14.))
            .py(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(rgba(0xef444455))
            .bg(rgba(0xef44441a))
            .text_size(px(13. * scale))
            .line_height(relative(1.5))
            .child(self.error.clone().unwrap_or(content.error));
        div()
            .size_full()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev();
                    } else {
                        window.focus_next();
                    }
                    cx.stop_propagation();
                }
            }))
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(16.))
            .clip_corners()
            .border_1()
            .border_color(Hsla::from(rgb(colors.accent)).opacity(0.25))
            .bg(rgb(colors.background))
            .text_color(rgb(colors.text))
            .font_family(typography::BODY)
            .child(header)
            .child(
                div()
                    .id("startup-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(20.))
                    .py(px(18.))
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .children(card)
                    .child(
                        div()
                            .text_size(px(19. * scale))
                            .font_weight(FontWeight::BOLD)
                            .child(content.title),
                    )
                    .children(content.hints.into_iter().map(muted))
                    .child(error)
                    .children(content.log.map(|log| muted(format!("Log: {log}"))))
                    .children(self.refusal.clone().map(muted))
                    .children(self.copies.iter().cloned().map(muted)),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap(px(10.))
                    .px(px(20.))
                    .py(px(14.))
                    .border_t_1()
                    .border_color(colors.line)
                    .child(self.button(content.secondary, false, cx))
                    .child(self.button(content.primary, true, cx)),
            )
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests;
