//! Buttons that add-ons put on the covers of the library, to start a game their own way.
use crate::{
    DesktopServices,
    library::{LibraryGame, Sources},
};
use peligames_addon_kit::{
    manifest::{Capability, Target},
    native_ui::{
        Action, COVERS_METHOD, Context, CoverAction, CoverGame, Covers, CoversRequest, Request,
        Session,
    },
};
use serde_json::json;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

const FOLLOW: Duration = Duration::from_millis(200);

/// The button of one game and the add-on that answers for it.
#[derive(Clone)]
pub struct Offer {
    pub action: CoverAction,
    pub session: Session,
}

impl DesktopServices {
    /// The buttons of `games`, by the id of the game. Add-ons that have none are left out.
    pub fn cover_actions(&self, language: &str, games: &[LibraryGame]) -> HashMap<String, Offer> {
        let mut offers = HashMap::new();
        let sessions = self.cover_sessions();
        if sessions.is_empty() {
            return offers;
        }
        let known = |game: &LibraryGame| CoverGame {
            id: game.id().to_owned(),
            directory: game.directory.clone().map(PathBuf::from),
        };
        let request = CoversRequest {
            language: language.to_owned(),
            games: games.iter().filter(|game| game.directory.is_some()).map(known).collect(),
        };
        for session in sessions {
            // An add-on without this method answers with an error.
            let Ok(answer) = self.native_addon_call(&session, COVERS_METHOD, json!(request)) else {
                continue;
            };
            let covers: Covers = serde_json::from_value(answer).unwrap_or_default();
            for action in covers.actions.into_iter().filter(CoverAction::is_valid) {
                offers
                    .entry(action.game.clone())
                    .or_insert_with(|| Offer { action, session: session.clone() });
            }
        }
        offers
    }

    /// Only what may go on without its screen open is asked, not to start the other services.
    fn cover_sessions(&self) -> Vec<Session> {
        let Ok(overview) = self.addon_overview() else {
            return Vec::new();
        };
        let in_background = |id: &str| {
            overview.state.addons.get(id).is_some_and(|addon| {
                let selected = addon.selected.as_ref().and_then(|key| addon.versions.get(key));
                selected.is_some_and(|version| {
                    version.manifest.capabilities.contains(&Capability::BackgroundService)
                })
            })
        };
        let contributions = overview.contributions.iter();
        contributions
            .filter(|contribution| contribution.contribution.target == Target::GameMods)
            .filter(|contribution| in_background(&contribution.id))
            .filter_map(|contribution| {
                let id = &contribution.id;
                self.native_addon_session(id, Target::GameMods, &contribution.contribution.route).ok()
            })
            .collect()
    }

    /// Does what the button says and waits for it to end.
    pub fn run_cover_action(
        &self,
        offer: &Offer,
        language: &str,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<(), String> {
        // The add-on starts the game by itself and reads the options of the game from there. Steam
        // games have them since they were saved.
        if game.info.launcher != "Steam" {
            let options = self.export_pelirun_profile(sources, game).map(drop);
            self.log_result(&format!("Opções de {}", game.info.name), &options);
        }
        let result = self.follow_cover_action(offer, language, sources, game);
        let label = format!("{} ({}): {}", offer.action.label, offer.session.id, game.info.name);
        self.log_result(&label, &result);
        result
    }

    fn follow_cover_action(
        &self,
        offer: &Offer,
        language: &str,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<(), String> {
        let request = Request {
            context: self.cover_context(language, sources, game)?,
            action: Some(Action { id: offer.action.action.clone(), value: None }),
        };
        let answer = self.native_addon_call(&offer.session, "native.action", json!(request))?;
        let Some(job) = answer["job"].as_u64() else {
            return Ok(());
        };
        loop {
            let status =
                self.native_addon_call(&offer.session, "job.inspect", json!({ "id": job }))?;
            if status["done"] == true {
                return status["error"].as_str().map_or(Ok(()), |error| Err(error.into()));
            }
            std::thread::sleep(FOLLOW);
        }
    }

    fn cover_context(
        &self,
        language: &str,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<Context, String> {
        let metadata = self.game_metadata(sources, game)?;
        let path = |value: Option<String>| value.filter(|v| !v.trim().is_empty()).map(PathBuf::from);
        let executable = path(metadata.executable.or_else(|| game.executable.clone()));
        let directory = path(metadata.directory.or_else(|| game.directory.clone()));
        Ok(Context {
            language: language.to_owned(),
            directory: directory
                .filter(|folder| folder.is_dir())
                .or_else(|| executable.as_deref().and_then(Path::parent).map(Path::to_path_buf)),
            native_game: game.platform.as_deref() == Some("native"),
            game_id: Some(game.id().to_owned()),
            game_name: Some(game.info.name.clone()),
            launcher: Some(game.info.launcher.clone()),
            app_id: game.external_id.clone(),
            prefix: path(metadata.prefix),
            proton: path(metadata.proton),
            executable,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests;
