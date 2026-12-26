//! `Ordem e plugins` category: Bethesda/BG3 plugins, LOOT masterlist sorting, and Archive/PAK deploy order.
use super::{rpc_err, safe_id, Service, UiText};
use crate::commands::api::{self, GameView};
use peligames_addon_kit::native_ui::{Category, Choice, Control, Section};
use serde_json::{json, Value};

#[derive(Default, PartialEq, Eq)]
pub(super) enum Tab {
    #[default]
    Plugins,
    Tools,
}

pub(super) fn category(
    t: &UiText,
    state: &super::UiState,
    game: &GameView,
    plugins: Option<&Value>,
    loot: Option<&Value>,
    archive_order: Option<&Value>,
    checks: Option<&Value>,
) -> Category {
    use super::dialogs;
    let mut tools = dialogs::game_checks::sections(t, game, checks);
    if let Some(loot) = loot.filter(|loot| loot["supported"] == true) {
        tools.push(masterlist(t, game, loot));
    }
    if game.saves_supported {
        tools.push(Section {
            title: t.pick("Saves", "Saves").into(),
            columns: false,
            controls: vec![Control::Inline {
                controls: vec![tool(
                    "saves.open",
                    "floppy",
                    t.pick("Abrir saves", "Open saves"),
                    true,
                )],
            }],
        });
    }
    let has_plugins = matches!(
        game.load_order_kind.as_str(),
        "bethesda" | "baldurs_gate3" | "archive_list"
    );
    let has_tools = !tools.is_empty();
    let show_tools = has_tools && (!has_plugins || state.order_tab == Tab::Tools);
    let mut sections = Vec::new();
    if has_plugins && has_tools {
        sections.push(Section {
            title: String::new(),
            columns: false,
            controls: vec![Control::Segmented {
                id: "order.tab".into(),
                value: if show_tools { "tools" } else { "plugins" }.into(),
                choices: vec![
                    Choice {
                        value: "plugins".into(),
                        label: t.pick("Plugins", "Plugins").into(),
                    },
                    Choice {
                        value: "tools".into(),
                        label: t.pick("Ferramentas", "Tools").into(),
                    },
                ],
            }],
        });
    }
    if show_tools {
        sections.extend(tools);
    } else if game.load_order_kind == "bethesda" {
        if let Some(plugins) = plugins {
            sections.extend(dialogs::order::plugin_sections(
                t,
                game,
                plugins,
                &state.plugins,
            ));
        } else {
            sections.push(unavailable(t));
        }
    } else if game.load_order_kind == "baldurs_gate3" {
        sections.push(Section {
            title: String::new(),
            columns: false,
            controls: vec![Control::Inline {
                controls: vec![tool(
                    "bg3.open",
                    "list",
                    t.pick("Abrir ordem de carga", "Open load order"),
                    !game.running,
                )],
            }],
        });
    } else if let Some(list) = archive_order.and_then(|order| order["archives"].as_array()) {
        sections.push(archives(t, list, game.running));
    } else {
        sections.push(unavailable(t));
    }

    Category {
        id: "order".into(),
        label: t.pick("Ordem e plugins", "Load order & plugins").into(),
        icon: "list".into(),
        hint: String::new(),
        enabled: has_plugins || has_tools,
        hide_header: true,
        sections,
    }
}

fn unavailable(t: &UiText) -> Section {
    Section {
        title: String::new(),
        columns: false,
        controls: vec![Control::Text {
            label: String::new(),
            text: t
                .pick(
                    "Ordem de carga indisponível para este jogo.",
                    "Load order is unavailable for this game.",
                )
                .into(),
        }],
    }
}

