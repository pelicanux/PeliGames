//! `nxm://` links: the site's download button opens in PeliGames.
use super::{rpc_err, Service, UiText};
use crate::commands::api;
use crate::compat::paths;
use peligames_addon_kit::native_ui::{Control, Section};
use serde_json::{json, Value};

pub(super) fn sections(t: &UiText) -> Vec<Section> {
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

pub(super) fn handle_action(
    svc: &mut Service,
    id: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    if id != "system.register_nxm" {
        return Ok(None);
    }
    svc.rt
        .block_on(api::register_nxm_handler())
        .map_err(|e| rpc_err(&e))?;
    svc.state.note = Some(
        t.pick("Associação nxm:// registrada com sucesso!", "nxm:// handler registered!")
            .into(),
    );
    Ok(Some(json!({ "ok": true })))
}
