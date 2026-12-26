//! Independent details artwork request; metadata/network analysis never blocks it.
use super::*;
impl Shell {
    pub(super) fn load_details_banner(&mut self, game: &LibraryGame, cx: &mut Context<Self>) {
        if cfg!(test)
            || self.library_uninstall.is_open()
            || game
                .banner_url
                .as_deref()
                .and_then(peligames_desktop::library::local_artwork_path)
                .is_some()
        {
            return;
        }
        let host = self.services.clone();
        let game = game.clone();
        let token = self.details_runtime.request.clone();
        self.library_runtime.artwork_pending += 1;
        cx.spawn(async move |this, cx| {
            let request = game.clone();
            let worker = host.clone();
            let banner = cx
                .background_executor()
                .spawn(async move { worker.game_banner(&request) })
                .await;
            if let Some(banner) = banner {
                let accepted = this
                    .update(cx, |s, cx| {
                        s.apply_details_banner(&game, &token, &banner, cx)
                    })
                    .unwrap_or(false);
                if accepted {
                    cx.background_executor()
                        .spawn(async move {
                            let _ = host.save_library_artwork(&[(
                                game.id().to_owned(),
                                game.info.launcher.clone(),
                                None,
                                Some(banner),
                            )]);
                        })
                        .await;
                }
            }
            let _ = this.update(cx, |s, cx| {
                s.library_runtime.artwork_pending =
                    s.library_runtime.artwork_pending.saturating_sub(1);
                cx.notify();
            });
        })
        .detach();
    }
    fn apply_details_banner(
        &mut self,
        game: &LibraryGame,
        token: &Arc<()>,
        banner: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = crate::screens::library::model::identity(game);
        // A response for a closed dialog, renamed game or earlier selection is stale.
        if !self.detail_matches(&key, token) {
            return false;
        }
        let Some(current) = self.games.iter_mut().find(|g| {
            crate::screens::library::model::identity(g) == key && g.info.name == game.info.name
        }) else {
            return false;
        };
        current.banner_url = Some(banner.to_owned());
        self.details_runtime.refresh_selected(&self.games);
        cx.notify();
        true
    }
}

#[cfg(all(test, feature = "ui-tests"))]
#[path = "banner_tests.rs"]
mod tests;
