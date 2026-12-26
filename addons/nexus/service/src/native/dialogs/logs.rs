//! Logs modal subpage: Atual | Anterior | Carregamento dos mods, open logs folder, clear, load +1000 lines, color-coded LogViewer.
use crate::commands::api::{self, GameView};
use crate::native::{
    Service, UiText, rpc_err,
    state::{LogTab, Subpage},
};
use peligames_addon_kit::native_ui::{Choice, Control, Section, Subpage as UiSubpage};
use serde_json::{Value, json};

pub(crate) fn subpage(
    t: &UiText,
    game: &GameView,
    tab: &LogTab,
    limit_lines: usize,
    content: &str,
) -> UiSubpage {
    let tab_val = match tab {
        LogTab::Current => "current",
        LogTab::Previous => "previous",
        LogTab::Mods => "mods",
    };

    let mut lines: Vec<&str> = content.lines().collect();
    let truncated = lines.len() > limit_lines;
    if truncated {
        let skip = lines.len().saturating_sub(limit_lines);
        lines = lines.into_iter().skip(skip).collect();
    }
    let shown_text = lines.join("\n");

    let mut controls = vec![
        Control::PillTabs {
            id: "logs.tab".into(),
            value: tab_val.into(),
            choices: vec![
                Choice { value: "current".into(), label: t.pick("Atual", "Current").into() },
                Choice { value: "previous".into(), label: t.pick("Anterior", "Previous").into() },
                Choice { value: "mods".into(), label: t.pick("Carregamento dos mods", "Mod loading logs").into() },
            ],
            enabled: true,
        },
        Control::Inline {
            controls: vec![
                Control::Button {
                    id: "logs.open_folder".into(),
                    label: t.pick("Abrir pasta dos logs", "Open logs folder").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "logs.reload".into(),
                    label: t.pick("Atualizar", "Refresh").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "logs.clear".into(),
                    label: t.pick("Limpar logs", "Clear logs").into(),
                    enabled: *tab != LogTab::Mods,
                    danger: true,
                    confirmation: Some(
                        t.pick("Excluir logs atual e anterior deste jogo?", "Delete current and previous logs?").into(),
                    ),
                },
            ],
        },
        Control::LogViewer {
            text: shown_text,
            copy_label: t.pick("Copiar", "Copy").into(),
            more_id: truncated.then(|| "logs.more".into()),
            more_label: truncated.then(|| t.pick("Carregar mais 1.000 linhas", "Load 1,000 more lines").into()),
            empty_text: t.pick("Nenhum log registrado até o momento.", "No logs recorded yet.").into(),
        },
    ];
    if *tab == LogTab::Mods {
        controls.insert(
            2,
            Control::Text {
                label: String::new(),
                text: t.pick(
                    "Logs de loaders (BepInEx, SMAPI, SKSE, UE4SS) e relatórios recentes de crash.",
                    "Mod loader output and recent crash logs.",
                )
                .into(),
            },
        );
    }

    UiSubpage {
        title: t.pick("Logs", "Logs").into(),
        subtitle: game.name.clone(),
        breadcrumbs: vec![
            Choice { value: "dialog.close".into(), label: game.name.clone() },
            Choice { value: String::new(), label: "Logs".into() },
        ],
        back_id: "dialog.close".into(),
        back_label: t.pick("Fechar", "Close").into(),
        fullscreen: false,
        sections: vec![Section { title: String::new(), columns: false, controls }],
    }
}

pub(crate) fn load_content(svc: &Service, game_id: &str, tab: &LogTab) -> String {
    let raw = match tab {
        LogTab::Current => svc.rt.block_on(api::read_game_logs(game_id, false)),
        LogTab::Previous => svc.rt.block_on(api::read_game_logs(game_id, true)),
        LogTab::Mods => {
            let mod_log = svc.rt.block_on(api::read_loader_logs(game_id)).unwrap_or_default();
            let crash = svc.rt.block_on(api::read_crash_logs(game_id)).unwrap_or_default();
            if crash.trim().is_empty() {
                Ok(mod_log)
            } else if mod_log.trim().is_empty() {
                Ok(crash)
            } else {
                Ok(format!("{mod_log}\n{crash}"))
            }
        }
    };
    raw.unwrap_or_else(|e| format!("[ERRO] {e}"))
}

pub(crate) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == "logs.open" {
        let tab = LogTab::Current;
        let content = load_content(svc, game_id, &tab);
        svc.state.subpage = Some(Subpage::Logs {
            tab,
            limit_lines: 1000,
            content,
        });
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "logs.tab" {
        let tab = match val {
            "previous" => LogTab::Previous,
            "mods" => LogTab::Mods,
            _ => LogTab::Current,
        };
        let content = load_content(svc, game_id, &tab);
        svc.state.subpage = Some(Subpage::Logs {
            tab,
            limit_lines: 1000,
            content,
        });
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "logs.reload" {
        if let Some(Subpage::Logs { tab, .. }) = svc.state.subpage.clone() {
            let content = load_content(svc, game_id, &tab);
            if let Some(Subpage::Logs { content: c, .. }) = &mut svc.state.subpage {
                *c = content;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "logs.more" {
        if let Some(Subpage::Logs { limit_lines, .. }) = &mut svc.state.subpage {
            *limit_lines = limit_lines.saturating_add(1000);
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "logs.open_folder" {
        let dir = svc.rt.block_on(api::logs_folder(game_id)).map_err(|e| rpc_err(&e))?;
        api::open_folder(&dir).map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "logs.clear" {
        svc.rt.block_on(api::clear_game_logs(game_id)).map_err(|e| rpc_err(&e))?;
        if let Some(Subpage::Logs { tab, .. }) = svc.state.subpage.clone() {
            let content = load_content(svc, game_id, &tab);
            if let Some(Subpage::Logs { content: c, .. }) = &mut svc.state.subpage {
                *c = content;
            }
        }
        svc.state.note = Some(t.pick("Logs removidos.", "Logs cleared.").into());
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}
