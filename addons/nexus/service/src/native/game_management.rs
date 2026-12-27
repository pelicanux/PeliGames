//! `Gerenciar` category of the game page (`Target::GameMods`).
use super::{connection, hub, rpc_err, Service, UiState, UiText};
use crate::commands::api::{self, AccountState, GameView};
use peligames_addon_kit::native_ui::{Category, Control, Section};
use serde_json::{json, Value};

pub(super) fn category(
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
    let mut sections = vec![hub::subtab_bar(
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

pub(super) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id != "mgmt.reset_game" {
        return Ok(None);
    }
    svc.rt
        .block_on(api::reset_game(game_id))
        .map_err(|e| rpc_err(&e))?;
    svc.state.note = Some(
        t.pick("Mods removidos e arquivos originais restaurados.", "Mods removed and originals restored.")
            .into(),
    );
    Ok(Some(json!({ "ok": true })))
}
