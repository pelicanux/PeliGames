//! Installation draft artwork follows useInstallationGameDraft: debounce and discard stale results.
use crate::state::Shell;
use gpui::*;
use std::time::Duration;

#[derive(Default)]
pub(crate) struct State {
    query: String,
    generation: u64,
    pub draft: Option<std::sync::Arc<peligames_desktop::installation::DraftArtwork>>,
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
        let draft = match peligames_desktop::installation::DraftArtwork::new() {
            Ok(draft) => std::sync::Arc::new(draft),
            Err(error) => {
                self.message = Some(error);
                cx.notify();
                return;
            }
        };
        self.installation_artwork.draft = Some(draft.clone());
        let service = self.services.clone();
        self.installation_artwork.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(650))
                .await;
            let banner_service = service.clone();
            let banner_draft = draft.clone();
            let banner_query = query.clone();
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
