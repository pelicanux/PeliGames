//! Page of a game the add-on has no mod module for.
use super::*;
use crate::commands::nexus_local::ContextSupport;

/// The name the launcher shows, or the best one the folder offers.
pub(super) fn game_name(t: &UiText, context: &ui::Context, support: &ContextSupport) -> String {
    context
        .game_name
        .as_deref()
        .filter(|name| !name.trim().is_empty())
        .or(support.detected_name.as_deref())
        .or_else(|| support.directory.file_name().and_then(|name| name.to_str()))
        .unwrap_or(t.pick("Este jogo", "This game"))
        .to_owned()
}

fn disabled_category(id: &str, label: &str, icon: &str, hint: &str) -> ui::Category {
    ui::Category {
        id: id.into(),
        label: label.into(),
        icon: icon.into(),
        hint: hint.into(),
        enabled: false,
        hide_header: false,
        sections: Vec::new(),
    }
}

pub(super) fn categories(
    t: &UiText,
    account: &api::AccountState,
    game_name: &str,
    directory: &std::path::Path,
) -> Vec<ui::Category> {
    let subtitle = if t.pt {
        format!(
            "{game_name} ainda não tem um módulo de mods compatível no PeliGames. A aba permanece disponível para você acompanhar o suporte; a instalação de mods por este módulo não está habilitada."
        )
    } else {
        format!(
            "{game_name} does not have a compatible mod module in PeliGames yet. The tab remains available to track support; mod installation through this module is disabled."
        )
    };
    let mods_cat = ui::Category {
        id: "mods".into(),
        label: "Mods".into(),
        icon: "mods".into(),
        hint: t
            .pick(
                "Suporte ao Nexus Mods para este jogo.",
                "Nexus Mods support status for this game.",
            )
            .into(),
        enabled: true,
        hide_header: false,
        sections: vec![ui::Section {
            title: String::new(),
            columns: false,
            controls: vec![ui::Control::Callout {
                icon: "info-title".into(),
                title: t
                    .pick(
                        "Jogo sem suporte ao Nexus Mods",
                        "No Nexus Mods module for this game",
                    )
                    .into(),
                subtitle,
                items: vec![
                    ui::CalloutItem {
                        icon: String::new(),
                        title: t.pick("Pasta inspecionada", "Inspected folder").into(),
                        text: directory.display().to_string(),
                    },
                    ui::CalloutItem {
                        icon: String::new(),
                        title: t
                            .pick("Biblioteca Nexus preservada", "Nexus library unchanged")
                            .into(),
                        text: t
                            .pick(
                                "Jogos sem módulo compatível não são adicionados à biblioteca de mods do Nexus e permanecem com a instalação desabilitada.",
                                "Games without a compatible module are not registered in Nexus library storage and keep mod operations disabled.",
                            )
                            .into(),
                    },
                ],
                actions: Vec::new(),
            }],
        }],
    };

    let disabled_hint = t.pick(
        "Disponível quando este jogo tiver suporte compatível no Nexus.",
        "Available once this game has a compatible Nexus module.",
    );

    vec![
        mods_cat,
        disabled_category(
            "collections",
            t.pick("Coleções", "Collections"),
            "menu-cube",
            disabled_hint,
        ),
        disabled_category("downloads", "Downloads", "download", disabled_hint),
        disabled_category(
            "order",
            t.pick("Ordem e plugins", "Load order & plugins"),
            "list",
            disabled_hint,
        ),
        disabled_category(
            "profiles",
            t.pick("Perfis e saves", "Profiles & saves"),
            "folder",
            disabled_hint,
        ),
        disabled_category(
            "diagnostics",
            t.pick("Implantação e logs", "Deploy & logs"),
            "bug",
            disabled_hint,
        ),
        game_management::account_only(t, account),
        diagnostics_tab::usage_category(t),
    ]
}
