//! `Gerenciar` category for both Hub Settings (`Target::Settings`) and Game Details (`Target::GameMods`).
//! Contains the `Conexão` sub-panel alongside Backup/Recovery and System/Game management.
use super::{connection, safe_id, Service, UiState, UiText, rpc_err};
use crate::commands::api::{self, AccountState, GameView};
use crate::compat::paths;
use peligames_addon_kit::native_ui::{Category, Choice, Control, Section, SwitchStyle};
use serde_json::{json, Value};

fn subtab_bar(active: &str, tabs: &[(&str, &str)], id: &str) -> Section {
    Section {
        title: String::new(),
        columns: false,
        controls: vec![Control::PillTabs {
            id: id.into(),
            value: active.into(),
            choices: tabs
                .iter()
                .map(|(tid, label)| Choice {
                    value: (*tid).to_string(),
                    label: (*label).to_string(),
                })
                .collect(),
            enabled: true,
        }],
    }
}

pub(super) fn hub_category(
    t: &UiText,
    state: &UiState,
    account: &AccountState,
    backup_settings: &Value,
    backup_list: &Value,
) -> Category {
    let active = state.hub_subtab.as_str();
    let mut sections = vec![subtab_bar(
        active,
        &[
            ("connection", t.pick("Conexão", "Connection")),
            ("backup", t.pick("Backup e recuperação", "Backup & recovery")),
            ("system", t.pick("Sistema e links NXM", "System & NXM links")),
            ("reset", t.pick("Redefinir", "Reset")),
        ],
        "hub.subtab",
    )];

    match active {
        "backup" => sections.extend(backup_sections(t, None, backup_settings, backup_list)),
        "system" => sections.extend(system_sections(t)),
        "reset" => sections.push(Section {
            title: t.pick("Preferências globais", "Global preferences").into(),
            columns: false,
            controls: vec![Control::Row {
                label: t.pick("Backup dos mods", "Mod backups").into(),
                text: t.pick("Restaura a preferência global de backup e mantém as cópias e escolhas por jogo.",
                    "Restores the global backup preference and keeps existing backups and per-game choices.").into(),
                controls: vec![Control::Button {
                    id: "hub.restore-backup-preference".into(),
                    label: t.pick("Redefinir preferência de backup", "Reset backup preference").into(),
                    enabled: backup_settings["per_game"].as_bool().unwrap_or(false),
                    danger: false,
                    confirmation: Some(t.pick("Restaurar a preferência global de backup?", "Restore the global backup preference?").into()),
                }],
            }],
        }),
        _ => sections.extend(connection::sections(t, account)),
    }

    Category {
        id: "management".into(),
        label: t.pick("Gerenciar", "Manage").into(),
        icon: "settings".into(),
        hint: t.pick(
            "Conexão com o Nexus Mods, backups de mods e associação de links nxm://.",
            "Nexus Mods connection, mod backups, and nxm:// protocol association.",
        )
        .into(),
        enabled: true,
        hide_header: false,
        sections,
    }
}