fn masterlist(t: &UiText, game: &GameView, loot: &Value) -> Section {
    let label = loot["updated"].as_u64().and_then(|ts| local_date(ts, t.pt));
    let label = label.map_or_else(
        || t.pick("Baixar masterlist", "Download masterlist").into(),
        |date| {
            format!(
                "{} · {date}",
                t.pick("Atualizar masterlist", "Update masterlist")
            )
        },
    );
    Section {
        title: "LOOT".into(),
        columns: false,
        controls: vec![Control::Inline {
            controls: vec![
                tool("order.loot.update", "hub-download", &label, !game.running),
                Control::Info {
                    id: "order.loot.info".into(),
                    text: t.pick(
                        "Baixa a lista de regras e mensagens do LOOT para este jogo. A ordenação automática pode ser ativada na aba Plugins.",
                        "Downloads the LOOT rules and messages for this game. You can enable automatic sorting in Plugins.",
                    ).into(),
                },
            ],
        }],
    }
}

fn local_date(timestamp: u64, portuguese: bool) -> Option<String> {
    let timestamp = libc::time_t::try_from(timestamp).ok()?;
    let mut local = std::mem::MaybeUninit::<libc::tm>::uninit();
    // localtime_r writes the supplied struct when it returns a non-null pointer.
    let local = unsafe {
        if libc::localtime_r(&timestamp, local.as_mut_ptr()).is_null() {
            return None;
        }
        local.assume_init()
    };
    let (day, month, year) = (local.tm_mday, local.tm_mon + 1, local.tm_year + 1900);
    Some(if portuguese {
        format!("{day:02}/{month:02}/{year}")
    } else {
        format!("{month:02}/{day:02}/{year}")
    })
}

fn tool(id: &str, icon: &str, label: &str, enabled: bool) -> Control {
    Control::ToolButton {
        id: id.into(),
        icon: icon.into(),
        label: label.into(),
        active: false,
        enabled,
    }
}

fn archives(t: &UiText, list: &[Value], running: bool) -> Section {
    let mut controls = Vec::new();
    for (i, a) in list.iter().take(48).enumerate() {
        let name = a.as_str().unwrap_or("").to_string();
        let sid = safe_id(&name);
        let mut row = Vec::new();
        if i > 0 {
            row.push(Control::Button {
                id: format!("order.archive.up.{sid}"),
                label: "↑".into(),
                enabled: !running,
                danger: false,
                confirmation: None,
            });
        }
        if i + 1 < list.len() {
            row.push(Control::Button {
                id: format!("order.archive.down.{sid}"),
                label: "↓".into(),
                enabled: !running,
                danger: false,
                confirmation: None,
            });
        }
        controls.push(Control::Row {
            label: name,
            text: format!("#{}", i + 1),
            controls: row,
        });
    }
    Section {
        title: t
            .pick("Ordem de arquivos / PAK", "Archive / PAK priority order")
            .into(),
        columns: false,
        controls,
    }
}

