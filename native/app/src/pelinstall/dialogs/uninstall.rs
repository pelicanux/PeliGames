//! Uninstalling the entry found for the chosen file.
use super::{
    super::{Assistant, Step},
    Dialog,
};
use crate::screens::library::uninstall_dialog::Modal;
use gpui::*;
use peligames_desktop::{
    DesktopServices,
    uninstall::{UninstallOptions, UninstallResult},
};
use std::path::Path;

impl Assistant {
    pub(in crate::pelinstall) fn ask_uninstall(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(program) = self.target().map(|target| target.program.clone()) else {
            return;
        };
        let library_only = self.services.only_leaves_the_library(&program.id);
        let modal = Modal::new(
            program.id,
            program.name,
            program.prefix,
            cx.focus_handle(),
            Some(self.focus.clone()),
        )
        .library_only(library_only);
        self.show_dialog(Dialog::Uninstall(Box::new(modal)), window, cx);
    }

    #[cfg(all(test, feature = "ui-tests"))]
    pub(in crate::pelinstall) fn edit_uninstall(&mut self, edit: impl FnOnce(&mut Modal)) {
        if let Some(Dialog::Uninstall(modal)) = self.dialogs.open.as_mut() {
            edit(modal);
        }
    }

    pub(super) fn uninstall(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                    services.remove_peligames_library_entry(home, &id)?;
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
}

/// Also forgets what the launcher kept open for the games that left. Returns the warnings.
fn uninstall_entry(
    services: &DesktopServices,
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
