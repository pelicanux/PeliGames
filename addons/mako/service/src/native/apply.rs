//! The only place that saves settings of a game: live when it is open, otherwise in a new launch.
use super::{fields, game::Game, job, Outcome, Text};
use crate::Service;
use peligames_mako::{self as mako, settings::requires_dll, Failure, Settings};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Applies one control. A model that lacks the Lossless.dll, or access to it, waits in the draft
/// without holding the controls that have nothing to do with it.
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
    let apply = |settings: &Settings| {
        let mut settings = settings.clone();
        fields::set(&mut settings, id, value).map(|()| settings)
    };
    let saved = apply(&game.saved)?;
    let turning_off = id == fields::ENABLED && value == "false";
    let pending = game.draft.pending.as_ref().filter(|_| !turning_off);
    let pending = pending.map(apply).transpose()?;
    if game.running {
        let profile = game.profile.as_ref().ok_or(Failure::NotEnabled)?;
        mako::profiles::update_live(root, profile.to_string_lossy().into(), saved)?;
        wait(service, game, pending);
        return Ok(Value::Null);
    }
    let related = fields::chooses_model(id);
    if pending.is_some() && game.draft.unprepared() && !related {
        return save(service, root, t, game, saved, pending);
    }
    let mut wanted = pending.unwrap_or_else(|| saved.clone());
    if wanted.enabled && requires_dll(&wanted) {
        match game.find_dll(&wanted) {
            Some(dll) => wanted.dll = dll,
            None if related => {
                wait(service, game, Some(wanted));
                return Ok(Value::Null);
            }
            None => return save(service, root, t, game, saved, Some(wanted)),
        }
    }
    save(service, root, t, game, wanted, None)
}

fn wait(service: &Service, game: &Game, settings: Option<Settings>) {
    service
        .drafts
        .update(&game.key, |draft| draft.pending = settings);
}

/// Saves the settings of a closed game and leaves `waiting` in the draft.
pub(super) fn save(
    service: &Service,
    root: &Path,
    t: Text,
    game: &Game,
    settings: Settings,
    waiting: Option<Settings>,
) -> Outcome {
    let launch = Launch::new(root, game);
    if !(settings.enabled && settings.flatpak) {
        let outcome = launch.write(settings)?;
        wait(service, game, waiting);
        return Ok(outcome);
    }
    // Checking the launcher runs several commands, longer than an answer may take.
    let (drafts, key) = (service.drafts.clone(), game.key.clone());
    job(service, t, move |_| async move {
        let refused = waiting.clone().unwrap_or_else(|| settings.clone());
        let outcome = tokio::task::spawn_blocking(move || launch.write(settings))
            .await
            .map_err(|e| e.to_string())?;
        let failure = outcome.as_ref().err().map(|e| Failure::parse(e));
        drafts.update(&key, |draft| match failure {
            None => {
                if waiting.is_none() {
                    draft.flatpak = None;
                }
                draft.pending = waiting;
            }
            Some(Some(missing @ (Failure::FlatpakSetup | Failure::FlatpakRuntime))) => {
                draft.flatpak = Some(mako::flatpak::Status {
                    missing: Some(missing),
                    commands: Vec::new(),
                    release_url: String::new(),
                });
                // The check needs these settings to tell which folders are missing.
                draft.pending = Some(refused);
            }
            Some(_) => {}
        });
        outcome
    })
}

/// What a new launch profile needs to know about the game.
pub(super) struct Launch {
    root: PathBuf,
    key: String,
    name: String,
    directory: Option<PathBuf>,
    previous: Option<PathBuf>,
    options: Vec<String>,
}

impl Launch {
    pub fn new(root: &Path, game: &Game) -> Self {
        Self {
            root: root.into(),
            key: game.key.clone(),
            name: game.name.clone(),
            directory: game.launch.directory.clone(),
            previous: game.profile.clone(),
            options: game.launch.options.clone(),
        }
    }

    /// Writes the profile and answers the selection the host saves. The launch entrypoint
    /// receives it back in `LaunchContext.settings`.
    pub fn write(self, settings: Settings) -> Outcome {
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
        if let Some(directory) = self.directory {
            data["directory"] = json!(directory);
        }
        Ok(json!({"launch": {"selection": {"enabled": enabled, "data": data}}}))
    }
}
