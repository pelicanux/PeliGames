//! `Implantação e logs` + `Como usar` categories: deploy methods, frameworks, game launch, logs & redacted diagnostic report.
use super::{
    dialogs,
    state::{LogTab, Subpage},
    Service, UiState, UiText, rpc_err,
};
use crate::commands::api::{self, GameView};
use crate::commands::nexus_deploy_methods::Method;
use peligames_addon_kit::native_ui::{Category, Choice, Control, Section};
use serde_json::{json, Value};

pub(super) fn diagnostics_category(
    t: &UiText,
    state: &UiState,
    game: &GameView,
    deploy_opts: &[(Method, bool, String)],
) -> Category {
    let mut sections = Vec::new();

    // 1. Deploy method
    let choices: Vec<Choice> = deploy_opts
        .iter()
        .map(|(m, avail, reason)| {
            let val = match m {
                Method::Symlink => "symlink",
                Method::Hardlink => "hardlink",
                Method::Copy => "copy",
                Method::Vfs => "vfs",
            };
            let label = match m {
                Method::Symlink => "Symlink",
                Method::Hardlink => "Hardlink",
                Method::Copy => t.pick("Cópia isolada", "Copy"),
                Method::Vfs => "VFS Overlay",
            };
            Choice {
                value: val.into(),
                label: if *avail {
                    label.into()
                } else {
                    format!("{label} ({})", reason)
                },
            }
        })
        .collect();
    let current_method = match game.deploy_method {
        Method::Symlink => "symlink",
        Method::Hardlink => "hardlink",
        Method::Copy => "copy",
        Method::Vfs => "vfs",
    };

    let mut deploy_controls = Vec::new();
    if !choices.is_empty() {
        deploy_controls.push(Control::Select {
            id: "diag.deploy_method".into(),
            label: t.pick("Método de implantação", "Deployment method").into(),
            value: current_method.into(),
            choices,
            enabled: !game.running,
        });
    }
    sections.push(Section {
        title: t.pick("Implantação", "Deployment").into(),
        columns: false,
        controls: deploy_controls,
    });

    // 3. Launch with mods & custom args
    sections.push(Section {
        title: t.pick("Execução e argumentos", "Launch & arguments").into(),
        columns: false,
        controls: vec![
            Control::Input {
                id: "diag.launch_opts".into(),
                label: t.pick("Argumentos e variáveis ao executar com mods", "Launch args & env overrides").into(),
                placeholder: "-logFile -".into(),
                value: state.launch_draft.clone(),
                submit_label: t.pick("Salvar", "Save").into(),
                enabled: !game.running,
            },
            Control::Row {
                label: t.pick("Iniciar jogo com perfil de mods ativo", "Launch game with active mods").into(),
                text: String::new(),
                controls: vec![if game.running {
                    Control::Button {
                        id: "diag.stop_game".into(),
                        label: t.pick("Encerrar processo", "Stop game").into(),
                        enabled: true,
                        danger: true,
                        confirmation: None,
                    }
                } else {
                    Control::Button {
                        id: "diag.launch_game".into(),
                        label: t.pick("Executar com mods", "Launch with mods").into(),
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    }
                }],
            },
        ],
    });

    // 4. Logs & crash report
    let mut log_controls = vec![
        Control::Text {
            label: t.pick("Diagnóstico", "Diagnostics").into(),
            text: t.pick(
                "Abra o leitor colorido de logs (Atual / Anterior / Carregamento dos mods) ou exporte um relatório filtrado.",
                "Open the color-coded log viewer (Current / Previous / Mod loading logs) or export a privacy-filtered report.",
            )
            .into(),
        },
        Control::Inline {
            controls: vec![
                Control::Button {
                    id: "logs.open".into(),
                    label: t.pick("Abrir janela de Logs", "Open Logs viewer").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "diag.read_loader".into(),
                    label: t.pick("Ler logs de mods", "Read loader logs").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "diag.read_crash".into(),
                    label: t.pick("Logs de travamento", "Crash logs").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "mods.tile.folder".into(),
                    label: t.pick("Abrir pasta dos mods", "Open mods folder").into(),
                    enabled: game.mods_dir.is_some(),
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "diag.export_report".into(),
                    label: t.pick("Exportar relatório", "Export report").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
            ],
        },
    ];
    if let Some(ref path) = state.last_report_path {
        log_controls.push(Control::Path {
            label: t.pick("Relatório salvo em", "Saved report").into(),
            path: path.into(),
        });
    }
    sections.push(Section {
        title: t.pick("Logs e relatórios", "Logs & reports").into(),
        columns: false,
        controls: log_controls,
    });

    Category {
        id: "diagnostics".into(),
        label: t.pick("Implantação e logs", "Deploy & logs").into(),
        icon: "bug".into(),
        hint: t.pick(
            "Escolha o método de implantação e leia logs de execução.",
            "Choose the deployment method and inspect loader logs.",
        )
        .into(),
        enabled: true,
        hide_header: false,
        sections,
    }
}

pub(super) fn usage_category(t: &UiText) -> Category {
    Category {
        id: "usage".into(),
        label: t.pick("Como usar", "How to use").into(),
        icon: "info-title".into(),
        hint: t.pick(
            "Guia rápido do gerenciador Nexus Mods no PeliGames.",
            "Quick guide for Nexus Mods in PeliGames.",
        )
        .into(),
        enabled: true,
        hide_header: false,
        sections: vec![Section {
            title: String::new(),
            columns: false,
            controls: vec![
                Control::Text {
                    label: t.pick("1. Conta opcional", "1. Optional account").into(),
                    text: t.pick(
                        "Mods locais (.zip, .7z, .rar) funcionam sem conta. Para catálogo online, coleções e links nxm://, conecte sua conta em Gerenciar → Conexão.",
                        "Local archives work offline. For catalog, collections, and nxm:// downloads, connect in Manage → Connection.",
                    )
                    .into(),
                },
                Control::Text {
                    label: t.pick("2. Segurança e recuperação", "2. Safety & recovery").into(),
                    text: t.pick(
                        "Cada mudança de mod usa transação atômica com rollback e preserva arquivos originais do jogo. Ative backups por jogo para restaurar tudo após reinstalar o sistema.",
                        "Every change uses atomic transactions with rollback and preserves game originals. Enable per-game backups for one-click disaster recovery.",
                    )
                    .into(),
                },
                Control::Row {
                    label: "Nexus Mods".into(),
                    text: t.pick("Portal da comunidade.", "Community hub.").into(),
                    controls: vec![Control::Link {
                        label: "nexusmods.com".into(),
                        url: "https://www.nexusmods.com".into(),
                    }],
                },
            ],
        }],
    }
}

pub(super) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    match id {
        "diag.deploy_method" => {
            let method = match val {
                "symlink" => Method::Symlink,
                "hardlink" => Method::Hardlink,
                "vfs" => Method::Vfs,
                _ => Method::Copy,
            };
            svc.rt
                .block_on(api::set_deploy_method(game_id, method))
                .map_err(|e| rpc_err(&e))?;
            Ok(Some(json!({ "ok": true })))
        }
        "diag.launch_opts" => {
            let trimmed = val.trim();
            let opts = (!trimmed.is_empty()).then(|| trimmed.to_string());
            svc.rt
                .block_on(api::save_launch_options(game_id, opts.clone()))
                .map_err(|e| rpc_err(&e))?;
            svc.state.launch_draft = val.to_string();
            svc.state.note = Some(t.pick("Opções salvas.", "Options saved.").into());
            Ok(Some(json!({ "ok": true })))
        }
        "diag.launch_game" => {
            svc.rt
                .block_on(api::launch_game(game_id))
                .map_err(|e| rpc_err(&e))?;
            Ok(Some(json!({ "ok": true })))
        }
        "diag.stop_game" => {
            svc.rt
                .block_on(api::stop_game(game_id))
                .map_err(|e| rpc_err(&e))?;
            Ok(Some(json!({ "ok": true })))
        }
        "diag.read_loader" => {
            let content = dialogs::logs::load_content(svc, game_id, &LogTab::Mods);
            svc.state.subpage = Some(Subpage::Logs {
                tab: LogTab::Mods,
                limit_lines: 1000,
                content,
            });
            Ok(Some(json!({ "ok": true })))
        }
        "diag.read_crash" => {
            let log = svc
                .rt
                .block_on(api::read_crash_logs(game_id))
                .map_err(|e| rpc_err(&e))?;
            let content = if log.trim().is_empty() {
                t.pick("Nenhum log de travamento encontrado.", "No crash logs found.")
                    .into()
            } else {
                log
            };
            svc.state.subpage = Some(Subpage::Logs {
                tab: LogTab::Mods,
                limit_lines: 1000,
                content,
            });
            Ok(Some(json!({ "ok": true })))
        }
        "diag.export_report" => {
            let path = svc
                .rt
                .block_on(api::export_report(game_id, "Nexus diagnostic export"))
                .map_err(|e| rpc_err(&e))?;
            svc.state.last_report_path = Some(path.to_string_lossy().into_owned());
            svc.state.note = Some(
                t.pick("Relatório exportado e filtrado.", "Diagnostic report exported.")
                    .into(),
            );
            Ok(Some(json!({ "ok": true })))
        }
        _ => Ok(None),
    }
}
