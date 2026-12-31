//! Typed asynchronous bridge from the installation draft to the shared Rust services.
use super::installation::{ANSWERS, Action, GameOf};
use crate::{navigation::Route, state::Shell};
use gpui::*;
use peligames_desktop::installation::InstallationRequest;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
impl Shell {
    pub fn refresh_installation_runners(&mut self, cx: &mut Context<Self>) {
        self.refresh_installed_launchers(cx);
        let service = self.services.clone();
        let home = self.isolated_home.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { crate::screens::protons::family::installed(&service, &home) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(runners) => s.know_installation_runners(runners),
                    Err(error) => s.message = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub fn installation_ready(&self, cx: &Context<Self>) -> bool {
        !self.installation_busy
            && !self.installation_panel_closing()
            && self.installation_answers(cx) == ANSWERS
    }
    pub fn cancel_installation(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = self.installation_cancel.as_ref() {
            cancel.store(true, Ordering::Relaxed);
            cx.notify();
        }
    }
    pub fn submit_installation(&mut self, cx: &mut Context<Self>) {
        if !self.installation_ready(cx) {
            return;
        }
        self.game_suggestions.update(cx, |state, cx| state.close(cx));
        let add_mode = self.installation_layout.action == Some(Action::Add);
        let shortcuts = self.installation_layout.shortcuts;
        let request = InstallationRequest {
            name: self.game_name.read(cx).content.trim().to_string(),
            directory: self.game_directory.read(cx).content.trim().to_string(),
            executable: self.game_path.read(cx).content.trim().to_string(),
            proton: self.installation_proton.clone(),
            cover_url: None,
        };
        self.installation_busy = true;
        let folder = std::path::PathBuf::from(&request.directory);
        self.installation_proton_open = false;
        self.message = None;
        let cancel = (!add_mode).then(|| Arc::new(AtomicBool::new(false)));
        self.installation_cancel = cancel.clone();
        self.installation_artwork.stop_lookup();
        let draft = self.installation_artwork.draft.clone();
        let draft_cover = self.installation_artwork.cover.clone();
        let draft_banner = self.installation_artwork.banner.clone();
        let service = self.services.clone();
        let home = self.isolated_home.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let draft = match draft {
                        Some(draft) => draft,
                        None => Arc::new(peligames_desktop::installation::DraftArtwork::new()?),
                    };
                    if cancel.as_ref().is_some_and(|flag| flag.load(Ordering::Acquire)) {
                        return Err("Instalação cancelada pelo usuário.".into());
                    }
                    let name = request.name.clone();
                    let directory = std::path::PathBuf::from(&request.directory);
                    let cover = draft_cover.or_else(|| service.installation_cover(&name, &draft).ok().flatten());
                    // No registration ever stores a temporary artwork path.
                    let candidates = if let Some(flag) = cancel {
                        let (outcome, games) = service.install_game(&home, request, flag)?;
                        if outcome.entries == 0 {
                            return Ok((games, Vec::new()));
                        }
                        if outcome.entries > 1 {
                            service.installation_executables(&directory)?
                        } else {
                            Vec::new()
                        }
                    } else {
                        service.add_existing_game(request)?;
                        Vec::new()
                    };
                    let banner = draft_banner.or_else(|| service.installation_banner(&name, &draft));
                    let games = service.finish_installation_artwork(
                        &directory, &name, &draft, cover.as_deref(), banner.as_deref(),
                    )?;
                    Ok((games, candidates))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.installation_busy = false;
                s.installation_cancel = None;
                match result {
                    Ok((games, candidates)) => {
                        s.set_library_games(games);
                        s.library_filter = "all".into();
                        if candidates.len() < 2 {
                            s.create_game_shortcuts(GameOf::Folder(folder), shortcuts, cx);
                        }
                        s.leave_installation_panel(cx, move |s, cx| {
                            s.clear_installation_draft(cx);
                            s.navigate(Route::Library, cx);
                            if candidates.len() > 1 {
                                s.offer_installation_executables(candidates, shortcuts, cx);
                            }
                        });
                    }
                    Err(e) => {
                        s.installation_artwork = Default::default();
                        s.message = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
