//! Launchers in Flatpak: a check in the background and the steps only the person can take.
use super::Game;
use crate::{
    native::{button, draft::Dialog, job, text, Outcome, Text},
    Service,
};
use peligames_addon_kit::native_ui::Control;
use peligames_mako::{flatpak, settings::requires_dll, Failure};
use serde_json::Value;
use std::path::Path;

pub(super) const CHECK: &str = "flatpak.check.primary";
pub(super) const CHECK_AGAIN: &str = "flatpak.again";
const CLOSE: &str = "flatpak.close";
const DISMISS: &str = "flatpak.dismiss";

/// A game that is already on was checked when it was turned on.
pub(super) fn pending(game: &Game) -> bool {
    match &game.draft.flatpak {
        Some(status) => status.missing.is_some(),
        None => !game.enabled,
    }
}

pub(super) fn check(service: &Service, root: &Path, t: Text, game: &Game) -> Outcome {
    let settings = &game.saved;
    let dll = game
        .find_dll(settings)
        .filter(|_| requires_dll(settings))
        .unwrap_or_default();
    let version = settings.runtime_version.clone();
    let (root, drafts, key) = (root.to_owned(), service.drafts.clone(), game.key.clone());
    job(service, t, move |_| async move {
        let game = key.clone();
        let status =
            tokio::task::spawn_blocking(move || flatpak::inspect(&root, &key, &dll, &version))
                .await
                .map_err(|e| e.to_string())??;
        drafts.update(&game, |draft| {
            draft.dialog = status.missing.map(|_| Dialog::Flatpak);
            draft.flatpak = Some(status);
        });
        Ok(Value::Null)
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
