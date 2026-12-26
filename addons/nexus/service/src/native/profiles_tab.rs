//! `Perfis e saves` category: user mod profiles and savegame inspection / plugin sync.
use super::{Service, UiState, UiText, rpc_err, safe_id};
use crate::commands::api::{self, GameView};
use peligames_addon_kit::native_ui::{Category, Choice, Control, Section};
use serde_json::{json, Value};

pub(super) fn category(
    t: &UiText,
    state: &UiState,
    game: &GameView,
    profiles: Option<&Value>,
    saves: Option<&Value>,
) -> Category {
    let mut sections = Vec::new();
    let profile_items = profiles.and_then(|v| v.as_array());

    if let Some(list) = profile_items {
        let mut active_id = String::new();
        let mut choices = Vec::new();
        for p in list {
            let pid = p["id"].as_str().unwrap_or("").to_string();
            let pname = p["name"].as_str().unwrap_or("Perfil").to_string();
            if p["active"].as_bool().unwrap_or(false) {
                active_id = pid.clone();
            }
            choices.push(Choice {
                value: pid,
                label: pname,
            });
        }
        let mut p_controls = Vec::new();
        if !choices.is_empty() {
            p_controls.push(Control::Select {
                id: "profiles.switch".into(),
                label: t.pick("Perfil ativo", "Active profile").into(),
                value: active_id.clone(),
                choices,
                enabled: true,
            });
        }
        p_controls.push(Control::Input {
            id: "profiles.create".into(),
            label: t.pick("Criar novo perfil", "Create new profile").into(),
            placeholder: t.pick("Nome do perfil...", "Profile name...").into(),
            value: state.profile_name_draft.clone(),
            submit_label: t.pick("Criar", "Create").into(),
            enabled: true,
        });
        if list.len() > 1 && !active_id.is_empty() {
            p_controls.push(Control::Button {
                id: format!("profiles.delete.{}", safe_id(&active_id)),
                label: t.pick("Excluir perfil selecionado", "Delete active profile").into(),
                enabled: true,
                danger: true,
                confirmation: Some(
                    t.pick("Excluir este perfil de mods?", "Delete this mod profile?")
                        .into(),
                ),
            });
        }
        p_controls.push(Control::Inline {
            controls: vec![
                Control::Button {
                    id: "profiles.open".into(),
                    label: t.pick("Gerenciador completo de perfis", "Open Profiles manager").into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "saves.open".into(),
                    label: t.pick("Inspecionar saves e capturas", "Open Saves inspector").into(),
                    enabled: game.saves_supported,
                    danger: false,
                    confirmation: None,
                },
            ],
        });
        sections.push(Section {
            title: t.pick("Perfis de mods", "Mod profiles").into(),
            columns: false,
            controls: p_controls,
        });
    }

    if let Some(sv) = saves {
        if let Some(arr) = sv.get("saves").and_then(Value::as_array) {
            let mut s_controls = Vec::new();
            for s in arr.iter().take(20) {
                let file = s["file"].as_str().unwrap_or("").to_string();
                let char_name = s["character"].as_str().unwrap_or(&file).to_string();
                let missing = s["missing"]
                    .as_array()
                    .map(|a| a.len())
                    .unwrap_or(0);
                s_controls.push(Control::Row {
                    label: char_name,
                    text: format!(
                        "{file} · {}",
                        if missing > 0 {
                            format!("{missing} {}", t.pick("plugins ausentes", "missing plugins"))
                        } else {
                            t.pick("todos os plugins presentes", "all plugins present").into()
                        }
                    ),
                    controls: vec![Control::Button {
                        id: format!("saves.restore.{}", safe_id(&file)),
                        label: t.pick("Sincronizar plugins", "Sync plugins").into(),
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    }],
                });
            }
            if !s_controls.is_empty() {
                sections.push(Section {
                    title: t.pick("Saves do jogo", "Game saves").into(),
                    columns: false,
                    controls: s_controls,
                });
            }
        }
    }

    let enabled = !sections.is_empty();
    if !enabled {
        sections.push(Section {
            title: String::new(),
            columns: false,
            controls: vec![Control::Text {
                label: t.pick("Perfis", "Profiles").into(),
                text: t.pick("Perfis disponíveis ao instalar mods.", "Profiles available once mods are configured.").into(),
            }],
        });
    }

    Category {
        id: "profiles".into(),
        label: t.pick("Perfis e saves", "Profiles & saves").into(),
        icon: "folder".into(),
        hint: t.pick(
            "Alterne entre listas de mods separadas e compare plugins com saves.",
            "Switch isolated mod profiles and match plugins with save files.",
        )
        .into(),
        enabled,
        hide_header: false,
        sections,
    }
}

pub(super) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == "profiles.switch" {
        svc.rt
            .block_on(api::switch_user_profile(game_id, val))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "profiles.create" {
        svc.rt
            .block_on(api::create_user_profile(game_id, val, false))
            .map_err(|e| rpc_err(&e))?;
        svc.state.profile_name_draft.clear();
        svc.state.note = Some(t.pick("Perfil criado.", "Profile created.").into());
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(pid) = id.strip_prefix("profiles.delete.") {
        svc.rt
            .block_on(api::delete_user_profile(game_id, pid))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("saves.restore.") {
        if let Ok(sv) = svc.rt.block_on(api::saves(game_id)) {
            if let Some(arr) = sv.get("saves").and_then(Value::as_array) {
                if let Some(file) = arr
                    .iter()
                    .filter_map(|s| s["file"].as_str())
                    .find(|f| safe_id(f) == sid)
                {
                    svc.rt
                        .block_on(api::restore_save_plugins(game_id, file))
                        .map_err(|e| rpc_err(&e))?;
                    svc.state.note = Some(t.pick("Plugins restaurados pelo save.", "Plugins synced from save.").into());
                }
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}
