//! Load order of Baldur's Gate 3 (`modsettings.lsx`).
use crate::commands::api::{self, GameView};
use crate::native::{rpc_err, safe_id, state::Subpage, Service, UiText};
use peligames_addon_kit::native_ui::{Choice, Control, Section, Subpage as UiSubpage, SwitchStyle};
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn subpage(t: &UiText, game: &GameView, view: &Value) -> UiSubpage {
    let entries = view["entries"].as_array().cloned().unwrap_or_default();
    let auto_export = view["auto_export"].as_bool().unwrap_or(false);
    let mod_fixer = view["mod_fixer"].as_bool().unwrap_or(false);

    let mut controls = vec![
        Control::Inline {
            controls: vec![
                Control::Button {
                    id: "bg3.import_game".into(),
                    label: t.pick("Importar do jogo", "Import from game").into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                },
                Control::FilePicker {
                    id: "bg3.import_file".into(),
                    label: t
                        .pick("Importar .lsx / .json", "Import .lsx / .json")
                        .into(),
                    hint: String::new(),
                    extensions: vec!["lsx".into(), "json".into()],
                    directory: false,
                    enabled: !game.running,
                },
                Control::Button {
                    id: "bg3.export_game.primary".into(),
                    label: t.pick("Exportar para o jogo", "Export to game").into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                },
                Control::FilePicker {
                    id: "bg3.export_dir".into(),
                    label: t
                        .pick("Exportar .lsx em pasta", "Export .lsx to folder")
                        .into(),
                    hint: String::new(),
                    extensions: Vec::new(),
                    directory: true,
                    enabled: !game.running,
                },
                Control::Button {
                    id: "bg3.open_settings".into(),
                    label: t.pick("Abrir modsettings.lsx", "Open settings file").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
            ],
        },
        Control::Switch {
            appearance: SwitchStyle::Rail,
            id: "bg3.auto_export".into(),
            label: t
                .pick(
                    "Exportar ordem automaticamente ao implantar",
                    "Auto-export load order on deploy",
                )
                .into(),
            hint: String::new(),
            enabled: !game.running,
            checked: auto_export,
            on: "true".into(),
            off: "false".into(),
        },
    ];
    if mod_fixer {
        controls.push(Control::Row {
            label: t.pick("Aviso Mod Fixer", "Mod Fixer notice").into(),
            text: t
                .pick(
                    "Alguns mods podem requerer Mod Fixer neste formato.",
                    "Mod Fixer page on Nexus.",
                )
                .into(),
            controls: vec![Control::Link {
                label: "Mod Fixer".into(),
                url: "https://www.nexusmods.com/baldursgate3/mods/141?tab=description".into(),
            }],
        });
    }

    for (idx, e) in entries.iter().enumerate() {
        let file = e["file"].as_str().unwrap_or("");
        let name = e["name"].as_str().unwrap_or(file);
        let locked = e["locked"].as_bool().unwrap_or(false);
        let managed = e["managed"]
            .as_str()
            .unwrap_or(t.pick("Externo", "External"));
        let sid = safe_id(file);
        let mut btns = Vec::new();
        if !locked {
            if idx > 0 && !entries[idx - 1]["locked"].as_bool().unwrap_or(false) {
                btns.push(Control::Button {
                    id: format!("bg3.up.{sid}"),
                    label: "↑".into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                });
            }
            if idx + 1 < entries.len() {
                btns.push(Control::Button {
                    id: format!("bg3.down.{sid}"),
                    label: "↓".into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                });
            }
        }
        controls.push(Control::Row {
            label: if locked {
                format!("🔒 {name}")
            } else {
                format!("{}. {name}", idx + 1)
            },
            text: format!("{file} · {managed}"),
            controls: btns,
        });
    }

    UiSubpage {
        title: t
            .pick("Ordem de carga (Baldur's Gate 3)", "Load Order")
            .into(),
        subtitle: game.name.clone(),
        breadcrumbs: vec![
            Choice {
                value: "dialog.close".into(),
                label: game.name.clone(),
            },
            Choice {
                value: String::new(),
                label: t.pick("Ordem de carga", "Load order").into(),
            },
        ],
        back_id: "dialog.close".into(),
        back_label: t.pick("Fechar", "Close").into(),
        fullscreen: true,
        sections: vec![Section {
            title: String::new(),
            columns: false,
            controls,
        }],
    }
}

pub(crate) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == "bg3.open" {
        svc.state.subpage = Some(Subpage::LoadOrder);
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "bg3.import_game" || id == "bg3.import_file" {
        let src = if id == "bg3.import_game" { "" } else { val };
        svc.rt
            .block_on(api::import_load_order(game_id, src))
            .map_err(|e| rpc_err(&e))?;
        svc.state.note = Some(t.pick("Ordem importada.", "Load order imported.").into());
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "bg3.export_game.primary" || id == "bg3.export_dir" {
        let target = if id == "bg3.export_game.primary" {
            String::new()
        } else {
            Path::new(val)
                .join("modsettings.lsx")
                .to_string_lossy()
                .into_owned()
        };
        svc.rt
            .block_on(api::export_load_order(game_id, &target))
            .map_err(|e| rpc_err(&e))?;
        svc.state.note = Some(t.pick("Ordem exportada.", "Load order exported.").into());
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "bg3.auto_export" {
        svc.rt
            .block_on(api::set_load_order_auto_export(game_id, val == "true"))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "bg3.open_settings" {
        if let Ok(v) = svc.rt.block_on(api::load_order(game_id)) {
            if let Some(p) = v["settings"].as_str() {
                api::open_file(Path::new(p)).map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id
        .strip_prefix("bg3.up.")
        .or_else(|| id.strip_prefix("bg3.down."))
    {
        let up = id.starts_with("bg3.up.");
        if let Ok(v) = svc.rt.block_on(api::load_order(game_id)) {
            if let Some(entries) = v["entries"].as_array() {
                let mut order: Vec<String> = entries
                    .iter()
                    .filter_map(|e| e["file"].as_str().map(str::to_string))
                    .collect();
                if let Some(idx) = order.iter().position(|f| safe_id(f) == sid) {
                    let tgt = if up {
                        idx.saturating_sub(1)
                    } else {
                        (idx + 1).min(order.len() - 1)
                    };
                    if !entries[tgt]["locked"].as_bool().unwrap_or(false) {
                        order.swap(idx, tgt);
                        svc.rt
                            .block_on(api::set_load_order(game_id, order))
                            .map_err(|e| rpc_err(&e))?;
                    }
                }
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}
