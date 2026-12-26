use super::*;
impl Shell {
    pub(super) fn load_game_details(&mut self, game: &LibraryGame, cx: &mut Context<Self>) {
        if self.details_runtime.loading {
            return;
        }
        self.details_runtime.loading = true;
        self.load_details_banner(game, cx);
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        let game = game.clone();
        let key = crate::screens::library::model::identity(&game);
        let token = self.details_runtime.request.clone();
        let mochi_route = self.installed_detail_addons().into_iter().find(|addon| addon.id == "dlssnr-mochizuki")
            .and_then(|addon| addon.contributions.into_iter().find(|item| item.target == peligames_addon_kit::manifest::Target::GameOverview))
            .map(|item| item.route);
        let language = self.preferences.language.clone();
        cx.spawn(async move |this, cx| {
            let request = game.clone();
            let metadata = cx
                .background_executor()
                .spawn({
                    let host = host.clone();
                    let sources = sources.clone();
                    async move { host.game_metadata(&sources, &request) }
                })
                .await;
            let Ok(metadata) = metadata else {
                let _ = this.update(cx, |s, cx| {
                    if s.detail_matches(&key, &token) {
                        s.details_runtime.loading = false;
                        if let Err(error) = metadata {
                            s.record_notice("error", Some(&game.info.name), error, cx);
                        }
                    }
                });
                return;
            };
            let accepted = this
                .update(cx, |s, cx| {
                    if !s.detail_matches(&key, &token) {
                        return false;
                    }
                    s.details_runtime.metadata = Some(metadata.clone());
                    if metadata.copy.reserved()
                        && !matches!(s.tab, GameTab::Home | GameTab::Overview)
                    {
                        s.tab = GameTab::Home;
                    }
                    s.load_details_settings(&game, cx);
                    cx.notify();
                    true
                })
                .unwrap_or(false);
            if !accepted {
                return;
            }
            if let Some(route) = mochi_route.filter(|_| game.platform.as_deref() != Some("native")) {
                let host = host.clone();
                let game = game.clone();
                let executable = metadata.executable.clone().or(game.executable.clone());
                let (key, token, this) = (key.clone(), token.clone(), this.clone());
                cx.spawn(async move |cx| {
                    let status = cx.background_executor().spawn(async move {
                        super::addon::mochi_overview(&host, &sources, &game, &route, language, executable)
                    }).await;
                    let _ = this.update(cx, |s, cx| {
                        if s.detail_matches(&key, &token) {
                            s.details_runtime.mochi_status = status;
                            cx.notify();
                        }
                    });
                }).detach();
            }
            // Release lookup is independent: a slow network response must not withhold
            // the completed executable analysis from the overview.
            let release_host = host.clone();
            let release_game = game.clone();
            let release_key = key.clone();
            let release_token = token.clone();
            cx.spawn({
                let this = this.clone();
                async move |cx| {
                    let release = cx
                        .background_executor()
                        .spawn(async move {
                            if cfg!(test) {
                                None
                            } else {
                                release_host.game_release_date(&release_game).ok().flatten()
                            }
                        })
                        .await;
                    let _ = this.update(cx, |s, cx| {
                        if s.detail_matches(&release_key, &release_token) {
                            s.details_runtime.release = release;
                            cx.notify();
                        }
                    });
                }
            })
            .detach();
            let analysis = cx
                .background_executor()
                .spawn(async move { host.game_analysis(&game, &metadata, !cfg!(test)) })
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.detail_matches(&key, &token) {
                    s.details_runtime.loading = false;
                    match analysis {
                        Ok(result) => s.details_runtime.analysis = Some(result),
                        Err(error) => s.record_notice("error", None, error, cx),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub(super) fn detail_matches(&self, key: &str, token: &Arc<()>) -> bool {
        Arc::ptr_eq(token, &self.details_runtime.request)
            && matches!(self.route, Route::Game(_))
            && self
                .details_runtime
                .selected
                .as_ref()
                .is_some_and(|game| crate::screens::library::model::identity(game) == key)
    }
    pub(super) fn details_action(
        &mut self,
        action: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        match action {
            "favorite" => {
                if let Some(index) = self
                    .games
                    .iter()
                    .position(|g| g.id() == game.id() && g.info.launcher == game.info.launcher)
                {
                    self.library_favorite(index, cx);
                }
            }
            "folder" => {
                if let Some(path) = self
                    .details_runtime
                    .metadata
                    .as_ref()
                    .and_then(|m| m.directory.clone())
                {
                    self.open_details_folder(&path, cx);
                }
            }
            "logs" => self.open_game_logs(&game, window, cx),
            "uninstall" => self.request_game_uninstall(&game, window, cx),
            "duplicate" => self.open_copy_dialog(&game, window, cx),
            "play" => self.start_or_stop_game(&game, cx),
            other => {
                self.record_notice("error", Some(&game.info.name), format!("Ação não suportada: {other}"), cx);
            }
        }
    }
    pub(super) fn open_details_folder(&mut self, path: &str, cx: &mut Context<Self>) {
        let host = self.services.clone();
        let path = path.to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.open_game_folder(&path) })
                .await;
            if let Err(error) = result {
                let _ = this.update(cx, |s, cx| {
                    s.record_notice("error", None, error, cx);
                });
            }
        })
        .detach();
    }
}
