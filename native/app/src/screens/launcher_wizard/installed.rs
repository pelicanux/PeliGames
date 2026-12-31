//! The launchers that are already in the library, so that they are opened instead of installed twice.
use super::LauncherWizardState;
use crate::state::Shell;
use gpui::{Context, Window};
use std::collections::BTreeMap;

/// The path in the library of each installed launcher, by recipe.
#[derive(Default)]
pub(crate) struct InstalledLaunchers(pub(crate) BTreeMap<String, String>);

impl InstalledLaunchers {
    pub(crate) fn has(&self, recipe: &str) -> bool {
        self.0.contains_key(recipe)
    }
}

impl Shell {
    pub(crate) fn refresh_installed_launchers(&mut self, cx: &mut Context<Self>) {
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let work = async move { services.installed_launchers() };
            let found = cx.background_executor().spawn(work).await;
            let _ = this.update(cx, |s, cx| {
                match found {
                    Ok(found) => s.installed_launchers = InstalledLaunchers(found),
                    Err(error) => s.message = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The dialog says that the launcher is there, instead of offering to install it.
    pub(super) fn wizard_already_installed(&self, wizard: &LauncherWizardState) -> bool {
        !wizard.busy
            && !wizard.completed
            && !wizard.another
            && self.installed_launchers.has(&wizard.recipe.id)
    }

    pub(super) fn install_another_launcher(&mut self, cx: &mut Context<Self>) {
        if let Some(wizard) = self.launcher_wizard.as_mut() {
            wizard.another = true;
            cx.notify();
        }
    }

    /// Goes straight to the installation of one more copy.
    pub(crate) fn open_launcher_wizard_again(
        &mut self,
        recipe: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_launcher_wizard(recipe, window, cx);
        self.install_another_launcher(cx);
    }

    /// Shows the launchers of the library and opens this one, unless it is open.
    pub(crate) fn open_installed_launcher(&mut self, recipe: &str, cx: &mut Context<Self>) {
        let path = self.installed_launchers.0.get(recipe).cloned();
        self.close_battle_net_choice(cx);
        self.library_filter = "Launchers".into();
        self.finish_launcher_wizard(cx);
        let Some(path) = path else { return };
        let running = self.library_execution.active_status_for(&path).is_some()
            || self.library_execution.pending_path.as_deref() == Some(&path);
        let game = self.games.iter().position(|game| game.id() == path);
        if let Some(index) = game.filter(|_| !running) {
            self.start_game_at(index, cx);
        }
    }
}
