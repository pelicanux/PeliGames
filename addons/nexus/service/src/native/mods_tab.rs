//! Installed Mods dashboard: Split (search + numbered Item cards + Toolbar batch bar | stacked Catálogo Nexus + Mod Local + tools), plus ModInspector/FOMOD/ManualRoot.
use super::{
    state::Subpage,
    Service, UiState, UiText, rpc_err, safe_id,
};
use crate::commands::api::{self, GameView};
use peligames_addon_kit::native_ui::{ActionTile, Category, Control, ReorderItem, Section, SwitchStyle};
use serde_json::{Value, json};
use std::path::Path;

pub(crate) fn category(
    t: &UiText,
    state: &UiState,
    game: &GameView,
) -> Category {
    let main_controls = if game.mods.is_empty() {
        vec![Control::EmptyState {
            title: t.pick("Nenhum mod instalado", "No mods installed").into(),
            subtitle: t
                .pick(
                    "Procure no catálogo do Nexus ou instale um arquivo baixado.",
                    "Browse the Nexus catalog or install a downloaded archive.",
                )
                .into(),
            actions: shortcut_tiles(t, game),
        }]
    } else {
        let supported = !game.adapter.is_empty();
        let mut left_col = Vec::new();
        left_col.push(batch_bar(t, state, game, supported));
        if state.mod_search_open || !state.mod_filter.is_empty() {
            left_col.push(Control::Input {
                id: "mods.filter".into(),
                label: String::new(),
                placeholder: t.pick("Buscar mod instalado", "Search installed mods").into(),
                value: state.mod_filter.clone(),
                submit_label: String::new(),
                enabled: true,
            });
        }

        let q = state.mod_filter.trim().to_ascii_lowercase();
        let mut shown = 0usize;
        let mut mod_rows = Vec::new();
        for (idx, m) in game.mods.iter().enumerate() {
            if !q.is_empty() && !m.name.to_ascii_lowercase().contains(&q) {
                continue;
            }
            shown += 1;
            let sid = safe_id(&m.id);
            let mb = m.size as f64 / 1_048_576.;
            let src = if m.domain.is_some() { "Nexus Mods · " } else { "" };
            let ver = if m.version.is_empty() {
                String::new()
            } else {
                format!("v{} · ", m.version)
            };
            let desc = format!("{ver}{src}{mb:.1} MB");

            let leading = if state.selecting_mods {
                vec![Control::Check {
                    id: format!("mods.pick.{sid}"),
                    label: String::new(),
                    hint: String::new(),
                    checked: state.selected_mods.contains(&m.id),
                    enabled: !game.running,
                }]
            } else {
                Vec::new()
            };

            let mut actions = vec![Control::IconButton {
                id: format!("mods.info.{sid}"),
                icon: "library-info".into(),
                label: t.pick("Requisitos e detalhes", "Requirements & details").into(),
                enabled: true,
                danger: false,
                confirmation: None,
            }];
            if m.installed {
                actions.push(Control::Switch {
                    appearance: SwitchStyle::Rail,
                    id: format!("mods.toggle.{sid}"),
                    label: String::new(),
                    hint: String::new(),
                    enabled: !game.running && supported,
                    checked: m.enabled,
                    on: "true".into(),
                    off: "false".into(),
                });
            } else {
                actions.push(Control::Button {
                    id: format!("mods.install.{sid}"),
                    label: t.pick("Instalar", "Install").into(),
                    enabled: !game.running,
                    danger: false,
                    confirmation: None,
                });
            }

            mod_rows.push(Control::Item {
                badge: Some((idx + 1).to_string()),
                leading,
                title: m.name.clone(),
                subtitle: desc,
                accent: if !m.installed || !m.enabled { Some(false) } else { None },
                actions,
                reorder: (!game.running && !state.selecting_mods).then(|| ReorderItem {
                    action: "mods.reorder".into(),
                    group: "mods".into(),
                    value: sid.clone(),
                }),
            });
        }

        if shown == 0 {
            mod_rows.push(Control::Text {
                label: String::new(),
                text: t.pick(
                    "Nenhum mod instalado corresponde ao filtro.",
                    "No installed mod matches the search.",
                )
                .into(),
            });
        }

        left_col.push(Control::ScrollList {
            id: "mods.list".into(),
            max_height: 327,
            items: mod_rows,
        });

        vec![Control::Split {
            left_percent: 78,
            left: left_col,
            right: right_management_controls(t, game),
        }]
    };

    Category {
        id: "mods".into(),
        label: "Mods".into(),
        icon: "mods".into(),
        hint: t.pick(
            "Gerencie mods instalados, ordem, FOMOD e acesso rápido ao catálogo Nexus.",
            "Manage installed mods, load priority, FOMOD installers, and the Nexus catalog.",
        )
        .into(),
        enabled: true,
        hide_header: true,
        sections: vec![Section {
            title: String::new(),
            columns: false,
            controls: main_controls,
        }],
    }
}

