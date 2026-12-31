use super::*;
use peligames_desktop::achievements::Deed;
impl Shell {
    pub(crate) fn set_library_games(&mut self, games: Vec<LibraryGame>) {
        self.clear_cover();
        self.games = games;
        let identities: std::collections::BTreeSet<_> = self.games.iter().map(model::identity).collect();
        self.library_runtime.artwork_resolved.retain(|key, _| identities.contains(key));
        self.library_runtime.focus_ready = false;
        self.library_runtime.artwork_exhausted = false;
        self.library_runtime.captions.borrow_mut().clear();
        self.library_runtime.artwork_attempted.clear();
        for game in &mut self.games {
            if self
                .library_runtime
                .artwork_resolved
                .get(&model::identity(game))
                .is_some_and(|saved| saved.apply(game))
            {
                self.library_runtime
                    .artwork_attempted
                    .insert(model::artwork_key(game));
            }
        }
    }
    pub(super) fn prepare_library_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_runtime.focus_ready
            && self.library_runtime.focus.len() == self.games.len() * 2
        {
            return;
        }
        let keys = self
            .games
            .iter()
            .flat_map(|game| [false, true].map(|recent| (model::identity(game), recent)))
            .collect::<std::collections::BTreeSet<_>>();
        self.library_runtime
            .focus
            .retain(|key, _| keys.contains(key));
        for key in keys {
            if self.library_runtime.focus.contains_key(&key) {
                continue;
            }
            let handle = cx.focus_handle();
            let subscriptions = vec![
                cx.on_focus_in(&handle, window, |_, _, cx| cx.notify()),
                cx.on_focus_out(&handle, window, |_, _, _, cx| cx.notify()),
            ];
            self.library_runtime.focus.insert(
                key,
                super::CardFocus {
                    handle,
                    _subscriptions: subscriptions,
                },
            );
        }
        self.library_runtime.focus_ready = true;
    }
    /// What every presentation of the library asks for before drawing it.
    pub(crate) fn load_library(&mut self, cx: &mut Context<Self>) {
        if !self.library_runtime.loaded {
            self.library_runtime.loaded = true;
            self.rescan_library(cx);
        }
        self.queue_library_artwork(cx);
    }
    pub(crate) fn rescan_library(&mut self, cx: &mut Context<Self>) {
        if self.library_scanning || self.library_uninstall.is_open() {
            return;
        }
        self.library_scanning = true;
        self.library_last_rescan = Some(std::time::Instant::now());
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.discover_library(&sources) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.library_scanning = false;
                s.library_last_rescan = Some(std::time::Instant::now());
                match result {
                    Ok(snapshot) => {
                        s.set_library_games(snapshot.games);
                        if !snapshot.added.is_empty() {
                            let key = if snapshot.added.len() == 1 { "game_arrived" } else { "games_arrived" };
                            let text = s.i18n.section("native-chrome", key);
                            let text = text.replace("{games}", &snapshot.added.join(", "));
                            s.push_notice("info", Some("PeliGames"), text, None, cx);
                        }
                        s.review_achievements(cx);
                        s.refresh_cover_mods(cx);
                        if !snapshot.warnings.is_empty() {
                            s.message = Some(snapshot.warnings.join("\n"));
                        }
                    }
                    Err(error) => s.message = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    /// Non-destructive focus refresh: updates live playtime immediately and runs a throttled
    /// background library rescan when no install/wizard mutation is active.
    pub(crate) fn refresh_library_on_focus(&mut self, cx: &mut Context<Self>) {
        self.refresh_steam_setup(cx);
        if let Some(mounted) = self.details_runtime.addon_panel.as_ref() {
            let panel = mounted.panel.clone();
            panel.update(cx, |p, cx| p.refresh_silent(cx));
        }
        self.refresh_library_activity(cx);
        let mutation_active = self.installation_busy
            || self.library_scanning
            || self.launcher_wizard.as_ref().is_some_and(|w| w.busy);
        if mutation_active {
            return;
        }
        let recently_scanned = self
            .library_last_rescan
            .is_some_and(|last| last.elapsed() < std::time::Duration::from_secs(15));
        if !recently_scanned {
            self.rescan_library(cx);
        }
    }
    fn queue_library_artwork(&mut self, cx: &mut Context<Self>) {
        // UI fixtures never contact public catalogs.
        if cfg!(test)
            || self.library_scanning
            || self.library_uninstall.is_open()
            || self.library_runtime.artwork_exhausted
        {
            return;
        }
        while self.library_runtime.artwork_pending < 4 {
            let candidate = self
                .games
                .iter()
                // A search for the name of a store would bring the picture of some game.
                .filter(|g| peligames_scene::GenericArt::of_store(&g.info.name).is_none())
                .filter(|g| {
                    g.info
                        .cover_url
                        .as_deref()
                        .and_then(peligames_desktop::library::local_artwork_path)
                        .is_none()
                        || (g.info.launcher == "Steam"
                            && g.banner_url.is_none()
                            && (g.minutes > 0 || g.last_played > 0))
                })
                .find(|g| {
                    !self
                        .library_runtime
                        .artwork_attempted
                        .contains(&model::artwork_key(g))
                })
                .cloned();
            let Some(game) = candidate else {
                self.library_runtime.artwork_exhausted = true;
                break;
            };
            self.library_runtime
                .artwork_attempted
                .insert(model::artwork_key(&game));
            self.library_runtime.artwork_pending += 1;
            let host = self.services.clone();
            cx.spawn(async move |this, cx| {
                let request = game.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let (cover, banner) = host.library_artwork(&request);
                        if cover.is_some() || banner.is_some() {
                            let update = (request.id().to_string(), request.info.launcher.clone(),
                                cover.clone(), banner.clone());
                            if let Err(error) = host.save_library_artwork(&[update]) {
                                eprintln!("Cache de capas: {error}");
                            }
                        }
                        (cover, banner)
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    s.library_runtime.artwork_pending =
                        s.library_runtime.artwork_pending.saturating_sub(1);
                    s.library_runtime.banner_done.insert(game.id().to_string());
                    if let Some(current) = s.games.iter_mut().find(|g| {
                        g.id() == game.id()
                            && g.info.launcher == game.info.launcher
                            && g.info.cover_url == game.info.cover_url
                            && g.info.name == game.info.name
                    }) {
                        if result.0.is_some() || result.1.is_some() {
                            s.library_runtime.artwork_resolved.insert(
                                model::identity(&game),
                                model::RememberedArtwork {
                                    name: game.info.name.clone(),
                                    source: game.info.cover_url.clone(),
                                    cover: result.0.clone(),
                                    banner: result.1.clone(),
                                },
                            );

                        }
                        if let Some(cover) = result.0 {
                            if current.automatic_cover_url.as_deref()
                                == game.info.cover_url.as_deref()
                                || current.automatic_cover_url.is_none()
                            {
                                current.automatic_cover_url = Some(cover.clone());
                            }
                            current.info.cover_url = Some(cover);
                        }
                        if let Some(banner) = result.1 {
                            current.banner_url = Some(banner);
                        }
                        s.library_runtime
                            .artwork_attempted
                            .insert(model::artwork_key(current));
                    }
                    s.queue_library_artwork(cx);
                    cx.notify();
                });
            })
            .detach();
        }
    }
    pub(crate) fn refresh_library_activity(&mut self, cx: &mut Context<Self>) {
        if self.library_runtime.activity_loading {
            return;
        }
        self.library_runtime.activity_loading = true;
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.library_activity_from_sources(&sources) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.library_runtime.activity_loading = false;
                match result {
                    Ok(games) => {
                        for game in &mut s.games {
                            if let Some(record) = games.iter().find(|g| {
                                g.id() == game.id() && g.info.launcher == game.info.launcher
                            }) {
                                game.minutes = record.minutes;
                                game.last_played = record.last_played;
                                s.library_runtime.captions.borrow_mut().clear();
                            }
                        }
                    }
                    Err(e) => s.message = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn library_favorite(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.games.get(index) else {
            return;
        };
        let id = game.id().to_string();
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.favorite_library_game(&id) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(games) => {
                        for game in &mut s.games {
                            if let Some(saved) = games.iter().find(|g| g.id() == game.id()) {
                                game.favorite = saved.favorite;
                            }
                        }
                        s.achieve(Deed::Favorite, cx);
                    }
                    Err(e) => s.message = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn library_open(&mut self, index: usize, cx: &mut Context<Self>) {
        // The open page keeps its own state when it cannot be left.
        if self.navigation_blocked(cx) {
            return;
        }
        self.library_runtime.clear_pointer_hover();
        self.clear_cover();
        self.begin_opening_cover_flight(index);
        self.tab = GameTab::Home;
        self.details_runtime =
            crate::screens::details::State::for_game(self.games.get(index).cloned());
        self.navigate(Route::Game(index), cx);
    }
    pub(crate) fn library_played(&self, game: &LibraryGame) -> String {
        let cache_key = (
            model::identity(game),
            game.last_played,
            game.minutes,
            self.preferences.language.clone(),
        );
        if let Some(cached) = self
            .library_runtime
            .captions
            .borrow()
            .get(&cache_key)
            .cloned()
        {
            return cached;
        }
        let when = if game.last_played == 0 {
            String::new()
        } else {
            let days = model::days_since(game.last_played);
            if days < 0 {
                String::new()
            } else if days == 0 {
                self.i18n.modern("playedToday")
            } else if days == 1 {
                self.i18n.modern("playedYesterday")
            } else {
                self.i18n
                    .modern("playedDaysAgo")
                    .replace("{n}", &days.to_string())
            }
        };
        let formatted = [when, model::playtime(game.minutes)]
            .into_iter()
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
        self.library_runtime
            .captions
            .borrow_mut()
            .insert(cache_key, formatted.clone());
        formatted
    }
}
