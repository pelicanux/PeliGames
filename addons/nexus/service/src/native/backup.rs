//! Copies of the managed mods: automatic per game, on disk and as a `.zip`.
use super::{rpc_err, safe_id, Service, UiText};
use crate::commands::api::{self, GameView};
use peligames_addon_kit::native_ui::{Category, Control, Section, SwitchStyle};
use serde_json::{json, Value};

pub(super) fn category(
    t: &UiText,
    game: &GameView,
    backup_settings: &Value,
    backup_list: &Value,
) -> Category {
    Category {
        id: "backup".into(),
        label: "Backup".into(),
        icon: "floppy".into(),
        hint: t.pick(
            "Backup automático individual na pasta do jogo, recuperação em disco e pacotes .zip.",
            "Individual automatic game backup, disk recovery, and .zip archive export/restore.",
        )
        .into(),
        enabled: true,
        hide_header: false,
        sections: sections(t, Some(game), backup_settings, backup_list),
    }
}

pub(super) fn sections(
    t: &UiText,
    game: Option<&GameView>,
    backup_settings: &Value,
    backup_list: &Value,
) -> Vec<Section> {
    let mut controls = Vec::new();
    let per_game = backup_settings
        .get("per_game")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    controls.push(Control::Switch {
        appearance: SwitchStyle::Rail,
        id: "backup.per_game".into(),
        label: t.pick("Backup automático por jogo", "Automatic per-game backup").into(),
        hint: t.pick(
            "Salva snapshots incrementais em cada pasta do jogo para recuperação automática caso você reinstale o sistema.",
            "Saves incremental snapshots per game for automatic recovery after system reinstall.",
        )
        .into(),
        enabled: true,
        checked: per_game,
        on: "true".into(),
        off: "false".into(),
    });

    if let Some(g) = game {
        let entry = backup_list
            .as_array()
            .and_then(|arr| arr.iter().find(|it| it["game_id"].as_str() == Some(&g.id)));
        let game_enabled = entry.and_then(|it| it["enabled"].as_bool()).unwrap_or(false);
        let hint = match entry {
            Some(e) if e["error"].as_str().is_some_and(|s| !s.is_empty()) => {
                e["error"].as_str().unwrap_or("").to_string()
            }
            Some(e) if e["updating"].as_bool() == Some(true) => {
                t.pick("Atualizando cópia de segurança…", "Updating backup…").into()
            }
            Some(e) if e["updated"].is_u64() => t
                .pick(
                    "Cópia de segurança sincronizada na pasta do jogo.",
                    "Safety backup synced inside game folder.",
                )
                .into(),
            _ => t
                .pick(
                    "Mantém cópia de segurança dos arquivos e metadados de mods.",
                    "Maintains a safety snapshot of mod archives and metadata.",
                )
                .into(),
        };
        controls.push(Control::Switch {
            appearance: SwitchStyle::Rail,
            id: format!("backup.game.{}", safe_id(&g.id)),
            label: t.pick("Ativar backup automático neste jogo", "Enable backup for this game").into(),
            hint,
            enabled: true,
            checked: game_enabled,
            on: "true".into(),
            off: "false".into(),
        });
        controls.push(Control::Inline {
            controls: vec![
                Control::Button {
                    id: format!("backup.game_del.{}", safe_id(&g.id)),
                    label: t.pick("Excluir backup deste jogo", "Delete game backup").into(),
                    enabled: game_enabled || entry.is_some(),
                    danger: true,
                    confirmation: Some(
                        t.pick("Excluir a cópia de segurança de mods deste jogo?", "Delete this game's mod backup?")
                            .into(),
                    ),
                },
                Control::Button {
                    id: "backup.recover_dir".into(),
                    label: t.pick("Verificar recuperação em disco nesta pasta", "Scan disk recovery in folder").into(),
                    enabled: !g.directory.is_empty(),
                    danger: false,
                    confirmation: None,
                },
            ],
        });
    } else if let Some(arr) = backup_list.as_array() {
        if !arr.is_empty() {
            for item in arr.iter().take(24) {
                let gid = item["game_id"].as_str().unwrap_or("");
                let gname = item["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(gid);
                let enabled = item["enabled"].as_bool().unwrap_or(false);
                let status = if let Some(err) = item["error"].as_str().filter(|s| !s.is_empty()) {
                    err.to_string()
                } else if item["updating"].as_bool() == Some(true) {
                    t.pick("Atualizando…", "Updating…").into()
                } else if enabled {
                    t.pick("Ativo e atualizado", "Active & updated").into()
                } else {
                    t.pick("Desativado", "Disabled").into()
                };
                controls.push(Control::Row {
                    label: gname.to_string(),
                    text: status,
                    controls: vec![Control::Button {
                        id: format!("backup.game_del.{}", safe_id(gid)),
                        label: t.pick("Excluir", "Delete").into(),
                        enabled: true,
                        danger: true,
                        confirmation: Some(
                            t.pick("Excluir cópia de segurança deste jogo?", "Delete this game's backup?")
                                .into(),
                        ),
                    }],
                });
            }
            controls.push(Control::Button {
                id: "backup.delete_all".into(),
                label: t.pick("Excluir todas as cópias de segurança", "Delete all mod backups").into(),
                enabled: true,
                danger: true,
                confirmation: Some(
                    t.pick(
                        "Excluir todas as cópias de segurança de mods de todos os jogos?",
                        "Delete all mod backups across all games?",
                    )
                    .into(),
                ),
            });
        }
    }

    controls.push(Control::FilePicker {
        id: "backup.export_zip".into(),
        label: t.pick("Exportar backup completo (.zip)", "Export full backup (.zip)").into(),
        hint: t.pick("Escolha uma pasta de destino para salvar o pacote de backup.", "Choose destination folder for backup zip.").into(),
        extensions: vec![],
        directory: true,
        enabled: true,
    });
    controls.push(Control::FilePicker {
        id: "backup.restore_zip".into(),
        label: t.pick("Restaurar backup de um arquivo .zip", "Restore backup from .zip").into(),
        hint: t.pick("Selecione um arquivo .zip de backup de mods exportado pelo PeliGames.", "Choose a PeliGames mod backup .zip archive.").into(),
        extensions: vec!["zip".into()],
        directory: false,
        enabled: true,
    });

    vec![Section {
        title: t.pick("Backup e recuperação", "Backup & recovery").into(),
        columns: false,
        controls,
    }]
}

/// Actions that apply to every game, available without a game in the context.
pub(super) fn handle_action(
    svc: &mut Service,
    id: &str,
    val: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if let Some(sid) = id.strip_prefix("backup.game_del.") {
        let target_gid = svc
            .rt
            .block_on(api::backup_status(None))
            .ok()
            .and_then(|v| {
                v.as_array().and_then(|arr| {
                    arr.iter()
                        .filter_map(|it| it["game_id"].as_str())
                        .find(|gid| safe_id(gid) == sid)
                        .map(str::to_string)
                })
            })
            .unwrap_or_else(|| sid.to_string());
        svc.rt
            .block_on(api::delete_game_backup(&target_gid))
            .map_err(|e| rpc_err(&e))?;
        svc.state.note = Some(
            t.pick("Backup do jogo removido.", "Game backup deleted.")
                .into(),
        );
        return Ok(Some(json!({ "ok": true })));
    }
    match id {
        "backup.delete_all" => {
            svc.rt
                .block_on(api::delete_all_backups())
                .map_err(|e| rpc_err(&e))?;
            svc.state.note = Some(
                t.pick("Todas as cópias de segurança foram excluídas.", "All backups deleted.")
                    .into(),
            );
            Ok(Some(json!({ "ok": true })))
        }
        "backup.per_game" => {
            svc.rt
                .block_on(api::set_backup_settings(val == "true"))
                .map_err(|e| rpc_err(&e))?;
            Ok(Some(json!({ "ok": true })))
        }
        "backup.export_zip" => {
            let msg = svc
                .rt
                .block_on(api::create_backup_zip(val))
                .map_err(|e| rpc_err(&e))?;
            svc.state.note = Some(msg);
            Ok(Some(json!({ "ok": true })))
        }
        "backup.restore_zip" => {
            let msg = svc
                .rt
                .block_on(api::restore_backup_zip(val))
                .map_err(|e| rpc_err(&e))?;
            svc.state.note = Some(msg);
            Ok(Some(json!({ "ok": true })))
        }
        _ => Ok(None),
    }
}

pub(super) fn handle_game_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id.starts_with("backup.game.") {
        svc.rt
            .block_on(api::set_game_backup(game_id, val == "true"))
            .map_err(|e| rpc_err(&e))?;
        return Ok(Some(json!({ "ok": true })));
    }
    match id {
        "backup.recover_dir" => {
            if let Some(g) = svc.rt.block_on(api::get_game(game_id)).map_err(|e| rpc_err(&e))? {
                let msg = svc
                    .rt
                    .block_on(api::recover_from_disk(&g.directory))
                    .map_err(|e| rpc_err(&e))?;
                svc.state.note = Some(msg);
            }
            Ok(Some(json!({ "ok": true })))
        }
        _ => Ok(None),
    }
}
