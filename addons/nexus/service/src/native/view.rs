//! Builds what the host draws for the Hub and game pages.
use super::*;

impl Service {
    pub(super) fn build_view(&mut self, req: ui::Request) -> Result<Value, RpcError> {
        let t = UiText::from_lang(&req.context.language);
        let fast_filter = self.state.filter_fast_refresh;
        self.state.filter_fast_refresh = false;
        if fast_filter
            && !tauri_shim::collection_requested()
            && self.state.subpage.is_none()
            && self.state.pending_select_category.is_none()
        {
            if let Some((cached_gid, cached_game, mut cached_categories, cached_refresh)) =
                self.state.cached_filter_view.clone()
            {
                if self.state.active_game_id.as_deref() == Some(cached_gid.as_str())
                    && !cached_categories.is_empty()
                {
                    cached_categories[0] = mods_tab::category(&t, &self.state, &cached_game);
                    let view = View {
                        title: "Nexus Mods".into(),
                        categories: cached_categories,
                        select_category: None,
                        subpage: None,
                        notice: None,
                        refresh_ms: cached_refresh,
                    };
                    ui::validate(&view).map_err(|e| rpc_err(&e))?;
                    return serde_json::to_value(view).map_err(|e| rpc_err(&e.to_string()));
                }
            }
        }
        if let Some(view) = self.refreshed_log_view(&t, &req.context) {
            ui::validate(&view).map_err(|e| rpc_err(&e))?;
            return serde_json::to_value(view).map_err(|e| rpc_err(&e.to_string()));
        }
        let account = self
            .rt
            .block_on(api::account_state())
            .map_err(|e| rpc_err(&e))?;

        let is_settings = req.context.directory.is_none() && req.context.game_id.is_none();
        let mut categories = Vec::new();
        let mut subpage = None;
        let mut notice = None;
        let mut select_category = None;
        let mut refresh_ms;

        if is_settings {
            let (_downloads, r_ms) = collect_downloads_and_refresh(&account);
            refresh_ms = r_ms;
            select_category = self.state.pending_select_category.take();
            self.state.cached_filter_view = None;
            let backup_settings = self.rt.block_on(api::backup_settings()).unwrap_or_default();
            let backup_list = self.rt.block_on(api::backup_status(None)).unwrap_or_default();
            categories.push(hub::category(
                &t,
                &self.state,
                &account,
                &backup_settings,
                &backup_list,
            ));
        } else {
            let support = self
                .rt
                .block_on(api::inspect_context_support(&req.context))
                .map_err(|e| rpc_err(&e))?;
            if let Some(sup) = support.filter(|s| !s.supported && !s.has_existing_mods) {
                let (_downloads, r_ms) = collect_downloads_and_refresh(&account);
                refresh_ms = r_ms;
                self.state.active_game_id = None;
                self.state.subpage = None;
                self.state.cached_filter_view = None;
                self.state.pending_select_category = None;
                let game_name = req
                    .context
                    .game_name
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .or(sup.detected_name.as_deref())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| {
                        sup.directory
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("Este jogo")
                            .to_string()
                    });
                let backup_settings = self.rt.block_on(api::backup_settings()).unwrap_or_default();
                let backup_list = self.rt.block_on(api::backup_status(None)).unwrap_or_default();
                categories = unsupported::categories(
                    &t,
                    &self.state,
                    &account,
                    &game_name,
                    &sup.directory,
                    &backup_settings,
                    &backup_list,
                );
            } else {
                let game_id = self
                    .rt
                    .block_on(api::ensure_game(&req.context))
                    .map_err(|e| rpc_err(&e))?;
                let read_game =
                    |svc: &Self| game_id.as_deref().and_then(|id| svc.rt.block_on(api::get_game(id)).ok().flatten());
                let mut game = read_game(self);
                if game.as_ref().is_some_and(|game| self.refresh_labels(game)) {
                    game = read_game(self);
                }
                if let Some(ref g) = game {
                    self.sync_active_game(&g.id);
                    if let Some(reference) = tauri_shim::take_collection_request() {
                        self.state.collection.reference = reference;
                        self.state.subpage = Some(Subpage::Collection);
                    }
                    if self.state.launch_synced_game.as_deref() != Some(&g.id) {
                        self.state.launch_draft = g.launch_options.clone().unwrap_or_default();
                        self.state.launch_synced_game = Some(g.id.clone());
                    }

                    let effective_dom = catalog::browse::effective_domain(g);
                    api::claim_waiting_downloads(&g.id, &effective_dom);
                    let (downloads, r_ms) =
                        collect_downloads_and_refresh(&account);
                    refresh_ms = r_ms.or(self.state.labels.working().then_some(900));

                    select_category = self
                        .state
                        .pending_select_category
                        .take()
                        .or_else(|| tauri_shim::take_category_redirect(&g.id));
                    if select_category.as_deref() == Some("downloads")
                        && matches!(
                            self.state.subpage,
                            Some(
                                Subpage::Catalog
                                    | Subpage::AssociateGame { .. }
                                    | Subpage::ModDetail(_)
                                    | Subpage::DownloadQueue(_)
                                    | Subpage::Collection
                            )
                        )
                    {
                        self.state.subpage = None;
                    }

                    let underlying = if let Some(sequence) = &self.state.install_sequence {
                        sequence.background.clone()
                    } else {
                        self.state.subpage.clone()
                    };
                    let fast_catalog = matches!(
                        underlying,
                        Some(
                            Subpage::Catalog
                                | Subpage::AssociateGame { .. }
                                | Subpage::ModDetail(_)
                                | Subpage::DownloadQueue(_)
                        )
                    );
                    let (
                    plugins_v,
                    loot_v,
                    archive_v,
                    profiles_v,
                    saves_v,
                    checks_v,
                    overrides,
                    deploy_opts,
                    backup_settings,
                    backup_list,
                ) = if fast_catalog {
                    (
                        None,
                        None,
                        None,
                        None,
                        None,
                        None,
                        Vec::new(),
                        Vec::new(),
                        Value::Null,
                        Value::Null,
                    )
                } else {
                    (
                        self.rt.block_on(api::plugins(&g.id)).ok(),
                        self.rt.block_on(api::loot_status(&g.id)).ok(),
                        self.rt.block_on(api::archive_order(&g.id)).ok(),
                        self.rt.block_on(api::user_profiles(&g.id)).ok(),
                        self.rt.block_on(api::saves(&g.id)).ok(),
                        self.rt.block_on(api::game_checks(&g.id)).ok(),
                        self.rt
                            .block_on(api::mod_overrides(&g.id))
                            .unwrap_or_default(),
                        self.rt
                            .block_on(api::deploy_options(&g.id))
                            .unwrap_or_default(),
                        self.rt.block_on(api::backup_settings()).unwrap_or_default(),
                        self.rt
                            .block_on(api::backup_status(Some(&g.id)))
                            .unwrap_or_default(),
                    )
                };

                categories.push(mods_tab::category(&t, &self.state, g));
                categories.push(dialogs::collection::category(&t, &self.state, g, &account));
                categories.push(downloads_tab::category(&t, Some(g), &downloads));
                categories.push(order_tab::category(
                    &t,
                    &self.state,
                    g,
                    plugins_v.as_ref(),
                    loot_v.as_ref(),
                    archive_v.as_ref(),
                    checks_v.as_ref(),
                ));
                categories.push(profiles_tab::category(
                    &t,
                    &self.state,
                    g,
                    profiles_v.as_ref(),
                    saves_v.as_ref(),
                ));
                categories.push(backup::category(
                    &t,
                    g,
                    &backup_settings,
                    &backup_list,
                ));
                categories.push(diagnostics_tab::diagnostics_category(
                    &t,
                    &self.state,
                    g,
                    &deploy_opts,
                ));
                categories.push(game_management::category(&t, &self.state, &account, g));
                categories.push(diagnostics_tab::usage_category(&t));

                subpage = match underlying {
                    Some(Subpage::Catalog) => Some(catalog::browse::subpage(
                        &t,
                        &mut self.state,
                        &self.rt,
                        g,
                        &account,
                    )),
                    Some(Subpage::AssociateGame { filter, games }) => {
                        Some(catalog::browse::associate_subpage(&t, g, &filter, &games))
                    }
                    Some(Subpage::ModDetail(draft)) => {
                        Some(catalog::detail::subpage(&t, g, &draft))
                    }
                    Some(Subpage::DownloadQueue(draft)) => {
                        Some(catalog::queue_dialog::subpage(&t, g, &draft))
                    }
                    Some(Subpage::ModInspector { mod_id }) => {
                        Some(mod_dialogs::inspector_subpage(
                            &t,
                            g,
                            &mod_id,
                            &overrides,
                            checks_v.as_ref(),
                        ))
                    }
                    Some(Subpage::Fomod(draft)) => {
                        Some(mod_dialogs::fomod_subpage(&t, &self.rt, g, &draft))
                    }
                    Some(Subpage::ManualRoot { mod_id, source }) => {
                        Some(mod_dialogs::manual_root_subpage(
                            &t, &self.rt, g, &mod_id, &source,
                        ))
                    }
                    Some(Subpage::Profiles {
                        editing_id,
                        editing_name,
                        removing_id,
                    }) => Some(dialogs::profiles::subpage(
                        &t,
                        &self.state,
                        g,
                        profiles_v.as_ref(),
                        editing_id.as_deref(),
                        &editing_name,
                        removing_id.as_deref(),
                    )),
                    Some(Subpage::Logs { tab, limit_lines }) => {
                        self.cache_log_view(&req.context, g, &categories, refresh_ms);
                        refresh_ms = refresh_ms.or(Some(tab.refresh_ms()));
                        let content = dialogs::logs::load_content(&self.rt, &g.id, &tab, &t);
                        Some(dialogs::logs::subpage(&t, g, &tab, limit_lines, &content))
                    }
                    Some(Subpage::Collection) => {
                        Some(dialogs::collection::subpage(&t, &self.state, g, &account))
                    }
                    Some(Subpage::LoadOrder) => {
                        let view = self
                            .rt
                            .block_on(api::load_order(&g.id))
                            .unwrap_or_else(|_| json!({ "entries": [] }));
                        Some(dialogs::bg3::subpage(&t, g, &view))
                    }
                    Some(Subpage::Saves(draft)) => {
                        let sv = saves_v.unwrap_or_else(|| json!({ "saves": [] }));
                        Some(dialogs::saves::subpage(&t, g, &sv, &draft))
                    }
                    Some(Subpage::DownloadRequirements {
                        title,
                        domain,
                        mod_id,
                        requirements,
                    }) => Some(downloads_tab::requirements_subpage(
                        &t,
                        g,
                        &title,
                        &domain,
                        mod_id,
                        &requirements,
                    )),
                    None => None,
                };
                if let Some(dialog) = install_sequence::dialog_section(&t, self, g) {
                    if let Some(page) = &mut subpage {
                        for section in &mut page.sections {
                            section.controls.retain(|control| !matches!(control, peligames_addon_kit::native_ui::Control::Dialog { .. }));
                        }
                        page.sections.push(dialog);
                    } else {
                        for category in &mut categories {
                            if matches!(category.id.as_str(), "mods" | "downloads") {
                                category.sections.push(dialog.clone());
                            }
                        }
                    }
                }
                if subpage.is_none() && !fast_catalog && self.state.install_sequence.is_none() {
                    self.state.cached_filter_view =
                        Some((g.id.clone(), g.clone(), categories.clone(), refresh_ms));
                } else {
                    self.state.cached_filter_view = None;
                }
                } else {
                    let (_downloads, r_ms) =
                        collect_downloads_and_refresh(&account);
                    refresh_ms = r_ms;
                    self.state.pending_select_category = None;
                    self.state.subpage = None;
                    self.state.cached_filter_view = None;
                    notice = Some(
                        t.pick(
                            "Selecione a pasta do jogo para gerenciar mods pelo Nexus.",
                            "Select the game directory to manage Nexus mods.",
                        )
                        .into(),
                    );
                    categories.push(hub::category(
                        &t,
                        &self.state,
                        &account,
                        &Value::Null,
                        &Value::Null,
                    ));
                    categories.push(diagnostics_tab::usage_category(&t));
                }
            }
        }

        if let Some(err) = self.state.error.take().or_else(tauri_shim::last_error) {
            tauri_shim::clear_last_error();
            notice = Some(format!("{} {err}", t.pick("Aviso:", "Notice:")));
        } else if let Some(msg) = self.state.note.take() {
            notice = Some(msg);
        }

        let view = View {
            title: "Nexus Mods".into(),
            categories,
            select_category,
            subpage,
            notice,
            refresh_ms,
        };
        ui::validate(&view).map_err(|e| rpc_err(&e))?;
        serde_json::to_value(view).map_err(|e| rpc_err(&e.to_string()))
    }
}

fn collect_downloads_and_refresh(
    account: &api::AccountState,
) -> (Vec<crate::commands::nexus_downloads::Download>, Option<u64>) {
    let downloads = api::list_downloads().unwrap_or_default();
    let active_dl = downloads
        .iter()
        .any(|download| downloads_tab::is_active_status(&download.status));
    let watcher_active = api::is_watch_running();
    let refresh_ms = if account.pending || active_dl || watcher_active {
        Some(900)
    } else {
        None
    };
    (downloads, refresh_ms)
}
