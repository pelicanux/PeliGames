//! Questions and tools shown over the assistant, one at a time.
mod reuse;
mod uninstall;

use super::{Assistant, Mode, look::Look};
use crate::{
    screens::{
        library::uninstall_dialog::{self, Host, Modal},
        protons::{Event, Manager, Page},
    },
    widgets::dialog::{
        Material,
        confirm::{self, Confirm},
        form::{Frame, modal_with_width},
    },
};
use gpui::{prelude::*, *};
use reuse::Reuse;

pub(super) enum Dialog {
    /// Leaving with choices already made.
    Exit,
    /// Ending the installer; `close` also closes the window afterwards.
    Cancel {
        close: bool,
    },
    /// The folder still has the files of a game that left the library.
    Reuse(Reuse),
    Uninstall(Box<Modal>),
    Protons,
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

    pub(super) fn ask_cancel(&mut self, close: bool, window: &mut Window, cx: &mut Context<Self>) {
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
