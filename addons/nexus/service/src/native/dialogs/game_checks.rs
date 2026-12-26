//! Game folder checks (unwanted files, script extenders, BSA redirection) & game-specific external tools.
use crate::commands::api::{self, GameView};
use crate::native::{rpc_err, safe_id, state::Subpage, Service, UiText};
use peligames_addon_kit::native_ui::{Control, Section};
use serde_json::{json, Value};
use std::path::Path;

pub(crate) fn sections(t: &UiText, game: &GameView, checks: Option<&Value>) -> Vec<Section> {
    let mut out = Vec::new();
    if let Some(extras) = checks {
        let mut ctrl = Vec::new();
        for ch in extras["checks"].as_array().into_iter().flatten() {
            let kind = ch["kind"].as_str().unwrap_or("");
            let path = ch["path"].as_str().unwrap_or("");
            let hidden = ch["hidden"].as_bool().unwrap_or(false);
            let detail = ch["detail"].as_str().unwrap_or("");
            let recommended = ch["recommended"].as_bool().unwrap_or(false);
            let url = ch["url"].as_str().filter(|u| u.starts_with("https://"));
            let sid = safe_id(path);
            let msg = match kind {
                "unwanted_file" => {
                    if hidden {
                        t.pick("O arquivo foi movido para fora da pasta ativa. Use Restaurar para devolvê-lo.", "The file was set aside. Use Restore to return it to the game folder.").to_string()
                    } else {
                        t.pick("Este arquivo pode conflitar com mods ou sobrescrever mudanças. Deixá-lo de lado é reversível.", "This file may conflict with mods or override changes. You can restore it after setting it aside.").to_string()
                    }
                }
                "large_address" => t
                    .pick(
                        "Requer patch de memória 4GB/LAA.",
                        "4GB/Large Address Aware patch recommended.",
                    )
                    .to_string(),
                "missing_extender" => format!(
                    "{} {detail}",
                    t.pick("Script extender ausente:", "Missing script extender:")
                ),
                "missing_loader" => {
                    format!("{} {detail}", t.pick("Loader ausente:", "Missing loader:"))
                }
                "missing_download" | "missing_nexus_download" => format!(
                    "{} {detail}{}",
                    t.pick("Loader recomendado:", "Recommended loader:"),
                    if recommended {
                        t.pick(" (recomendado)", " (recommended)")
                    } else {
                        ""
                    }
                ),
                _ => t
                    .pick(
                        "Script extender legado encontrado.",
                        "Legacy script extender detected.",
                    )
                    .to_string(),
            };

            let mut btns = Vec::new();
            if kind == "unwanted_file" {
                btns.push(Control::Info {
                    id: format!("checks.aside.info.{sid}"),
                    text: msg.clone(),
                });
                btns.push(Control::Button {
                    id: format!("checks.aside.{}.{}", if hidden { "0" } else { "1" }, sid),
                    label: if hidden {
                        t.pick("Restaurar", "Restore").into()
                    } else {
                        t.pick("Colocar de lado", "Set aside").into()
                    },
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                });
            }
            if kind == "missing_loader" || kind == "missing_download" {
                btns.push(Control::Button {
                    id: if kind == "missing_download" {
                        format!("checks.dl_loader.{sid}")
                    } else {
                        "checks.dl_default".into()
                    },
                    label: t.pick("Baixar loader", "Download loader").into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                });
            }
            if let Some(u) = url {
                if matches!(kind, "missing_extender" | "missing_nexus_download") {
                    btns.push(Control::ToolButton {
                        id: format!("checks.nexus.{sid}"),
                        icon: "hub-download".into(),
                        label: if kind == "missing_extender" {
                            t.pick("Baixar script extender", "Download script extender")
                                .into()
                        } else {
                            format!("{} {path}", t.pick("Baixar", "Download"))
                        },
                        active: false,
                        enabled: !game.running,
                    });
                }
                btns.push(Control::Link {
                    label: t.pick("Página do mod", "Mod page").into(),
                    url: u.to_string(),
                });
            }

            ctrl.push(Control::Row {
                label: path.to_string(),
                text: if kind == "unwanted_file" {
                    if hidden {
                        t.pick("Deixado de lado.", "Set aside.").into()
                    } else {
                        t.pick(
                            "Possível conflito com mods.",
                            "Possible conflict with mods.",
                        )
                        .into()
                    }
                } else {
                    msg
                },
                controls: btns,
            });
        }

        let ext_errs = extras["extender_errors"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if !ext_errs.is_empty() {
            for e in &ext_errs {
                ctrl.push(Control::Text {
                    label: format!(
                        "{} · {}",
                        e["dll"].as_str().unwrap_or("DLL"),
                        e["mod_name"].as_str().unwrap_or("Externo")
                    ),
                    text: e["message"].as_str().unwrap_or("").to_string(),
                });
            }
            let first_log = ext_errs[0]["log"].as_str().unwrap_or("").to_string();
            ctrl.push(Control::Inline {
                controls: vec![
                    Control::Button {
                        id: format!("checks.open_log.{}", safe_id(&first_log)),
                        label: t.pick("Abrir log do extender", "Open extender log").into(),
                        enabled: !first_log.is_empty(),
                        danger: false,
                        confirmation: None,
                    },
                    Control::Button {
                        id: "checks.ignore_ext".into(),
                        label: t.pick("Ignorar avisos", "Ignore warnings").into(),
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    },
                ],
            });
        }

        if let Some(redir) = extras["redirection"].as_bool() {
            ctrl.push(Control::Inline {
                controls: vec![
                    Control::Check {
                        id: "checks.bsa_redir".into(),
                        label: t.pick("Redirecionamento de BSA", "BSA redirection").into(),
                        hint: String::new(),
                        enabled: !game.running,
                        checked: redir,
                    },
                    Control::Info {
                        id: "checks.bsa_redir.info".into(),
                        text: t.pick(
                            "Archive Invalidation dá prioridade aos arquivos soltos dos mods sobre os arquivos BSA do jogo. Ao mudar, o perfil é implantado de novo.",
                            "Archive Invalidation lets loose mod files override the game's BSA archives. Changing it redeploys the active profile.",
                        ).into(),
                    },
                ],
            });
        }

        if !ctrl.is_empty() {
            out.push(Section {
                title: t.pick("Verificações do jogo", "Game checks").into(),
                columns: false,
                controls: ctrl,
            });
        }
    }

    if !game.game_tools.is_empty() {
        let buttons = game
            .game_tools
            .iter()
            .map(|name| Control::Row {
                label: name.clone(),
                text: String::new(),
                controls: vec![Control::ToolButton {
                    id: format!("checks.tool.{}", safe_id(name)),
                    icon: "menu-settings".into(),
                    label: t.pick("Abrir gerenciador", "Open manager").into(),
                    active: false,
                    enabled: !game.running,
                }],
            })
            .collect();
        out.push(Section {
            title: t.pick("Gerenciadores", "Managers").into(),
            columns: false,
            controls: buttons,
        });
    }

    out
}

pub(crate) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == "checks.bsa_redir" {
        svc.rt
            .block_on(api::set_bsa_redirection(game_id, val == "true"))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "checks.ignore_ext" {
        svc.rt
            .block_on(api::ignore_extender_errors(game_id))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "checks.dl_default" {
        svc.rt
            .block_on(api::download_loader(game_id, None))
            .map_err(|e| rpc_err(&e))?;
        svc.state.note = Some(
            t.pick(
                "Loader baixado para instalação na aba Mods.",
                "Loader downloaded to Mods.",
            )
            .into(),
        );
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("checks.dl_loader.") {
        let name = find_check_path(svc, game_id, sid);
        svc.rt
            .block_on(api::download_loader(game_id, name))
            .map_err(|e| rpc_err(&e))?;
        svc.state.note = Some(
            t.pick(
                "Loader baixado para instalação na aba Mods.",
                "Loader downloaded to Mods.",
            )
            .into(),
        );
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(rest) = id.strip_prefix("checks.aside.") {
        if let Some((flag, sid)) = rest.split_once('.') {
            if let Some(path) = find_check_path(svc, game_id, sid) {
                svc.rt
                    .block_on(api::set_game_file_aside(game_id, &path, flag == "1"))
                    .map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("checks.open_log.") {
        if let Ok(extras) = svc.rt.block_on(api::game_checks(game_id)) {
            if let Some(log_path) = extras["extender_errors"]
                .as_array()
                .and_then(|errors| {
                    errors.iter().filter_map(|error| error["log"].as_str()).find(|path| safe_id(path) == sid)
                })
            {
                api::open_file(Path::new(log_path)).map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("checks.nexus.") {
        let checks = svc
            .rt
            .block_on(api::game_checks(game_id))
            .map_err(|e| rpc_err(&e))?;
        let check = checks["checks"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|check| {
                matches!(
                    check["kind"].as_str(),
                    Some("missing_extender" | "missing_nexus_download")
                ) && check["path"]
                    .as_str()
                    .is_some_and(|path| safe_id(path) == sid)
            })
            .ok_or_else(|| rpc_err("Requisito não encontrado."))?;
        let url = check["url"]
            .as_str()
            .filter(|url| url.starts_with("https://"))
            .ok_or_else(|| rpc_err("Link do requisito indisponível."))?;
        let path = check["path"].as_str().unwrap_or_default();
        let notes = check["detail"].as_str().unwrap_or_default();
        let game = svc
            .rt
            .block_on(api::get_game(game_id))
            .map_err(|e| rpc_err(&e))?
            .ok_or_else(|| rpc_err("Jogo não encontrado."))?;
        svc.state.subpage = Some(Subpage::DownloadRequirements {
            title: path.into(),
            domain: super::super::catalog::browse::effective_domain(&game),
            mod_id: 0,
            requirements: json!({"complete": true, "items": [{
                "name": notes.split(" · ").next().filter(|name| !name.is_empty()).unwrap_or(path),
                "kind": "nexus", "url": url, "notes": notes,
            }]}),
        });
        return Ok(Some(json!({"ok": true})));
    }
    if let Some(sid) = id.strip_prefix("checks.tool.") {
        if let Some(g) = svc
            .rt
            .block_on(api::get_game(game_id))
            .map_err(|e| rpc_err(&e))?
        {
            if let Some(tool) = g.game_tools.into_iter().find(|n| safe_id(n) == sid) {
                svc.rt
                    .block_on(api::open_game_tool(game_id, &tool))
                    .map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}

fn find_check_path(svc: &Service, game_id: &str, sid: &str) -> Option<String> {
    let extras = svc.rt.block_on(api::game_checks(game_id)).ok()?;
    extras["checks"].as_array()?.iter().find_map(|c| {
        c["path"]
            .as_str()
            .filter(|p| safe_id(p) == sid)
            .map(str::to_string)
    })
}