fn batch_bar(t: &UiText, state: &UiState, game: &GameView, supported: bool) -> Control {
    let mut controls = Vec::new();
    let count = state.selected_mods.len();
    controls.push(Control::Button {
        id: "mods.batch.toggle".into(),
        label: if state.selecting_mods {
            t.pick("Cancelar", "Cancel").into()
        } else {
            t.pick("Selecionar vários", "Select multiple").into()
        },
        enabled: !game.running,
        danger: false,
        confirmation: None,
    });
    if state.selecting_mods {
        controls.push(Control::Button {
            id: "mods.batch.all".into(),
            label: t.pick("Selecionar todos", "Select all").into(),
            enabled: !game.running,
            danger: false,
            confirmation: None,
        });
        controls.push(Control::IconButton {
            id: "mods.batch.enable".into(),
            icon: "connection-chainLinked".into(),
            label: t.pick("Ativar selecionados", "Enable selected").into(),
            enabled: count > 0 && !game.running && supported,
            danger: false,
            confirmation: None,
        });
        controls.push(Control::IconButton {
            id: "mods.batch.disable".into(),
            icon: "connection-chainBroken".into(),
            label: t.pick("Desativar selecionados", "Disable selected").into(),
            enabled: count > 0 && !game.running && supported,
            danger: false,
            confirmation: None,
        });
        controls.push(Control::IconButton {
            id: "mods.batch.remove".into(),
            icon: "library-trash".into(),
            label: t.pick("Remover selecionados", "Remove selected").into(),
            enabled: count > 0 && !game.running,
            danger: true,
            confirmation: Some(
                t.pick("Remover todos os mods selecionados?", "Remove all selected mods?").into(),
            ),
        });
    }
    controls.push(Control::ToolButton {
        id: "mods.search.toggle".into(),
        icon: "search".into(),
        label: t.pick("Buscar", "Search").into(),
        active: state.mod_search_open || !state.mod_filter.is_empty(),
        enabled: true,
    });

    let text = if state.selecting_mods {
        if count == 1 {
            t.pick("1 selecionado", "1 selected").into()
        } else {
            format!("{count} {}", t.pick("selecionados", "selected"))
        }
    } else {
        t.pick(
            "Selecione mods para ativar, desativar ou excluir em lote.",
            "Select mods to enable, disable, or delete in batch.",
        )
        .into()
    };

    Control::Toolbar { text, controls }
}

fn shortcut_tiles(t: &UiText, game: &GameView) -> Vec<ActionTile> {
    let catalog_id = if game.mods.is_empty() {
        "mods.tile.catalog.empty"
    } else {
        "mods.tile.catalog"
    };
    vec![
        ActionTile {
            id: catalog_id.into(),
            label: t.pick("Catálogo Nexus", "Nexus catalog").into(),
            icon: "hub-puzzle".into(),
            enabled: !game.running,
            highlight: true,
            extensions: Vec::new(),
        },
        ActionTile {
            id: "mods.import".into(),
            label: t.pick("Mod Local", "Local Mod").into(),
            icon: "plusCircle".into(),
            enabled: !game.running,
            highlight: false,
            extensions: vec![
                "zip".into(),
                "7z".into(),
                "rar".into(),
                "fbmod".into(),
                "pak".into(),
                "dll".into(),
            ],
        },
    ]
}

