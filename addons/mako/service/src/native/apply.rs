//! The only place that saves settings of a game: live when it is open, otherwise in a new launch.
use super::{fields, game::Game, job, Outcome, Text};
use crate::Service;
use peligames_mako::{self as mako, settings::requires_dll, Failure, Settings};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Applies one control. A model that lacks the Lossless.dll waits in the draft.
pub(super) fn change(
    service: &Service,
    root: &Path,
    t: Text,
    game: &Game,
    id: &str,
    value: &str,
) -> Outcome {
    if game.running && !fields::live(id) {
        return Err(Failure::Running.into());
    }
    let turning_off = id == fields::ENABLED && value == "false";
    let current = if turning_off {
        &game.saved
    } else {
        game.settings()
    };
    let mut wanted = current.clone();
    fields::set(&mut wanted, id, value)?;
    let mut waiting = None;
    if wanted.enabled && !game.running && requires_dll(&wanted) {
        match game.find_dll(&wanted) {
            Some(dll) => wanted.dll = dll,
            None if fields::chooses_model(id) => {
                service
                    .drafts
                    .update(&game.key, |draft| draft.pending = Some(wanted));
                return Ok(Value::Null);
            }
            // The choice keeps waiting, but this control does not have to.
            None => {
                let mut saved = game.saved.clone();
                fields::set(&mut saved, id, value)?;
                waiting = Some(std::mem::replace(&mut wanted, saved));
            }
        }
    }
    let outcome = save(service, root, t, game, wanted)?;
    service
        .drafts
        .update(&game.key, |draft| draft.pending = waiting);
    Ok(outcome)
}

pub(super) fn save(
    service: &Service,
    root: &Path,
    t: Text,
    game: &Game,
    settings: Settings,
) -> Outcome {
    if game.running {
        let profile = game.profile.as_ref().ok_or(Failure::NotEnabled)?;
        mako::profiles::update_live(root, profile.to_string_lossy().into(), settings)?;
        return Ok(Value::Null);
    }
    let launch = Launch {
        root: root.into(),
        key: game.key.clone(),
        name: game.name.clone(),
        directory: game.launch.directory.clone(),
        previous: game.profile.clone(),
        options: game.launch.options.clone(),
    };
    if !(settings.enabled && settings.flatpak) {
        return launch.write(settings);
    }
    // Checking the launcher runs several commands, longer than an answer may take.
    let (drafts, key) = (service.drafts.clone(), game.key.clone());
    job(service, t, move |_| async move {
        let outcome = tokio::task::spawn_blocking(move || launch.write(settings))
            .await
            .map_err(|e| e.to_string())?;
        if let Some(refused) = outcome.as_ref().err().and_then(|e| Failure::parse(e)) {
            if [Failure::FlatpakSetup, Failure::FlatpakRuntime].contains(&refused) {
                drafts.update(&key, |draft| {
                    draft.flatpak = Some(mako::flatpak::Status {
                        missing: Some(refused),
                        commands: Vec::new(),
                        release_url: String::new(),
                    })
                });
            }
        }
        outcome
    })
}

/// What a new launch profile needs to know about the game.
struct Launch {
    root: PathBuf,
    key: String,
    name: String,
    directory: Option<PathBuf>,
    previous: Option<PathBuf>,
    options: Vec<String>,
}

impl Launch {
    /// Writes the profile and answers the selection the host saves. The launch entrypoint
    /// receives it back in `LaunchContext.settings`.
    fn write(self, settings: Settings) -> Outcome {
        if settings.enabled {
            mako::support::constraints(&self.options)?;
        }
        let profile = mako::profiles::prepare(
            &self.root,
            &self.key,
            &self.name,
            self.directory.as_deref().unwrap_or(Path::new("")),
            settings,
            self.previous.as_deref(),
        )?;
        let settings = mako::profiles::read(&self.root, &profile)?;
        let enabled = settings.enabled;
        let mut data = serde_json::to_value(settings).map_err(|e| e.to_string())?;
        data["profile"] = json!(profile);
        data["game_key"] = json!(self.key);
        data["game_name"] = json!(self.name);
        if let Some(directory) = self.directory {
            data["directory"] = json!(directory);
        }
        Ok(json!({"launch": {"selection": {"enabled": enabled, "data": data}}}))
    }
}
