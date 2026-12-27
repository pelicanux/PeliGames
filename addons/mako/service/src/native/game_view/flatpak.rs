//! Launchers in Flatpak: a check in the background and the steps only the person can take.
use super::Game;
use crate::{
    native::{apply, button, draft::Dialog, job, text, Outcome, Text},
    Service,
};
use peligames_addon_kit::native_ui::Control;
use peligames_mako::{flatpak, settings::requires_dll, Failure};
use serde_json::Value;
use std::path::Path;

pub(in crate::native) const CHECK: &str = "flatpak.check.primary";
pub(super) const CHECK_AGAIN: &str = "flatpak.again";
const CLOSE: &str = "flatpak.close";
const DISMISS: &str = "flatpak.dismiss";

/// A game that is already on was checked when it was turned on.
pub(super) fn pending(game: &Game) -> bool {
    game.draft.unprepared() || (game.draft.flatpak.is_none() && !game.enabled)
}

/// Checks the settings on screen, so that the steps include the folder of a Lossless.dll that
/// is still waiting. What was waiting is saved when nothing is missing.
pub(super) fn check(service: &Service, root: &Path, t: Text, game: &Game) -> Outcome {
    if game.running {
        return Err(Failure::Running.into());
    }
    let mut settings = game.settings().clone();
    let needs_dll = requires_dll(&settings);
    let dll = game.find_dll(&settings).filter(|_| needs_dll);
    if let Some(dll) = &dll {
        settings.dll = dll.clone();
    }
    let complete = game.draft.pending.is_some() && (dll.is_some() || !needs_dll);
    let launch = apply::Launch::new(root, game);
    let (root, drafts, key) = (root.to_owned(), service.drafts.clone(), game.key.clone());
    job(service, t, move |_| async move {
        let work = move || {
            let dll = dll.unwrap_or_default();
            let status = flatpak::inspect(&root, &key, &dll, &settings.runtime_version)?;
            let ready = status.missing.is_none();
            drafts.update(&key, |draft| {
                draft.dialog = (!ready).then_some(Dialog::Flatpak);
                draft.flatpak = Some(status);
            });
            if !ready {
                // Where the dialog is, when the check started in another tab.
                drafts.jump(&key, super::TAB);
            }
            if !(ready && complete) {
                return Ok(Value::Null);
            }
            let outcome = launch.write(settings)?;
            drafts.update(&key, |draft| draft.pending = None);
            Ok(outcome)
        };
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|e| e.to_string())?
    })
}

/// Closing the dialog, which is possible at any moment.
pub(in crate::native) fn dismiss(service: &Service, game: &Game, id: &str) -> bool {
    let closing = [CLOSE, DISMISS].contains(&id);
    if closing {
        service
            .drafts
            .update(&game.key, |draft| draft.dialog = None);
    }
    closing
}

pub(super) fn dialog(t: Text, game: &Game) -> Option<Control> {
    if game.draft.dialog != Some(Dialog::Flatpak) {
        return None;
    }
    let status = game.draft.flatpak.as_ref()?;
    let missing = status.missing?;
    let mut controls = vec![text(t.get(match missing {
        Failure::FlatpakSetup => "flatpak.steps",
        other => other.code(),
    }))];
    if !status.commands.is_empty() {
        controls.push(Control::LogViewer {
            text: status.commands.join("\n"),
            copy_label: t.get("copy").into(),
            more_id: None,
            more_label: None,
            empty_text: String::new(),
            actions: Vec::new(),
        });
        controls.push(Control::Link {
            label: t.get("flatpak.extension").into(),
            url: status.release_url.clone(),
        });
    }
    Some(Control::Dialog {
        title: t.get("flatpak.title").into(),
        icon: "hub-package".into(),
        close_id: DISMISS.into(),
        close_label: t.get("close").into(),
        wide: true,
        controls,
        footer: vec![
            button(CLOSE, t.get("close")),
            button(CHECK_AGAIN, t.get("flatpak.again")),
        ],
    })
}