fn right_management_controls(t: &UiText, game: &GameView) -> Vec<Control> {
    vec![Control::TileGrid {
        stack: true,
        tiles: shortcut_tiles(t, game),
    }]
}

pub(crate) fn handle_action(
    svc: &mut Service,
    game_id: &str,
    id: &str,
    val: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id == "mods.tile.catalog" || id == "mods.tile.catalog.empty" || id == "mods.tile.catalog.primary" {
        svc.state.subpage = Some(Subpage::Catalog);
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "mods.tile.folder" {
        if let Some(g) = svc.rt.block_on(api::get_game(game_id)).map_err(|e| rpc_err(&e))? {
            let folder = g
                .mods_dir
                .or_else(|| g.mods.first().and_then(|m| Path::new(&m.archive).parent().map(|p| p.to_string_lossy().into_owned())));
            if let Some(f) = folder {
                api::open_folder(Path::new(&f)).map_err(|e| rpc_err(&e))?;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "mods.filter" {
        svc.state.mod_filter = val.to_string();
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "mods.search.toggle" {
        svc.state.mod_search_open = !svc.state.mod_search_open;
        if !svc.state.mod_search_open {
            svc.state.mod_filter.clear();
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "mods.import" {
        svc.rt.block_on(api::import_archive(game_id, val)).map_err(|e| rpc_err(&e))?;
        svc.state.note = Some(t.pick("Arquivo importado para a biblioteca.", "Archive imported.").into());
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "mods.batch.toggle" {
        svc.state.selecting_mods = !svc.state.selecting_mods;
        svc.state.selected_mods.clear();
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "mods.batch.all" {
        if let Some(g) = svc.rt.block_on(api::get_game(game_id)).map_err(|e| rpc_err(&e))? {
            let q = svc.state.mod_filter.trim().to_ascii_lowercase();
            svc.state.selected_mods = g
                .mods
                .into_iter()
                .filter(|m| q.is_empty() || m.name.to_ascii_lowercase().contains(&q))
                .map(|m| m.id)
                .collect();
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if matches!(id, "mods.batch.enable" | "mods.batch.disable" | "mods.batch.remove") {
        let targets: Vec<String> = svc.state.selected_mods.iter().cloned().collect();
        for mid in targets {
            if id == "mods.batch.remove" {
                svc.rt.block_on(api::remove_mod(game_id, &mid)).map_err(|e| rpc_err(&e))?;
            } else {
                svc.rt
                    .block_on(api::set_mod_enabled(game_id, &mid, id == "mods.batch.enable"))
                    .map_err(|e| rpc_err(&e))?;
            }
        }
        svc.state.selected_mods.clear();
        svc.state.selecting_mods = false;
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("mods.pick.") {
        if let Some(g) = svc.rt.block_on(api::get_game(game_id)).map_err(|e| rpc_err(&e))? {
            if let Some(m) = g.mods.into_iter().find(|m| safe_id(&m.id) == sid) {
                if val == "true" {
                    svc.state.selected_mods.insert(m.id);
                } else {
                    svc.state.selected_mods.remove(&m.id);
                }
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("mods.info.") {
        if let Some(g) = svc.rt.block_on(api::get_game(game_id)).map_err(|e| rpc_err(&e))? {
            if let Some(m) = g.mods.into_iter().find(|m| safe_id(&m.id) == sid) {
                svc.state.subpage = Some(Subpage::ModInspector { mod_id: m.id });
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("mods.toggle.") {
        if let Some(mid) = resolve_mod_id(svc, game_id, sid) {
            let game_id = game_id.to_owned();
            let enabled = val == "true";
            return super::deployment_job::start(svc, false, async move {
                api::set_mod_enabled(&game_id, &mid, enabled).await
            });
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if let Some(sid) = id.strip_prefix("mods.enable_req.") {
        if let Some(mid) = resolve_mod_id(svc, game_id, sid) {
            svc.rt.block_on(api::set_mod_enabled(game_id, &mid, true)).map_err(|e| rpc_err(&e))?;
        }
        return Ok(Some(json!({ "ok": true })));
    }
    if id == "mods.reorder" {
        let Some(game) = svc.rt.block_on(api::get_game(game_id)).map_err(|e| rpc_err(&e))? else {
            return Ok(Some(json!({ "ok": true })));
        };
        let order: Vec<String> = game.mods.iter().map(|m| safe_id(&m.id)).collect();
        let Some((from, to)) = reorder_move(&order, val).filter(|(from, to)| from != to) else {
            return Ok(Some(json!({ "ok": true })));
        };
        let (game_id, mod_id) = (game_id.to_owned(), game.mods[from].id.clone());
        let label = t.pick("Salvando ordem dos mods…", "Saving mod order…");
        return super::deployment_job::start_labelled(svc, label, async move {
            // One position at a time: the first refusal keeps the steps already made.
            for _ in 0..from.abs_diff(to) {
                api::move_mod(&game_id, &mod_id, to < from).await?;
            }
            Ok(())
        });
    }
    if let Some(sid) = id.strip_prefix("mods.remove.") {
        if let Some(mid) = resolve_mod_id(svc, game_id, sid) {
            svc.rt.block_on(api::remove_mod(game_id, &mid)).map_err(|e| rpc_err(&e))?;
            if matches!(&svc.state.subpage, Some(Subpage::ModInspector { mod_id }) if mod_id == &mid) {
                svc.state.subpage = None;
            }
        }
        return Ok(Some(json!({ "ok": true })));
    }
    Ok(None)
}

/// Current and final positions asked for by a row drop (`source:target:before|after`)
/// or by the keyboard (`source:up|down`), always over the complete list.
fn reorder_move(order: &[String], value: &str) -> Option<(usize, usize)> {
    let position = |id: &str| order.iter().position(|item| item == id);
    let mut parts = value.split(':');
    let from = position(parts.next()?)?;
    let to = match (parts.next()?, parts.next(), parts.next()) {
        ("up", None, None) => from.saturating_sub(1),
        ("down", None, None) => from + 1,
        (target, Some(side @ ("before" | "after")), None) => {
            let slot = position(target)? + usize::from(side == "after");
            slot - usize::from(from < slot)
        }
        _ => return None,
    };
    Some((from, to.min(order.len() - 1)))
}

pub(crate) fn resolve_mod_id(svc: &Service, game_id: &str, sid: &str) -> Option<String> {
    let g = svc.rt.block_on(api::get_game(game_id)).ok().flatten()?;
    g.mods
        .into_iter()
        .find(|m| safe_id(&m.id) == sid || m.id == sid)
        .map(|m| m.id)
}

#[cfg(test)]
mod tests {
    use super::reorder_move;

    #[test]
    fn row_moves_match_the_drop_side_and_stay_inside_the_list() {
        let order: Vec<String> = ["a", "b", "c", "d"].map(String::from).into();
        for (value, expected) in [
            ("a:c:before", Some((0, 1))),
            ("a:c:after", Some((0, 2))),
            ("d:b:before", Some((3, 1))),
            ("d:b:after", Some((3, 2))),
            ("a:d:after", Some((0, 3))),
            ("d:a:before", Some((3, 0))),
            // Dropping beside itself or beside the neighbour already there changes nothing.
            ("b:b:before", Some((1, 1))),
            ("b:b:after", Some((1, 1))),
            ("b:c:before", Some((1, 1))),
            ("b:a:after", Some((1, 1))),
            ("a:up", Some((0, 0))),
            ("b:up", Some((1, 0))),
            ("c:down", Some((2, 3))),
            ("d:down", Some((3, 3))),
            ("x:down", None),
            ("a:x:after", None),
            ("a:b", None),
            ("a:b:middle", None),
            ("a:b:after:c", None),
        ] {
            assert_eq!(reorder_move(&order, value), expected, "{value}");
        }
    }
}