pub(super) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == "order.tab" {
        svc.state.order_tab = match val {
            "plugins" => Tab::Plugins,
            "tools" => Tab::Tools,
            _ => return Err(rpc_err("Aba de ordem inválida.")),
        };
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("order.plugin.toggle.") {
        if let Ok(view) = svc.rt.block_on(api::plugins(game_id)) {
            if let Some(name) = find_by_safe(&view, "plugins", Some("name"), sid) {
                svc.rt
                    .block_on(api::set_plugin_enabled(game_id, &name, val == "true"))
                    .map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("order.plugin.up.") {
        move_plugin(svc, game_id, sid, true)?;
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("order.plugin.down.") {
        move_plugin(svc, game_id, sid, false)?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "order.loot.update" {
        let game_id = game_id.to_owned();
        let job = svc.jobs.start(&svc.rt, move |_| async move {
            api::update_loot(&game_id).await?;
            Ok(json!({ "ok": true }))
        })?;
        return Ok(Some(json!({ "job": job })));
    }
    if let Some(sid) = id.strip_prefix("order.archive.up.") {
        move_archive(svc, game_id, sid, true)?;
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("order.archive.down.") {
        move_archive(svc, game_id, sid, false)?;
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}

fn find_by_safe(view: &Value, array_key: &str, field: Option<&str>, sid: &str) -> Option<String> {
    let arr = view.get(array_key)?.as_array()?;
    for item in arr {
        let s = match field {
            Some(f) => item.get(f)?.as_str()?,
            None => item.as_str()?,
        };
        if safe_id(s) == sid {
            return Some(s.to_string());
        }
    }
    None
}

fn move_plugin(
    svc: &mut Service,
    game_id: &str,
    sid: &str,
    up: bool,
) -> Result<(), peligames_addon_kit::protocol::RpcError> {
    let view = svc
        .rt
        .block_on(api::plugins(game_id))
        .map_err(|e| rpc_err(&e))?;
    let mut names: Vec<String> = view["plugins"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| p["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if let Some(pos) = names.iter().position(|n| safe_id(n) == sid) {
        if up && pos > 0 {
            names.swap(pos, pos - 1);
        } else if !up && pos + 1 < names.len() {
            names.swap(pos, pos + 1);
        }
        svc.rt
            .block_on(api::set_plugin_order(game_id, names))
            .map_err(|e| rpc_err(&e))?;
    }
    Ok(())
}

fn move_archive(
    svc: &mut Service,
    game_id: &str,
    sid: &str,
    up: bool,
) -> Result<(), peligames_addon_kit::protocol::RpcError> {
    let view = svc
        .rt
        .block_on(api::archive_order(game_id))
        .map_err(|e| rpc_err(&e))?;
    let mut names: Vec<String> = view["archives"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| p.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if let Some(pos) = names.iter().position(|n| safe_id(n) == sid) {
        if up && pos > 0 {
            names.swap(pos, pos - 1);
        } else if !up && pos + 1 < names.len() {
            names.swap(pos, pos + 1);
        }
        svc.rt
            .block_on(api::set_archive_order(game_id, names))
            .map_err(|e| rpc_err(&e))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use peligames_addon_kit::native_ui::{self as ui, View};

    #[test]
    fn bethesda_editor_splits_plugins_from_tools_and_uses_real_masterlist_status() {
        let game: GameView = serde_json::from_value(json!({
            "id": "fnv", "name": "Fallout: New Vegas", "directory": "/fixture/game",
            "platform": "proton", "compat_data": "/fixture/prefix", "proton": "",
            "nexus_domain": "newvegas", "adapter": "deployment", "running": false,
            "deploy_method": "copy", "load_order_kind": "bethesda", "saves_supported": true,
            "game_tools": ["FNVEdit", "Wrye Bash", "FNV 4GB Patcher"],
            "mods": [], "detected_mods": [], "frameworks": [],
        }))
        .unwrap();
        let t = UiText::from_lang("pt-BR");
        let mut state = super::super::UiState::default();
        let plugins = json!({
            "plugins": [{"name": "FalloutNV.esm", "enabled": true, "native": true, "index": "00"}],
            "counts": [1, 0, 0], "limits": [255, 4096, 256],
        });
        let checks = json!({"redirection": false, "checks": [{
            "kind": "unwanted_file", "path": "Data/FalloutNV_lang.esp",
        }]});
        let build = |state: &super::super::UiState, loot: &Value| {
            let view = View {
                title: "Nexus Mods".into(),
                notice: None,
                refresh_ms: None,
                select_category: None,
                subpage: None,
                categories: vec![category(
                    &t,
                    state,
                    &game,
                    Some(&plugins),
                    Some(loot),
                    None,
                    Some(&checks),
                )],
            };
            ui::validate(&view).unwrap();
            serde_json::to_string(&view).unwrap()
        };
        let missing = json!({"supported": true, "updated": null});
        let editor = build(&state, &missing);
        assert!(editor.contains("plugins.autosort") && editor.contains("FalloutNV.esm"));
        assert!(!editor.contains("FNVEdit"));
        state.order_tab = Tab::Tools;
        let tools = build(&state, &missing);
        for expected in [
            "Baixar masterlist",
            "FNVEdit",
            "saves.open",
            "checks.bsa_redir",
            "\"kind\":\"info\"",
        ] {
            assert!(tools.contains(expected), "{expected}");
        }
        assert!(!tools.contains("plugins.autosort"));
        assert!(build(
            &state,
            &json!({"supported": true, "updated": 1760000000_u64})
        )
        .contains("Atualizar masterlist · "));
    }
}
