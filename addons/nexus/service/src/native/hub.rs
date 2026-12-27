//! Hub page of the add-on (`Target::Settings`): what applies to every game.
use super::{backup, connection, site_links, UiState, UiText};
use crate::commands::api::AccountState;
use peligames_addon_kit::native_ui::{Category, Choice, Control, Section};
use serde_json::Value;

pub(super) fn subtab_bar(active: &str, tabs: &[(&str, &str)], id: &str) -> Section {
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

pub(super) fn category(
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
        "backup" => sections.extend(backup::sections(t, None, backup_settings, backup_list)),
        "system" => sections.extend(site_links::sections(t)),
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
