//! PrefixUninstallModal port + Steam uninstall trigger.
use super::uninstall_dialog::{self, Modal};
use super::*;
use gpui::Task;
use peligames_desktop::uninstall::{UninstallResult, UninstallTarget};

#[derive(Default)]
pub struct State {
    pub modal: Option<Modal>,
    pub(crate) task: Option<Task<()>>,
}

impl State {
    pub fn busy(&self) -> bool {
        self.modal.as_ref().is_some_and(|m| m.busy)
    }

    pub fn is_open(&self) -> bool {
        self.modal.is_some()
    }
}

impl Shell {
    pub(crate) fn request_game_uninstall(
        &mut self,
        game: &LibraryGame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.library_mutation_busy() || self.installation_busy {
            return;
        }
        match self.services.uninstall_target(game) {
            Ok(UninstallTarget::PeliGames { path, name, prefix, library_only }) => {
                let return_focus = window.focused(cx);
                let focus = cx.focus_handle();
                window.focus(&focus);
                self.library_uninstall.modal = Some(
                    Modal::new(path, name, prefix, focus, return_focus).library_only(library_only),
                );
                cx.notify();
            }
            Ok(UninstallTarget::Steam { app_id }) => {
                let host = self.services.clone();
                let title = self
                    .i18n
                    .section("ui-prefix-uninstall-modal", "uninstall_2");
                self.library_uninstall.task = Some(cx.spawn(async move |this, cx| {
                    let res = cx
                        .background_executor()
                        .spawn(async move { host.request_steam_uninstall(&app_id) })
                        .await;
                    if let Err(err) = res {
                        let _ = this.update(cx, |s, cx| {
                            s.message = Some(format!("{title}: {err}"));
                            cx.notify();
                        });
                    }
                }));
            }
            Err(err) => {
                self.message = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn close_game_uninstall(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_uninstall.busy() {
            return;
        }
        if let Some(modal) = self.library_uninstall.modal.take() {
            if let Some(handle) = modal.return_focus {
                window.focus(&handle);
            }
            cx.notify();
        }
    }

    pub(crate) fn close_game_uninstall_on_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.library_uninstall.is_open() {
            return false;
        }
        self.close_game_uninstall(window, cx);
        true
    }

    fn confirm_game_uninstall(&mut self, cx: &mut Context<Self>) {
        let path = self.library_uninstall.modal.as_ref().map(|modal| &modal.path);
        let open = path.is_some_and(|path| self.game_status(path).is_some());
        let Some(modal) = self.library_uninstall.modal.as_mut() else {
            return;
        };
        if !modal.can_confirm()
            || self.library_scanning
            || (modal.effective_settings() && self.library_runtime.artwork_pending != 0)
        {
            return;
        }
        if !modal.remove_only && open {
            modal.error = Some(
                self.i18n
                    .section("ui-prefix-uninstall-modal", "close_game_first"),
            );
            cx.notify();
            return;
        }
        modal.busy = true;
        modal.error = None;
        let path = modal.path.clone();
        let remove_only = modal.remove_only;
        let options = modal.options();
        let host = self.services.clone();
        let home = self.isolated_home.clone();
        cx.notify();
        self.library_uninstall.task = Some(cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    if remove_only {
                        host.remove_peligames_library_entry(&home, &path)
                            .map(|games| UninstallResult {
                                games,
                                cleared_workspaces: Default::default(),
                                warnings: Vec::new(),
                            })
                    } else {
                        host.uninstall_peligames_entry(&home, &path, options)
                    }
                })
                .await;
            let _ = this.update(cx, |s, cx| match res {
                Ok(result) => {
                    let game_name = s.library_uninstall.modal.take().map(|modal| modal.name);
                    s.set_library_games(result.games);
                    s.sync_selection_after_removal();
                    let count = s.preferences.details_workspaces.len();
                    s.preferences
                        .details_workspaces
                        .retain(|key, _| !result.cleared_workspaces.contains(key));
                    if s.preferences.details_workspaces.len() != count {
                        s.save_preferences(cx);
                    }
                    if !result.warnings.is_empty() {
                        s.record_notice(
                            "error",
                            game_name.as_deref(),
                            result.warnings.join("\n"),
                            cx,
                        );
                    }
                    cx.notify();
                }
                Err(error) => {
                    if let Some(m) = s.library_uninstall.modal.as_mut() {
                        m.busy = false;
                        m.error = Some(error);
                    }
                    cx.notify();
                }
            });
        }));
    }

    fn sync_selection_after_removal(&mut self) {
        if self.details_runtime.clear_if_removed(&self.games) {
            self.route = Route::Library;
        }
    }

    pub(crate) fn library_uninstall_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let modal = self.library_uninstall.modal.as_ref()?;
        let finishing = self.library_scanning
            || (modal.effective_settings() && self.library_runtime.artwork_pending != 0);
        Some(uninstall_dialog::layer(
            modal,
            &self.i18n,
            self.preferences.scale,
            finishing,
            uninstall_dialog::Host {
                modal: |shell: &mut Shell| shell.library_uninstall.modal.as_mut(),
                close: Self::close_game_uninstall,
                confirm: |shell, _, cx| shell.confirm_game_uninstall(cx),
            },
            window,
            cx,
        ))
    }
}
