//! Installation draft artwork follows useInstallationGameDraft: debounce and discard stale results.
use crate::state::Shell;
use gpui::*;
use peligames_desktop::installation::DraftArtwork;
use std::{sync::Arc, time::Duration};

#[derive(Default)]
pub(crate) struct State {
    query: String,
    generation: u64,
    pub draft: Option<Arc<DraftArtwork>>,
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub height: std::rc::Rc<std::cell::RefCell<super::details::artwork_motion::Height>>,
    task: Option<Task<()>>,
}
impl State {
    pub fn stop_lookup(&mut self) {
        self.task.take();
    }
}
impl Shell {
    pub(crate) fn refresh_installation_artwork(&mut self, cx: &mut Context<Self>) {
        let query = self.game_name.read(cx).content.trim().to_string();
        if self.installation_artwork.query == query {
            return;
        }
        self.look_up_artwork(query, None, cx);
    }

    /// The person chose a suggested game: its whole name enters with the cover that was seen.
    pub(crate) fn use_suggested_game(
        &mut self,
        title: &str,
        cover: Option<(Arc<DraftArtwork>, String)>,
        cx: &mut Context<Self>,
    ) {
        // The folder was reserved with the unfinished name.
        let folder = self.game_directory.read(cx).content.to_string();
        let reserved =
            self.installation_reserved.as_ref().is_some_and(|path| path.as_os_str() == &*folder);
        self.look_up_artwork(title.into(), cover, cx);
        self.game_name.update(cx, |input, cx| input.set_content(title.into(), cx));
        if reserved {
            self.select_default_destination(cx);
        }
    }

    fn look_up_artwork(
        &mut self,
        query: String,
        known: Option<(Arc<DraftArtwork>, String)>,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.installation_artwork;
        state.task.take();
        state.query = query.clone();
        state.generation = state.generation.wrapping_add(1);
        state.cover = None;
        state.banner = None;
        state.draft = None;
        let generation = state.generation;
        if query.is_empty() {
            cx.notify();
            return;
        }
        let (draft, cover) = match known {
            Some((draft, cover)) => (draft, Some(cover)),
            None => match DraftArtwork::new() {
                Ok(draft) => (Arc::new(draft), None),
                Err(error) => {
                    self.message = Some(error);
                    cx.notify();
                    return;
                }
            },
        };
        let known = cover.is_some();
        self.installation_artwork.cover = cover;
        self.installation_artwork.draft = Some(draft.clone());
        let service = self.services.clone();
        self.installation_artwork.task = Some(cx.spawn(async move |this, cx| {
            if !known {
                cx.background_executor().timer(Duration::from_millis(650)).await;
            }
            let banner_service = service.clone();
            let banner_draft = draft.clone();
            let banner_query = query.clone();
            if !known {
                let result = cx
                    .background_executor()
                    .spawn(async move { service.installation_cover(&query, &draft) })
                    .await;
                let current = this
                    .update(cx, |s, cx| {
                        if s.installation_artwork.generation != generation {
                            return false;
                        }
                        s.installation_artwork.cover = result.ok().flatten();
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !current {
                    return;
                }
            }
            let banner = cx
                .background_executor()
                .spawn(
                    async move { banner_service.installation_banner(&banner_query, &banner_draft) },
                )
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.installation_artwork.generation == generation {
                    s.installation_artwork.banner = banner;
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }
}
