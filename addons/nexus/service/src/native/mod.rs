//! Standardized GPUI native UI provider for the standalone Nexus Mods add-on.
pub(crate) mod catalog;
mod connection;
mod diagnostics_tab;
pub(crate) mod dialogs;
mod deployment_job;
mod downloads_tab;
mod management;
pub(crate) mod install_sequence;
mod label_refresh;
mod local_time;
mod log_refresh;
mod mod_dialogs;
mod mods_tab;
mod order_tab;
mod profiles_tab;
pub(crate) mod state;

#[cfg(test)]
mod tests;

use crate::commands::api;
use crate::{compat, nxm_ipc, tauri_shim};
use peligames_addon_kit::{
    jobs::Jobs,
    native_ui::{self as ui, View},
    protocol::{RpcError, ServiceContext},
};
use serde_json::{Value, json};
pub(crate) use state::{CatalogDraft, Subpage, UiState};

pub(crate) struct UiText {
    pub pt: bool,
}

impl UiText {
    pub fn from_lang(lang: &str) -> Self {
        Self {
            pt: lang.starts_with("pt"),
        }
    }
    pub fn pick<'a>(&self, pt: &'a str, en: &'a str) -> &'a str {
        if self.pt { pt } else { en }
    }
}

pub struct Service {
    pub(crate) rt: tokio::runtime::Runtime,
    jobs: Jobs,
    install_job: Option<u64>,
    pub(crate) state: UiState,
}

