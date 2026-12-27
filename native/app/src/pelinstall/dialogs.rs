//! Questions and tools shown over the assistant, one at a time.
use super::{Assistant, Mode, Step, look::Look};
use crate::{
    screens::{
        library::uninstall_dialog::{self, Host, Modal},
        protons::{Event, Manager, Page},
    },
    widgets::{
        dialog::{
            Material,
            confirm::{self, Confirm},
            form::{Frame, action, modal_with_width},
        },
        icons, palette,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    pelinstall::RemovedDestination,
    uninstall::{UninstallOptions, UninstallResult},
};
use std::path::Path;

pub(super) enum Dialog {
    /// Leaving with choices already made.
    Exit,
    /// Ending the installer; `close` also closes the window afterwards.
    Cancel { close: bool },
    /// The folder still has the files of a game that left the library.
    Reuse(Reuse),
    Uninstall(Box<Modal>),
    Protons,
}

pub(super) struct Reuse {
    removed: RemovedDestination,
    acknowledged: bool,
    busy: bool,
    error: Option<String>,
}

pub(super) struct Dialogs {
    open: Option<Dialog>,
    /// Loaded only when the user opens the versions of Proton.
    manager: Option<Entity<Manager>>,
    choices: [FocusHandle; 2],
    frame: FocusHandle,
    material: Material,
}

impl Dialogs {
    pub fn new(cx: &mut App) -> Self {
        Self {
            open: None,
            manager: None,
            choices: std::array::from_fn(|_| cx.focus_handle()),
            frame: cx.focus_handle(),
            material: Material::default(),
        }
    }

    /// Whether the open dialog has something running, or a question of its own.
    pub fn blocks(&self, cx: &App) -> bool {
        match &self.open {
            Some(Dialog::Protons) => self
                .manager
                .as_ref()
                .is_some_and(|manager| manager.read(cx).blocks()),
            Some(Dialog::Uninstall(modal)) => modal.busy,
            _ => false,
        }
    }

    /// Nothing is left to cancel once the operation ended.
    pub fn dismiss_cancel(&mut self) {
        if matches!(self.open, Some(Dialog::Cancel { .. })) {
            self.open = None;
        }
    }
}

impl Assistant {
    pub(super) fn show_dialog(
        &mut self,
        dialog: Dialog,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selector.open = None;
        self.settings.close();
        match &dialog {
            Dialog::Exit | Dialog::Cancel { .. } => window.focus(&self.dialogs.choices[0]),
            Dialog::Uninstall(modal) => window.focus(&modal.focus),
            Dialog::Reuse(_) | Dialog::Protons => window.focus(&self.dialogs.frame),
        }
        self.dialogs.open = Some(dialog);
        cx.notify();
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dialogs.open = None;
        window.focus(&self.focus);
        cx.notify();
    }

    pub(super) fn ask_cancel(
        &mut self,
        close: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_dialog(Dialog::Cancel { close }, window, cx);
    }

    fn accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dialog = self.dialogs.open.take();
        window.focus(&self.focus);
        match dialog {
            Some(Dialog::Exit) => self.close(window, cx),
            Some(Dialog::Cancel { close }) => self.cancel(close, cx),
            _ => {}
        }
    }

    pub(super) fn dialog_layer(
        &mut self,
        look: Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let question = |title: &str, message: &str, accept: String| {
            (self.text(title), self.text(message), accept)
        };
        let repairing = self.mode == Some(Mode::Repair);
        let (title, message, accept) = match self.dialogs.open.as_ref()? {
            Dialog::Exit => question(
                "incomplete_configuration",
                "exit_and_discard_the_current_configuration",
                self.i18n.section("gameModes", "confirmName"),
            ),
            Dialog::Cancel { .. } if repairing => question(
                "cancel_repair_2",
                "stop_updating_the_prefix_files_and_logs_will_be",
                self.text("stop_installation"),
            ),
            Dialog::Cancel { .. } => question(
                "cancel_installation_2",
                "stop_the_installer_and_this_prefix_s_processes_installation",
                self.text("stop_installation"),
            ),
            Dialog::Reuse(reuse) => return Some(self.reuse_layer(reuse, look, cx)),
            Dialog::Uninstall(modal) => {
                return Some(uninstall_dialog::layer(
                    modal,
                    &self.i18n,
                    look.scale,
                    false,
                    Host {
                        modal: |assistant: &mut Self| match assistant.dialogs.open.as_mut() {
                            Some(Dialog::Uninstall(modal)) => Some(modal),
                            _ => None,
                        },
                        close: |assistant, window, cx| {
                            if !assistant.dialogs.blocks(cx) {
                                assistant.dismiss(window, cx);
                            }
                        },
                        confirm: |assistant, window, cx| assistant.uninstall(window, cx),
                    },
                    window,
                    cx,
                ));
            }
            Dialog::Protons => return self.protons_layer(look, window, cx),
        };
        Some(confirm::layer(
            Confirm {
                id: "installer-question",
                title,
                message,
                cancel: self.i18n.section("confirm", "cancel"),
                accept,
                tone: 0x10b981,
                busy: false,
                scale: look.scale,
                focus: &self.dialogs.choices,
                material: &self.dialogs.material,
            },
            window,
            cx,
            Self::dismiss,
            Self::accept,
        ))
    }

    // Uninstalling

    pub(super) fn ask_uninstall(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(program) = self.target().map(|target| target.program.clone()) else {
            return;
        };
        let modal = Modal::new(
            program.id,
            program.name,
            program.prefix,
            cx.focus_handle(),
            Some(self.focus.clone()),
        );
        self.show_dialog(Dialog::Uninstall(Box::new(modal)), window, cx);
    }

    #[cfg(all(test, feature = "ui-tests"))]
    pub(super) fn edit_uninstall(&mut self, edit: impl FnOnce(&mut Modal)) {
        if let Some(Dialog::Uninstall(modal)) = self.dialogs.open.as_mut() {
            edit(modal);
        }
    }

    fn uninstall(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Uninstall(modal)) = self.dialogs.open.as_mut() else {
            return;
        };
        if !modal.can_confirm() {
            return;
        }
        modal.busy = true;
        modal.error = None;
        let (id, remove_only, options) = (modal.path.clone(), modal.remove_only, modal.options());
        self.busy = true;
        self.run(
            window,
            cx,
            move |services, home| {
                if remove_only {
                    services.remove_peligames_library_entry(&id)?;
                    return Ok(None);
                }
                let reason = "Encerre a execução antes de desinstalar.";
                services.refuse_while_playing(home, reason)?;
                uninstall_entry(services, home, &id, options).map(Some)
            },
            |assistant, removed: Result<_, String>, window, cx| {
                assistant.busy = false;
                match removed {
                    Ok(None) => assistant.close(window, cx),
                    Ok(Some(warnings)) => {
                        assistant.dismiss(window, cx);
                        assistant.library.matches.clear();
                        assistant.enter(Step::Removed, window, cx);
                        assistant.error = (!warnings.is_empty()).then(|| warnings.join("\n"));
                    }
                    Err(error) => {
                        if let Some(Dialog::Uninstall(modal)) = assistant.dialogs.open.as_mut() {
                            modal.busy = false;
                            modal.error = Some(error);
                        }
                    }
                }
            },
        );
        cx.notify();
    }

    // A folder whose game left the library

    pub(super) fn ask_reuse(
        &mut self,
        removed: RemovedDestination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let reuse = Reuse {
            removed,
            acknowledged: false,
            busy: false,
            error: None,
        };
        self.show_dialog(Dialog::Reuse(reuse), window, cx);
    }

    fn cancel_reuse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(&self.dialogs.open, Some(Dialog::Reuse(reuse)) if !reuse.busy) {
            self.busy = false;
            self.dismiss(window, cx);
        }
    }

    fn accept_reuse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(window, cx);
        self.start(window, cx);
    }

    fn recreate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Reuse(reuse)) = self.dialogs.open.as_mut() else {
            return;
        };
        if reuse.busy || !reuse.acknowledged {
            return;
        }
        reuse.busy = true;
        reuse.error = None;
        let removed = reuse.removed.clone();
        let file = self.file.clone();
        self.run(
            window,
            cx,
            move |services, home| {
                services
                    .recreate_destination(home, &removed, Path::new(&file))
                    .map(|()| removed.directory)
            },
            |assistant, recreated, window, cx| match recreated {
                Ok(directory) => {
                    assistant.location.track(directory);
                    assistant.accept_reuse(window, cx);
                }
                Err(error) => {
                    if let Some(Dialog::Reuse(reuse)) = assistant.dialogs.open.as_mut() {
                        reuse.busy = false;
                        reuse.error = Some(error);
                    }
                }
            },
        );
        cx.notify();
    }

    fn reuse_layer(&self, reuse: &Reuse, look: Look, cx: &mut Context<Self>) -> AnyElement {
        let text = |key| self.i18n.section("removed-prefix-notice", key);
        let colors = palette(cx);
        let removed = &reuse.removed;
        let file = Path::new(&self.file);
        let refusal = removed.reset_refusal.clone().or_else(|| {
            (file.starts_with(&removed.directory) || file.starts_with(&removed.prefix))
                .then(|| text("executable_inside"))
        });
        let locked = reuse.busy || refusal.is_some();
        let small = move |content: SharedString| {
            div()
                .text_size(look.rem(0.75))
                .line_height(relative(1.5))
                .text_color(rgb(colors.muted))
                .child(content)
        };
        let path = |path: &Path| small(path.to_string_lossy().into_owned().into());
        let checkbox = div()
            .mt(px(2.))
            .size(px(15.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .border_1()
            .border_color(rgb(if reuse.acknowledged {
                colors.accent
            } else {
                colors.muted
            }))
            .when(reuse.acknowledged, |checkbox| {
                checkbox
                    .bg(rgb(colors.accent))
                    .child(icons::icon_colored("check", rgb(0x08101c)).size(px(11.)))
            });
        let acknowledge = look
            .control(div().id("installer-acknowledge"), locked, 0.5)
            .debug_selector(|| "installer-acknowledge".into())
            .flex()
            .items_start()
            .gap(px(8.))
            .text_size(look.rem(0.75))
            .line_height(relative(1.5))
            .font_weight(FontWeight::MEDIUM)
            .child(checkbox)
            .child(div().flex_1().min_w_0().child(text("acknowledge")))
            .when(!locked, |label| {
                label.on_click(cx.listener(|assistant, _, _, cx| {
                    if let Some(Dialog::Reuse(reuse)) = assistant.dialogs.open.as_mut() {
                        reuse.acknowledged ^= true;
                        cx.notify();
                    }
                }))
            });
        let body = div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(small(text("removed").replace("{name}", &removed.name).into()))
            .child(
                div()
                    .text_size(look.rem(0.8125))
                    .child(text("prefix"))
                    .child(path(&removed.prefix).mt(px(5.))),
            )
            .child(
                div()
                    .p(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(rgba(0xa0b1cc29))
                    .bg(rgba(0xa0b1cc0a))
                    .child(small(text("explanation").into()))
                    .child(path(&removed.directory))
                    .child(acknowledge),
            )
            .children(refusal.map(|refusal| small(refusal.into())))
            .children(reuse.error.clone().map(|error| {
                div()
                    .text_size(look.rem(0.8125))
                    .text_color(rgb(look.error))
                    .child(error)
            }));
        let busy = reuse.busy;
        let unready = locked || !reuse.acknowledged;
        let actions = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.))
            .child(
                action(cx, "installer-reuse-cancel", "", text("cancel"), false, busy).on_click(
                    cx.listener(|assistant, _, window, cx| assistant.cancel_reuse(window, cx)),
                ),
            )
            .child(
                action(cx, "installer-reuse", "", text("reuse"), false, busy).when(
                    !busy,
                    |button| {
                        button.on_click(cx.listener(|assistant, _, window, cx| {
                            assistant.accept_reuse(window, cx)
                        }))
                    },
                ),
            )
            .child(
                action(
                    cx,
                    "installer-recreate",
                    "",
                    text(if busy { "recreating" } else { "recreate" }),
                    false,
                    unready,
                )
                .border_color(rgba(0xf8717166))
                .bg(rgba(0xf871711f))
                .text_color(rgb(0xf87171))
                .when(!unready, |button| {
                    button.on_click(
                        cx.listener(|assistant, _, window, cx| assistant.recreate(window, cx)),
                    )
                }),
            );
        let frame = Frame {
            id: "installer-reuse-dialog",
            close_id: "installer-reuse-close",
            icon: "folder",
            top: px(0.),
            title: text("title"),
            focus: &self.dialogs.frame,
            material: &self.dialogs.material,
            busy,
            scroll_body: true,
        };
        modal_with_width(cx, frame, body, actions, Self::cancel_reuse, px(600.))
    }

    // Versions of Proton

    pub(super) fn manage_protons(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.dialogs.manager.is_none() {
            let services = self.services.clone();
            let manager = cx.new(|cx| Manager::new(services, cx));
            manager.update(cx, |manager, cx| manager.refresh_protons(cx));
            self._subscriptions
                .push(cx.observe(&manager, |_, _, cx| cx.notify()));
            self._subscriptions.push(cx.subscribe_in(
                &manager,
                window,
                |assistant, _, event, window, cx| match event {
                    Event::ScanSteam(scan) => {
                        assistant.change_preferences(
                            |preferences| preferences.scan_steam_protons = *scan,
                            cx,
                        );
                        assistant.scan_protons(window, cx);
                    }
                    Event::RunnersChanged => assistant.scan_protons(window, cx),
                    Event::Checked { .. } => {}
                },
            ));
            self.dialogs.manager = Some(manager);
        }
        self.show_dialog(Dialog::Protons, window, cx);
    }

    fn close_protons(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.dialogs.blocks(cx) {
            self.dismiss(window, cx);
        }
    }

    fn protons_layer(
        &self,
        look: Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let manager = self.dialogs.manager.clone()?;
        let page = Page {
            i18n: &self.i18n,
            scale: look.scale,
            scan_steam: self.preferences.scan_steam_protons,
        };
        let columns = if window.viewport_size().width > px(780.) {
            2
        } else {
            1
        };
        let intro = Manager::intro(page, cx);
        let (busy, grid, steam, question) = manager.update(cx, |manager, cx| {
            (
                manager.busy(),
                manager.grid(page, columns, cx),
                manager.steam_options(page, cx),
                manager.confirmation_layer(page, window, cx),
            )
        });
        let frame = Frame {
            id: "installer-protons-dialog",
            close_id: "installer-protons-close",
            icon: "download",
            top: px(0.),
            title: self.i18n.section("runners", "title"),
            focus: &self.dialogs.frame,
            material: &self.dialogs.material,
            busy,
            scroll_body: true,
        };
        let body = div()
            .flex()
            .flex_col()
            .child(intro)
            .child(grid)
            .child(steam.mt(px(16.)));
        let dialog = modal_with_width(cx, frame, body, None, Self::close_protons, px(760.));
        Some(
            div()
                .absolute()
                .inset_0()
                .child(dialog)
                .children(question)
                .into_any_element(),
        )
    }
}

/// Also forgets what the launcher kept open for the games that left. Returns the warnings.
fn uninstall_entry(
    services: &peligames_desktop::DesktopServices,
    home: &Path,
    id: &str,
    options: UninstallOptions,
) -> Result<Vec<String>, String> {
    let UninstallResult {
        cleared_workspaces,
        mut warnings,
        ..
    } = services.uninstall_peligames_entry(home, id, options)?;
    if !cleared_workspaces.is_empty() {
        let saved = services.preferences().and_then(|mut preferences| {
            preferences
                .details_workspaces
                .retain(|key, _| !cleared_workspaces.contains(key));
            services.save_preferences(&preferences)
        });
        warnings.extend(saved.err());
    }
    Ok(warnings)
}
