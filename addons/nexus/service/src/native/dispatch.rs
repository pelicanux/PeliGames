//! Sends each action to the module that owns it.
use super::*;

impl Service {
    pub(super) fn run_action(&mut self, req: ui::Request) -> Result<Value, RpcError> {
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
        if let Some(res) = backup::handle_action(self, id, &val, &t)? {
            return Ok(res);
        }
        if let Some(res) = site_links::handle_action(self, id, &t)? {
            return Ok(res);
        }

        let game_id = self
            .rt
            .block_on(api::ensure_game(&req.context))
            .map_err(|e| rpc_err(&e))?
            .ok_or_else(|| rpc_err(t.pick("Jogo não identificado.", "Game not identified.")))?;
        self.sync_active_game(&game_id);

        if let Some(res) = backup::handle_game_action(self, &game_id, id, &val)? {
            return Ok(res);
        }
        if let Some(res) = game_management::handle_action(self, &game_id, id, &t)? {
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
        if let Some(res) = dialogs::plugins::handle_action(self, &game_id, id, &val)? {
            return Ok(res);
        }
        if let Some(res) = dialogs::bg3::handle_action(self, &game_id, id, &val, &t)? {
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
}