pub(super) fn game_category(
    t: &UiText,
    state: &UiState,
    account: &AccountState,
    game: &GameView,
) -> Category {
    let active = if state.game_mgmt_subtab == "game" {
        "game"
    } else {
        "connection"
    };
    let mut sections = vec![subtab_bar(
        active,
        &[
            ("connection", t.pick("Conexão", "Connection")),
            ("game", t.pick("Jogo e restauração", "Game & reset")),
        ],
        "mgmt.subtab",
    )];

    match active {
        "game" => {
            sections.push(Section {
                title: t.pick("Identificação do jogo", "Game details").into(),
                columns: false,
                controls: vec![
                    Control::Path {
                        label: t.pick("Pasta do jogo", "Game folder").into(),
                        path: game.directory.clone().into(),
                    },
                    Control::Text {
                        label: t.pick("Módulo / Domínio Nexus", "Module / Nexus domain").into(),
                        text: format!(
                            "{} · {} ({})",
                            if game.nexus_domain.is_empty() {
                                t.pick("Não vinculado (modo genérico)", "Unlinked")
                            } else {
                                &game.nexus_domain
                            },
                            if game.adapter.is_empty() {
                                "padrão"
                            } else {
                                &game.adapter
                            },
                            game.platform
                        ),
                    },
                ],
            });
            sections.push(Section {
                title: t.pick("Manutenção e limpeza", "Maintenance & reset").into(),
                columns: false,
                controls: vec![Control::Row {
                    label: t.pick("Restaurar jogo ao original", "Reset game mods").into(),
                    text: t.pick(
                        "Remove todos os mods implantados, restaura arquivos originais e descarta os arquivos gerenciados deste jogo. Saves do jogador são preservados.",
                        "Removes deployed mods, restores original files, and discards managed archives for this game. Player saves remain untouched.",
                    )
                    .into(),
                    controls: vec![Control::Button {
                        id: "mgmt.reset_game".into(),
                        label: t.pick("Resetar mods deste jogo", "Reset mods for game").into(),
                        enabled: !game.running,
                        danger: true,
                        confirmation: Some(
                            t.pick(
                                "Restaurar os arquivos originais e apagar os mods gerenciados deste jogo?",
                                "Restore original files and remove all managed mods for this game?",
                            )
                            .into(),
                        ),
                    }],
                }],
            });
        }
        _ => sections.extend(connection::sections(t, account)),
    }

    Category {
        id: "management".into(),
        label: t.pick("Gerenciar", "Manage").into(),
        icon: "settings".into(),
        hint: t.pick(
            "Conexão com o Nexus Mods e restauração do jogo.",
            "Nexus Mods connection and game reset.",
        )
        .into(),
        enabled: true,
        hide_header: false,
        sections,
    }
}

pub(super) fn game_backup_category(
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
        sections: backup_sections(t, Some(game), backup_settings, backup_list),
    }
}

fn backup_sections(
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
                let gname = item["game_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(gid);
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

fn system_sections(t: &UiText) -> Vec<Section> {
    let mut controls = Vec::new();
    let registered = api::nxm_handler_registered();
    controls.push(Control::Text {
        label: t.pick("Manipulador nxm://", "nxm:// link handler").into(),
        text: if registered {
            t.pick(
                "Registrado no sistema (botão Download with Manager no navegador abrirá neste add-on).",
                "Registered on system (Download with Manager opens in this add-on).",
            )
            .into()
        } else {
            t.pick(
                "Ainda não registrado — clique abaixo para associar links nxm://.",
                "Not registered yet — click below to associate nxm:// links.",
            )
            .into()
        },
    });
    controls.push(Control::Button {
        id: "system.register_nxm".into(),
        label: t.pick("Registrar manipulador nxm:// agora", "Register nxm:// handler now").into(),
        enabled: true,
        danger: false,
        confirmation: None,
    });
    if let Ok(root) = paths::addon_root() {
        controls.push(Control::Path {
            label: t.pick("Pasta de dados Nexus Mods", "Nexus Mods storage folder").into(),
            path: root,
        });
    }
    vec![Section {
        title: t.pick("Sistema e armazenamento", "System & storage").into(),
        columns: false,
        controls,
    }]
}

pub(super) fn handle_hub_action(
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
        "system.register_nxm" => {
            svc.rt
                .block_on(api::register_nxm_handler())
                .map_err(|e| rpc_err(&e))?;
            svc.state.note = Some(
                t.pick("Associação nxm:// registrada com sucesso!", "nxm:// handler registered!")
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
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if let Some(target) = id.strip_prefix("backup.game.") {
        let _ = target;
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
        "mgmt.reset_game" => {
            svc.rt
                .block_on(api::reset_game(game_id))
                .map_err(|e| rpc_err(&e))?;
            svc.state.note = Some(
                t.pick("Mods removidos e arquivos originais restaurados.", "Mods removed and originals restored.")
                    .into(),
            );
            Ok(Some(json!({ "ok": true })))
        }
        _ => Ok(None),
    }
}
