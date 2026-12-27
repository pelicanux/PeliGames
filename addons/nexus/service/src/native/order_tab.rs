//! `Ordem e plugins` category: Bethesda/BG3 plugins, LOOT masterlist sorting, and Archive/PAK deploy order.
use super::{local_time, rpc_err, safe_id, Service, UiText};
use crate::commands::api::{self, GameView};
use peligames_addon_kit::native_ui::{Category, Choice, Control, Section};
use serde_json::{json, Value};
use std::path::Path;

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
            sections.extend(dialogs::plugins::plugin_sections(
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
    } else if let Some(order) = archive_order {
        sections.push(archives(t, order, game.running));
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
    let label = loot["updated"].as_u64().and_then(|ts| local_time::date(ts, t.pt));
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

fn tool(id: &str, icon: &str, label: &str, enabled: bool) -> Control {
    Control::ToolButton {
        id: id.into(),
        icon: icon.into(),
        label: label.into(),
        active: false,
        enabled,
    }
}

/// Fallout 76 BA2 list, in the order written to the Custom INI.
fn archives(t: &UiText, order: &Value, running: bool) -> Section {
    let entries = order["entries"].as_array().map_or(&[][..], Vec::as_slice);
    let mut controls = vec![Control::Inline {
        controls: vec![
            tool(
                "order.archive.open",
                "logs",
                t.pick("Abrir arquivo de ordem", "Open load order file"),
                order["ini"].as_str().is_some_and(|path| Path::new(path).is_file()),
            ),
            Control::Info {
                id: "order.archive.info".into(),
                text: t.pick(
                    "Ordem de [Archive] sResourceArchive2List no Fallout76Custom.ini, como a extensão “BA2 Archive Load Order” do Vortex. Arquivos mais abaixo sobrescrevem os de cima. A ordem fica salva no perfil e é reaplicada a cada implantação; arquivos novos de mods entram no início.",
                    "Order of [Archive] sResourceArchive2List in Fallout76Custom.ini, like the Vortex extension “BA2 Archive Load Order”. Archives further down override those above. The order is saved in the profile and reapplied on every deployment; new mod archives go to the start.",
                ).into(),
            },
        ],
    }];
    if entries.is_empty() {
        controls.push(Control::Text {
            label: String::new(),
            text: t.pick(
                "Nenhum arquivo BA2 na lista. Instale e ative mods com arquivos .ba2.",
                "No BA2 archive in the list. Install and enable mods with .ba2 files.",
            ).into(),
        });
    }
    for (index, entry) in entries.iter().enumerate() {
        let name = entry["name"].as_str().unwrap_or("");
        let owner = entry["managed"]
            .as_str()
            .unwrap_or(t.pick("Manual / desconhecido", "Manual / unknown"));
        // The position keeps names that differ only in symbols from sharing an id.
        let key = format!("{index}.{}", safe_id(name));
        let button = |direction: &str, label: &str| Control::Button {
            id: format!("order.archive.{direction}.{key}"),
            label: label.into(),
            enabled: !running,
            danger: false,
            confirmation: None,
        };
        let mut row = Vec::new();
        if index > 0 {
            row.push(button("up", "↑"));
        }
        if index + 1 < entries.len() {
            row.push(button("down", "↓"));
        }
        controls.push(Control::Row {
            label: name.into(),
            text: format!("#{} · {owner}", index + 1),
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

/// The complete list with one archive moved, or nothing when the row no longer
/// matches the list on disk or is already at its limit.
fn moved_archive(order: &Value, key: &str, up: bool) -> Option<Vec<String>> {
    let mut names: Vec<String> = order["entries"]
        .as_array()?
        .iter()
        .filter_map(|entry| entry["name"].as_str().map(str::to_owned))
        .collect();
    let (index, sid) = key.split_once('.')?;
    let index: usize = index.parse().ok()?;
    names.get(index).filter(|name| safe_id(name) == sid)?;
    let other = if up { index.checked_sub(1)? } else { index + 1 };
    if other >= names.len() {
        return None;
    }
    names.swap(index, other);
    Some(names)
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
            if let Some(name) = find_plugin(&view, sid) {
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
    if id == "order.archive.open" {
        let order = svc.rt.block_on(api::archive_order(game_id)).map_err(|e| rpc_err(&e))?;
        let ini = order["ini"].as_str().ok_or_else(|| rpc_err("Arquivo de ordem indisponível."))?;
        api::open_file(Path::new(ini)).map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    let archive = id
        .strip_prefix("order.archive.up.")
        .map(|key| (key, true))
        .or_else(|| id.strip_prefix("order.archive.down.").map(|key| (key, false)));
    if let Some((key, up)) = archive {
        let order = svc.rt.block_on(api::archive_order(game_id)).map_err(|e| rpc_err(&e))?;
        if let Some(names) = moved_archive(&order, key, up) {
            svc.rt.block_on(api::set_archive_order(game_id, names)).map_err(|e| rpc_err(&e))?;
        }
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}

fn find_plugin(view: &Value, sid: &str) -> Option<String> {
    view["plugins"]
        .as_array()?
        .iter()
        .filter_map(|plugin| plugin["name"].as_str())
        .find(|name| safe_id(name) == sid)
        .map(str::to_owned)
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

    #[test]
    fn archive_order_shows_owners_and_moves_neighbours() {
        let game: GameView = serde_json::from_value(json!({
            "id": "f76", "name": "Fallout 76", "directory": "/fixture/game",
            "platform": "proton", "compat_data": "/fixture/prefix", "proton": "",
            "nexus_domain": "fallout76", "adapter": "deployment", "running": false,
            "deploy_method": "copy", "load_order_kind": "archive_list", "saves_supported": false,
            "game_tools": [], "mods": [], "detected_mods": [], "frameworks": [],
        }))
        .unwrap();
        let t = UiText::from_lang("pt-BR");
        let state = super::super::UiState::default();
        let sections = |game: &GameView, order: &Value| {
            let category = category(&t, &state, game, None, None, Some(order), None);
            let view = View {
                title: "Nexus Mods".into(),
                notice: None,
                refresh_ms: None,
                select_category: None,
                subpage: None,
                categories: vec![category],
            };
            ui::validate(&view).unwrap();
            serde_json::to_value(&view.categories[0].sections).unwrap()
        };
        // More rows than the old cut, and two names that share the same safe id.
        let mut entries = vec![
            json!({"name": "My Mod.ba2", "managed": "Better Inventory"}),
            json!({"name": "My_Mod.ba2", "managed": null}),
        ];
        entries.extend((0..60).map(|n| json!({"name": format!("Extra{n}.ba2"), "managed": null})));
        let order = json!({"entries": entries, "ini": "/fixture/missing/Fallout76Custom.ini"});
        let shown = sections(&game, &order);
        let rows: Vec<&Value> = shown[0]["controls"].as_array().unwrap().iter().filter(|c| c["kind"] == "row").collect();
        assert_eq!(rows.len(), 62);
        assert_eq!((&rows[0]["label"], &rows[0]["text"]), (&json!("My Mod.ba2"), &json!("#1 · Better Inventory")));
        assert_eq!(rows[1]["text"], "#2 · Manual / desconhecido");
        let buttons = |row: &Value| -> Vec<String> {
            row["controls"].as_array().unwrap().iter().map(|b| b["id"].as_str().unwrap().to_owned()).collect()
        };
        assert_eq!(buttons(rows[0]), ["order.archive.down.0.My_Mod.ba2"]);
        assert_eq!(buttons(rows[1]), ["order.archive.up.1.My_Mod.ba2", "order.archive.down.1.My_Mod.ba2"]);
        assert_eq!(buttons(rows[61]), ["order.archive.up.61.Extra59.ba2"]);

        let moved = moved_archive(&order, "1.My_Mod.ba2", true).unwrap();
        assert_eq!(moved[..3], ["My_Mod.ba2", "My Mod.ba2", "Extra0.ba2"]);
        assert_eq!(moved.len(), 62);
        assert!(moved_archive(&order, "0.My_Mod.ba2", true).is_none());
        assert!(moved_archive(&order, "61.Extra59.ba2", false).is_none());
        assert!(moved_archive(&order, "1.Extra0.ba2", true).is_none(), "stale row");

        let empty = sections(&game, &json!({"entries": [], "ini": "/fixture/x.ini"}));
        assert!(empty.to_string().contains("Nenhum arquivo BA2 na lista"));
        let mut running = game.clone();
        running.running = true;
        let locked = sections(&running, &order);
        assert!(!locked.to_string().contains("\"enabled\":true"));
    }
}