impl Service {
    pub fn new() -> std::io::Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .build()?;
        crate::tauri_shim::set_runtime_handle(rt.handle().clone());
        Ok(Self {
            rt,
            jobs: Jobs::default(),
            install_job: None,
            state: UiState::default(),
        })
    }

    pub fn handle(&mut self, method: &str, params: Value) -> Result<Value, RpcError> {
        match method {
            "native.view" => {
                let (host, req) = parse_request(params)?;
                compat::paths::set_component_directory(&host.component_directory);
                nxm_ipc::ensure_listener();
                nxm_ipc::drain_pending();
                self.build_view(req)
            }
            "native.action" => {
                let (host, req) = parse_request(params)?;
                compat::paths::set_component_directory(&host.component_directory);
                nxm_ipc::ensure_listener();
                self.jobs.idle()?;
                if let Some(id) = self.install_job {
                    let status = self.jobs.status(id)?;
                    deployment_job::settle(self, &status);
                }
                self.run_action(req)
            }
            "job.inspect" => {
                let id = params
                    .pointer("/request/id")
                    .or_else(|| params.get("id"))
                    .and_then(Value::as_u64)
                    .ok_or_else(|| rpc_code(-32602, "Invalid job id"))?;
                let status = self.jobs.status(id)?;
                deployment_job::settle(self, &status);
                serde_json::to_value(status).map_err(|e| rpc_err(&e.to_string()))
            }
            _ => Err(rpc_code(-32601, "Unsupported method")),
        }
    }

    fn build_view(&mut self, req: ui::Request) -> Result<Value, RpcError> {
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
            categories.push(management::hub_category(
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
                categories = unsupported_game_categories(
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
                categories.push(management::game_backup_category(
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
                categories.push(management::game_category(&t, &self.state, &account, g));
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
                        Some(dialogs::order::bg3_subpage(&t, g, &view))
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
                    categories.push(management::hub_category(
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

    fn run_action(&mut self, req: ui::Request) -> Result<Value, RpcError> {
        let Some(action) = req.action.clone() else {
            return Ok(json!({"ok": true}));
        };
        let id = action.id.as_str();
        if id == "launch.active-valheim-profile" {
            let started = self.rt.block_on(crate::commands::nexus_local::launch_valheim_profile(req.context))
                .map_err(|error| rpc_err(&error))?;
            return Ok(json!({ "started": started }));
        }
        let t = UiText::from_lang(&req.context.language);
        let val = action.value.clone().unwrap_or_default();

        if matches!(id, "mods.filter" | "mods.search.toggle") {
            if let Some((cached_gid, _, _, _)) = &self.state.cached_filter_view {
                if self.state.active_game_id.as_deref() == Some(cached_gid.as_str()) {
                    if id == "mods.filter" {
                        self.state.mod_filter = val;
                    } else {
                        self.state.mod_search_open = !self.state.mod_search_open;
                        if !self.state.mod_search_open {
                            self.state.mod_filter.clear();
                        }
                    }
                    self.state.filter_fast_refresh = true;
                    return Ok(json!({"ok": true}));
                }
            }
        }
        self.state.filter_fast_refresh = false;
        self.state.cached_filter_view = None;
        self.state.cached_log_view = None;

        if id == "dialog.close" {
            self.state.subpage = None;
            return Ok(json!({"ok": true}));
        }
        if id == "hub.subtab" {
            self.state.hub_subtab = val;
            return Ok(json!({"ok": true}));
        }
        if let Some(sub) = id.strip_prefix("hub.subtab.") {
            self.state.hub_subtab = sub.to_string();
            return Ok(json!({"ok": true}));
        }
        if id == "mgmt.subtab" {
            self.state.game_mgmt_subtab = val;
            return Ok(json!({"ok": true}));
        }
        if let Some(sub) = id.strip_prefix("mgmt.subtab.") {
            self.state.game_mgmt_subtab = sub.to_string();
            return Ok(json!({"ok": true}));
        }

        if let Some(res) = connection::handle_action(self, id, &val, &req.context.language, &t)? {
            return Ok(res);
        }
        if id == "hub.restore-backup-preference" {
            if req.context.game_id.is_some() || req.context.directory.is_some() {
                return Err(rpc_err(t.pick("Use o Add-on Hub para redefinir esta preferência.", "Use the Add-on Hub to reset this preference.")));
            }
            self.rt.block_on(api::set_backup_settings(false)).map_err(|e| rpc_err(&e))?;
            return Ok(json!({"ok": true}));
        }
        if let Some(res) = management::handle_hub_action(self, id, &val, &t)? {
            return Ok(res);
        }

        let game_id = self
            .rt
            .block_on(api::ensure_game(&req.context))
            .map_err(|e| rpc_err(&e))?
            .ok_or_else(|| rpc_err(t.pick("Jogo não identificado.", "Game not identified.")))?;
        self.sync_active_game(&game_id);

        if let Some(res) = management::handle_game_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = mods_tab::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = install_sequence::handle_action(self, &game_id, id)? {
            return Ok(res);
        }
        if let Some(res) = mod_dialogs::handle_action(self, &game_id, id, &val)? {
            return Ok(res);
        }
        if let Some(res) = catalog::browse::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = catalog::detail::handle_action(self, &game_id, id, &val)? {
            return Ok(res);
        }
        if let Some(res) = catalog::queue_dialog::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = downloads_tab::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = order_tab::handle_action(self, &game_id, id, &val)? {
            return Ok(res);
        }
        if let Some(res) = dialogs::order::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = profiles_tab::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = dialogs::profiles::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = dialogs::logs::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = dialogs::collection::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = dialogs::saves::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = dialogs::game_checks::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = diagnostics_tab::handle_action(self, &game_id, id, &val, &t)? {
            return Ok(res);
        }

        Ok(json!({"ok": true}))
    }

    fn sync_active_game(&mut self, gid: &str) {
        if self.state.active_game_id.as_deref() != Some(gid) {
            self.state.active_game_id = Some(gid.to_string());
            self.state.install_sequence = None;
            self.state.subpage = None;
            self.state.order_tab = Default::default();
            self.state.plugins = Default::default();
            self.state.catalog = CatalogDraft::default();
            self.state.collection = Default::default();
            self.state.mod_filter.clear();
            self.state.mod_search_open = false;
            self.state.selecting_mods = false;
            self.state.selected_mods.clear();
        }
    }
}

pub(crate) fn safe_id(raw: &str) -> String {
    raw.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.:".contains(&b) {
                b as char
            } else {
                '_'
            }
        })
        .take(120)
        .collect()
}

pub(crate) fn rpc_err(msg: &str) -> RpcError {
    RpcError {
        code: -32000,
        message: msg.to_string(),
    }
}

pub(crate) fn rpc_code(code: i32, msg: &str) -> RpcError {
    RpcError {
        code,
        message: msg.to_string(),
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

fn disabled_category(id: &str, label: &str, icon: &str, hint: &str) -> ui::Category {
    ui::Category {
        id: id.into(),
        label: label.into(),
        icon: icon.into(),
        hint: hint.into(),
        enabled: false,
        hide_header: false,
        sections: Vec::new(),
    }
}

fn unsupported_game_categories(
    t: &UiText,
    state: &UiState,
    account: &api::AccountState,
    game_name: &str,
    directory: &std::path::Path,
    backup_settings: &Value,
    backup_list: &Value,
) -> Vec<ui::Category> {
    let subtitle = if t.pt {
        format!(
            "{game_name} ainda não tem um módulo de mods compatível no PeliGames. A aba permanece disponível para você acompanhar o suporte; a instalação de mods por este módulo não está habilitada."
        )
    } else {
        format!(
            "{game_name} does not have a compatible mod module in PeliGames yet. The tab remains available to track support; mod installation through this module is disabled."
        )
    };
    let mods_cat = ui::Category {
        id: "mods".into(),
        label: "Mods".into(),
        icon: "mods".into(),
        hint: t
            .pick(
                "Suporte ao Nexus Mods para este jogo.",
                "Nexus Mods support status for this game.",
            )
            .into(),
        enabled: true,
        hide_header: false,
        sections: vec![ui::Section {
            title: String::new(),
            columns: false,
            controls: vec![ui::Control::Callout {
                icon: "info-title".into(),
                title: t
                    .pick(
                        "Jogo sem suporte ao Nexus Mods",
                        "No Nexus Mods module for this game",
                    )
                    .into(),
                subtitle,
                items: vec![
                    ui::CalloutItem {
                        icon: String::new(),
                        title: t.pick("Pasta inspecionada", "Inspected folder").into(),
                        text: directory.display().to_string(),
                    },
                    ui::CalloutItem {
                        icon: String::new(),
                        title: t
                            .pick("Biblioteca Nexus preservada", "Nexus library unchanged")
                            .into(),
                        text: t
                            .pick(
                                "Jogos sem módulo compatível não são adicionados à biblioteca de mods do Nexus e permanecem com a instalação desabilitada.",
                                "Games without a compatible module are not registered in Nexus library storage and keep mod operations disabled.",
                            )
                            .into(),
                    },
                ],
                actions: Vec::new(),
            }],
        }],
    };

    let disabled_hint = t.pick(
        "Disponível quando este jogo tiver suporte compatível no Nexus.",
        "Available once this game has a compatible Nexus module.",
    );

    vec![
        mods_cat,
        disabled_category(
            "collections",
            t.pick("Coleções", "Collections"),
            "menu-cube",
            disabled_hint,
        ),
        disabled_category("downloads", "Downloads", "download", disabled_hint),
        disabled_category(
            "order",
            t.pick("Ordem e plugins", "Load order & plugins"),
            "list",
            disabled_hint,
        ),
        disabled_category(
            "profiles",
            t.pick("Perfis e saves", "Profiles & saves"),
            "folder",
            disabled_hint,
        ),
        disabled_category("backup", "Backup", "floppy", disabled_hint),
        disabled_category(
            "diagnostics",
            t.pick("Implantação e logs", "Deploy & logs"),
            "bug",
            disabled_hint,
        ),
        management::hub_category(t, state, account, backup_settings, backup_list),
        diagnostics_tab::usage_category(t),
    ]
}

fn parse_request(params: Value) -> Result<(ServiceContext, ui::Request), RpcError> {
    let host: ServiceContext =
        serde_json::from_value(params.get("host").cloned().unwrap_or(Value::Null))
            .map_err(|_| rpc_code(-32602, "Invalid service context"))?;
    let request: ui::Request =
        serde_json::from_value(params.get("request").cloned().unwrap_or(Value::Null))
            .map_err(|_| rpc_code(-32602, "Invalid native request"))?;
    Ok((host, request))
}
