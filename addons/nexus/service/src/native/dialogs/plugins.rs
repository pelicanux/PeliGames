//! Plugin load order of the Bethesda games: LOOT rules, groups, ghost and light flags.
use crate::commands::api::{self, GameView};
use crate::native::{rpc_err, safe_id, state::PluginsDraft, Service, UiText};
use peligames_addon_kit::native_ui::{Choice, Control, Section};
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn plugin_sections(
    t: &UiText,
    game: &GameView,
    view: &Value,
    draft: &PluginsDraft,
) -> Vec<Section> {
    let plugins = view["plugins"].as_array().cloned().unwrap_or_default();
    let groups = view["groups"].as_array().cloned().unwrap_or_default();
    let autosort = view["autosort"].as_bool().unwrap_or(false);
    let loot_ready = view["loot"].as_bool().unwrap_or(false);
    let light_sup = view["light"].as_bool().unwrap_or(false);
    let med_sup = view["medium"].as_bool().unwrap_or(false);
    let counts = &view["counts"];
    let limits = &view["limits"];
    let list_path = view["list"].as_str().unwrap_or("");

    let mut controls = vec![
        Control::Text {
            label: String::new(),
            text: t.pick(
                "Plugins da pasta Data na ordem em que o jogo os carrega. Os plugins do próprio jogo ficam sempre ativos.",
                "Plugins in the Data folder in load order. The game's own plugins always stay enabled.",
            ).into(),
        },
        Control::Inline {
            controls: vec![
                Control::Check {
                    id: "plugins.autosort".into(),
                    label: t.pick("Ordenar com LOOT automaticamente", "Automatically sort with LOOT").into(),
                    hint: String::new(),
                    enabled: !game.running,
                    checked: autosort,
                },
                Control::Info {
                    id: "plugins.autosort.info".into(),
                    text: if loot_ready {
                        t.pick(
                            "Ordena os plugins automaticamente ao implantar os mods.",
                            "Automatically sorts plugins when deploying mods.",
                        )
                    } else {
                        t.pick(
                            "Baixe a masterlist do LOOT em Ferramentas para ordenar os plugins.",
                            "Download the LOOT masterlist in Tools to sort plugins.",
                        )
                    }.into(),
                },
                Control::ToolButton {
                    id: "plugins.sort_now.primary".into(),
                    icon: "sliders".into(),
                    label: t.pick("Ordenar agora", "Sort now").into(),
                    active: true,
                    enabled: !game.running && loot_ready,
                },
                Control::ToolButton {
                    id: "plugins.open_list".into(),
                    icon: "menu-document".into(),
                    label: t.pick("Abrir arquivo de ordem", "Open load order file").into(),
                    active: false,
                    enabled: !list_path.is_empty(),
                },
            ],
        },
        Control::Text {
            label: String::new(),
            text: format!(
                "{}: {}/{}{}{}",
                t.pick("Plugins ativos", "Active plugins"),
                counts[0].as_u64().unwrap_or(0),
                limits[0].as_u64().unwrap_or(254),
                if light_sup {
                    format!(" · Light: {}/{}", counts[1].as_u64().unwrap_or(0), limits[1].as_u64().unwrap_or(4096))
                } else {
                    String::new()
                },
                if med_sup {
                    format!(" · Medium: {}/{}", counts[2].as_u64().unwrap_or(0), limits[2].as_u64().unwrap_or(256))
                } else {
                    String::new()
                }
            ),
        },
        Control::Input {
            id: "plugins.search".into(),
            label: String::new(),
            placeholder: t.pick("Buscar plugin", "Search plugins").into(),
            value: draft.query.clone(),
            submit_label: String::new(),
            enabled: true,
        },
    ];

    let q = draft.query.trim().to_ascii_lowercase();
    let other_plugins: Vec<Choice> = plugins
        .iter()
        .filter_map(|p| p["name"].as_str())
        .map(|n| Choice {
            value: n.to_string(),
            label: n.to_string(),
        })
        .collect();
    let group_choices: Vec<Choice> = std::iter::once(Choice {
        value: String::new(),
        label: t.pick("Padrão LOOT", "Default").into(),
    })
    .chain(groups.iter().filter_map(|g| g.as_str()).map(|g| Choice {
        value: g.to_string(),
        label: g.to_string(),
    }))
    .collect();

    let first_card = controls.len();
    for (pos, p) in plugins.iter().enumerate() {
        let name = p["name"].as_str().unwrap_or("");
        if !q.is_empty() && !name.to_ascii_lowercase().contains(&q) {
            continue;
        }
        let sid = safe_id(name);
        let enabled = p["enabled"].as_bool().unwrap_or(false);
        let native = p["native"].as_bool().unwrap_or(false);
        let ghost = p["ghost"].as_bool().unwrap_or(false);
        let light = p["light"].as_bool().unwrap_or(false);
        let light_choice = !p["light_choice"].is_null();
        let managed = p["managed"].as_str();
        let index_str = p["index"].as_str().unwrap_or("—");
        let missing = p["missing"].as_array().map(|a| a.len()).unwrap_or(0);
        let incomp = p["incompatible"].as_array().map(|a| a.len()).unwrap_or(0);
        let dirty = p["dirty"].as_array().map(|a| a.len()).unwrap_or(0);
        let required = p["requires"].as_array().map_or(0, Vec::len);
        let messages = p["messages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|message| message["kind"] != "say")
            .count();
        let warn_cnt = missing + incomp + dirty + required + messages;

        let mut flags = vec![managed
            .unwrap_or(t.pick("Fora do PeliGames", "Outside PeliGames"))
            .to_owned()];
        for (visible, label) in [
            (native, t.pick("do jogo", "built-in")),
            (ghost, "Ghost"),
            (p["master"] == true, "Master"),
            (light, "Light (ESL)"),
            (p["medium"] == true, "Medium"),
            (p["archive"] == true, "BSA"),
        ] {
            if visible {
                flags.push(label.into());
            }
        }
        if let Some(group) = p["group"].as_str().filter(|group| !group.is_empty()) {
            flags.push(format!("{}: {group}", t.pick("Grupo", "Group")));
        }
        if warn_cnt > 0 {
            flags.push(format!("{}: {warn_cnt}", t.pick("Avisos", "Warnings")));
        }
        let expanded = draft.open_plugin.as_deref() == Some(name);
        let mut row_btns = vec![Control::ToolButton {
            id: format!("plugins.expand.{sid}"),
            icon: if expanded { "chevronUp" } else { "chevronDown" }.into(),
            label: if expanded {
                t.pick("Recolher", "Collapse").into()
            } else {
                t.pick("Regras e detalhes", "Rules and details").into()
            },
            active: false,
            enabled: true,
        }];
        if !autosort && !native {
            if pos > 0 && !plugins[pos - 1]["native"].as_bool().unwrap_or(false) {
                row_btns.push(Control::Button {
                    id: format!("order.plugin.up.{sid}"),
                    label: "↑".into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                });
            }
            if plugins
                .get(pos + 1)
                .is_some_and(|next| next["native"] != true)
            {
                row_btns.push(Control::Button {
                    id: format!("order.plugin.down.{sid}"),
                    label: "↓".into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                });
            }
        }
        let header = Control::Item {
            badge: Some(index_str.into()),
            leading: vec![Control::Check {
                id: format!("order.plugin.toggle.{sid}"),
                label: String::new(),
                hint: String::new(),
                enabled: !game.running && !native,
                checked: enabled,
            }],
            title: name.into(),
            subtitle: flags.join(" · "),
            accent: (!enabled).then_some(false),
            actions: row_btns,
            reorder: None,
        };

        let body = if expanded {
            let mut detail_btns = Vec::new();
            let masters: Vec<&str> = p["masters"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if !masters.is_empty() {
                detail_btns.push(Control::Text {
                    label: t.pick("Masters", "Masters").into(),
                    text: masters.join(", "),
                });
            }
            for (field, label) in [
                ("missing", t.pick("Masters ausentes", "Missing masters")),
                ("requires", t.pick("Requisitos", "Requirements")),
                (
                    "incompatible",
                    t.pick("Incompatibilidades", "Incompatibilities"),
                ),
                (
                    "dirty",
                    t.pick("Registros para revisar", "Records to review"),
                ),
            ] {
                let entries: Vec<_> = p[field]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect();
                if !entries.is_empty() {
                    detail_btns.push(Control::Text {
                        label: label.into(),
                        text: entries.join(", "),
                    });
                }
            }
            for msg in p["messages"].as_array().into_iter().flatten() {
                if let Some(txt) = msg["text"].as_str() {
                    detail_btns.push(Control::Text {
                        label: "LOOT".into(),
                        text: txt.to_string(),
                    });
                }
            }
            for rule in p["rules"].as_array().into_iter().flatten() {
                let rkind = rule["kind"].as_str().unwrap_or("after");
                let rplug = rule["plugin"].as_str().unwrap_or("");
                detail_btns.push(Control::Row {
                    label: format!("Regra: {rkind} {rplug}"),
                    text: String::new(),
                    controls: vec![Control::Button {
                        id: format!("plugins.rule_del.{sid}.{rkind}.{}", safe_id(rplug)),
                        label: t.pick("Remover", "Remove").into(),
                        enabled: true,
                        danger: true,
                        confirmation: None,
                    }],
                });
            }
            let targets: Vec<Choice> = std::iter::once(Choice {
                value: String::new(),
                label: t.pick("Escolher plugin alvo...", "Target plugin...").into(),
            })
            .chain(other_plugins.iter().filter(|c| c.value != name).cloned())
            .collect();
            detail_btns.push(Control::Inline {
                controls: vec![
                    Control::Select {
                        id: "plugins.rule_kind".into(),
                        label: t.pick("Tipo de regra", "Rule").into(),
                        value: draft.rule_kind.clone(),
                        choices: vec![
                            Choice {
                                value: "after".into(),
                                label: t.pick("Carregar após", "Load after").into(),
                            },
                            Choice {
                                value: "requires".into(),
                                label: t.pick("Requer", "Requires").into(),
                            },
                            Choice {
                                value: "incompatible".into(),
                                label: t.pick("Incompatível", "Incompatible").into(),
                            },
                        ],
                        enabled: true,
                    },
                    Control::Select {
                        id: "plugins.rule_target".into(),
                        label: t.pick("Alvo", "Target").into(),
                        value: draft.rule_target.clone(),
                        choices: targets,
                        enabled: true,
                    },
                    Control::Button {
                        id: format!("plugins.rule_add.{sid}"),
                        label: t.pick("Adicionar regra", "Add rule").into(),
                        enabled: !draft.rule_target.is_empty(),
                        danger: false,
                        confirmation: None,
                    },
                ],
            });
            detail_btns.push(Control::Select {
                id: format!("plugins.set_group.{sid}"),
                label: t.pick("Grupo LOOT", "LOOT group").into(),
                value: p["group"].as_str().unwrap_or("").to_string(),
                choices: group_choices.clone(),
                enabled: true,
            });
            detail_btns.push(Control::Input {
                id: "plugins.new_group".into(),
                label: t
                    .pick("Criar novo grupo (após default)", "Create LOOT group")
                    .into(),
                placeholder: t.pick("Nome do grupo...", "Group name...").into(),
                value: draft.new_group.clone(),
                submit_label: t.pick("Criar", "Create").into(),
                enabled: true,
            });
            if !native {
                let mut flags = vec![Control::Button {
                    id: format!("plugins.ghost.{sid}.{}", if ghost { "0" } else { "1" }),
                    label: if ghost {
                        t.pick("Desfazer Ghost", "Unghost").into()
                    } else {
                        t.pick("Marcar Ghost", "Ghost").into()
                    },
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                }];
                if light_sup && managed.is_some() {
                    let next_light = if light_choice {
                        "reset"
                    } else if light {
                        "0"
                    } else {
                        "1"
                    };
                    flags.push(Control::Button {
                        id: format!("plugins.light.{sid}.{next_light}"),
                        label: if light_choice {
                            t.pick("Redefinir Light", "Reset Light").into()
                        } else if light {
                            t.pick("Marcar Regular", "Mark Regular").into()
                        } else {
                            t.pick("Marcar Light (ESL)", "Mark Light").into()
                        },
                        enabled: !game.running,
                        danger: false,
                        confirmation: None,
                    });
                }
                detail_btns.push(Control::Inline { controls: flags });
            }
            Some(detail_btns)
        } else {
            None
        };
        controls.push(Control::ExpandableItem {
            id: format!("plugins.card.{sid}"),
            header: Box::new(header),
            body,
        });
    }

    if controls.len() == first_card {
        controls.push(Control::Text {
            label: String::new(),
            text: t
                .pick("Nenhum plugin encontrado.", "No plugins found.")
                .into(),
        });
    }
    vec![Section {
        title: String::new(),
        columns: false,
        controls,
    }]
}

pub(crate) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == "plugins.autosort" {
        svc.rt
            .block_on(api::set_plugin_autosort(game_id, val == "true"))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "plugins.sort_now.primary" {
        svc.rt
            .block_on(api::sort_plugins(game_id))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "plugins.open_list" {
        let view = svc
            .rt
            .block_on(api::plugins(game_id))
            .map_err(|e| rpc_err(&e))?;
        let path = view["list"]
            .as_str()
            .ok_or_else(|| rpc_err("Arquivo de ordem indisponível."))?;
        api::open_file(Path::new(path)).map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "plugins.search" {
        svc.state.plugins.query = val.to_string();
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("plugins.expand.") {
        if let Some(name) = resolve_plugin_name(svc, game_id, sid) {
            let draft = &mut svc.state.plugins;
            draft.open_plugin = (draft.open_plugin.as_deref() != Some(&name)).then_some(name);
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "plugins.rule_kind" {
        svc.state.plugins.rule_kind = val.to_string();
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "plugins.rule_target" {
        svc.state.plugins.rule_target = val.to_string();
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("plugins.rule_add.") {
        let d = &svc.state.plugins;
        if let Some(plugin) = resolve_plugin_name(svc, game_id, sid) {
            svc.rt
                .block_on(api::set_plugin_rule(
                    game_id,
                    &plugin,
                    &d.rule_kind,
                    &d.rule_target,
                    true,
                ))
                .map_err(|e| rpc_err(&e))?;
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(rest) = id.strip_prefix("plugins.rule_del.") {
        let parts: Vec<&str> = rest.splitn(3, '.').collect();
        if parts.len() == 3 {
            if let (Some(p), Some(tgt)) = (
                resolve_plugin_name(svc, game_id, parts[0]),
                resolve_plugin_name(svc, game_id, parts[2]),
            ) {
                svc.rt
                    .block_on(api::set_plugin_rule(game_id, &p, parts[1], &tgt, false))
                    .map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("plugins.set_group.") {
        if let Some(p) = resolve_plugin_name(svc, game_id, sid) {
            let grp = (!val.is_empty()).then(|| val.to_string());
            svc.rt
                .block_on(api::set_plugin_group(game_id, &p, grp))
                .map_err(|e| rpc_err(&e))?;
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "plugins.new_group" {
        svc.rt
            .block_on(api::add_plugin_group(
                game_id,
                val.trim(),
                vec!["default".into()],
            ))
            .map_err(|e| rpc_err(&e))?;
        svc.state.plugins.new_group.clear();
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(rest) = id.strip_prefix("plugins.ghost.") {
        if let Some((sid, flg)) = rest.rsplit_once('.') {
            if let Some(p) = resolve_plugin_name(svc, game_id, sid) {
                svc.rt
                    .block_on(api::set_plugin_ghost(game_id, &p, flg == "1"))
                    .map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(rest) = id.strip_prefix("plugins.light.") {
        if let Some((sid, mode)) = rest.rsplit_once('.') {
            if let Some(p) = resolve_plugin_name(svc, game_id, sid) {
                let flag = match mode {
                    "1" => Some(true),
                    "0" => Some(false),
                    _ => None,
                };
                svc.rt
                    .block_on(api::set_plugin_light(game_id, &p, flag))
                    .map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}

fn resolve_plugin_name(svc: &Service, game_id: &str, sid: &str) -> Option<String> {
    let v = svc.rt.block_on(api::plugins(game_id)).ok()?;
    v["plugins"].as_array()?.iter().find_map(|p| {
        p["name"]
            .as_str()
            .filter(|n| safe_id(n) == sid)
            .map(str::to_string)
    })
}
