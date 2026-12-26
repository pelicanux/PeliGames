//! Nexus Mods OAuth & session storage section — embedded inside `Gerenciar` in both Hub and Game Details.
use super::{Service, UiText, rpc_err};
use crate::commands::api::{self, AccountState};
use peligames_addon_kit::native_ui::{Control, Section, SwitchStyle};
use serde_json::{json, Value};

pub(super) fn sections(t: &UiText, account: &AccountState) -> Vec<Section> {
    let mut controls = Vec::new();
    let status_text = if let Some(acc) = &account.account {
        let tier = if acc.is_premium {
            t.pick("Conta Premium (download direto habilitado)", "Premium account (direct download enabled)")
        } else {
            t.pick("Conta gratuita (links nxm:// / navegador)", "Free account (nxm:// / browser links)")
        };
        format!("{} · {}", acc.name, tier)
    } else if account.pending {
        t.pick(
            "Aguardando autorização no navegador… Conclua o login na aba aberta.",
            "Waiting for browser authorization… Finish signing in on the open tab.",
        )
        .into()
    } else {
        t.pick(
            "Desconectado — mods locais continuam funcionando normalmente.",
            "Disconnected — local mods continue working normally.",
        )
        .into()
    };

    controls.push(Control::Text {
        label: t.pick("Conta Nexus Mods", "Nexus Mods account").into(),
        text: status_text,
    });
    if let Some(ref kerr) = account.keyring_error {
        controls.push(Control::Text {
            label: t.pick("Chaveiro do sistema", "System keyring").into(),
            text: kerr.clone(),
        });
    }

    let mut actions = Vec::new();
    if account.account.is_none() {
        if account.pending {
            actions.push(Control::Button {
                id: "conn.refresh".into(),
                label: t.pick("Verificar login", "Check sign-in").into(),
                enabled: true,
                danger: false,
                confirmation: None,
            });
            actions.push(Control::Button {
                id: "conn.cancel".into(),
                label: t.pick("Cancelar login", "Cancel sign-in").into(),
                enabled: true,
                danger: false,
                confirmation: None,
            });
        } else {
            actions.push(Control::Button {
                id: "conn.login".into(),
                label: t.pick("Conectar pelo navegador (OAuth)", "Connect via browser (OAuth)").into(),
                enabled: true,
                danger: false,
                confirmation: None,
            });
        }
    } else {
        actions.push(Control::Button {
            id: "conn.refresh".into(),
            label: t.pick("Atualizar status", "Refresh status").into(),
            enabled: true,
            danger: false,
            confirmation: None,
        });
        actions.push(Control::Button {
            id: "conn.disconnect".into(),
            label: t.pick("Desconectar", "Disconnect").into(),
            enabled: true,
            danger: true,
            confirmation: Some(
                t.pick(
                    "Remover as credenciais do Nexus Mods deste dispositivo?",
                    "Remove Nexus Mods credentials from this device?",
                )
                .into(),
            ),
        });
    }

    controls.push(Control::Row {
        label: t.pick("Ações da conta", "Account actions").into(),
        text: t.pick(
            "Autenticação segura PKCE pelo navegador do sistema (nenhuma senha armazenada no launcher).",
            "Secure browser PKCE authentication (no password stored in launcher).",
        )
        .into(),
        controls: actions,
    });

    let can_switch_storage = account.account.is_none() && !account.pending && !account.in_use;
    controls.push(Control::Switch {
        appearance: SwitchStyle::Rail,
        id: "conn.storage.temporary".into(),
        label: t.pick("Sessão temporária em memória", "Temporary in-memory session").into(),
        hint: if can_switch_storage {
            t.pick(
                "Ative apenas se não houver chaveiro (secret-tool/libsecret) desbloqueado no sistema.",
                "Enable only if your system lacks an unlocked keyring (secret-tool/libsecret).",
            )
            .into()
        } else {
            t.pick(
                "Desconecte a conta antes de alterar o modo de armazenamento da sessão.",
                "Disconnect your account before changing session storage mode.",
            )
            .into()
        },
        enabled: can_switch_storage,
        checked: account.temporary,
        on: "true".into(),
        off: "false".into(),
    });

    controls.push(Control::Row {
        label: t.pick("Nexus Mods", "Nexus Mods").into(),
        text: t.pick("Portal oficial e configurações da conta.", "Official website and account settings.").into(),
        controls: vec![Control::Link {
            label: t.pick("Abrir nexusmods.com", "Open nexusmods.com").into(),
            url: "https://www.nexusmods.com".into(),
        }],
    });

    vec![Section {
        title: t.pick("Conexão Nexus Mods", "Nexus Mods Connection").into(),
        columns: false,
        controls,
    }]
}

pub(crate) enum AccountGateScope {
    Catalog,
    Collections,
}

pub(crate) fn account_gate_callout(
    t: &UiText,
    account: &AccountState,
    game_name: &str,
    scope: AccountGateScope,
) -> Control {
    if account.pending {
        let pending_subtitle = match scope {
            AccountGateScope::Catalog => t.pick(
                "Conclua a autorização do PeliGames na aba aberta do seu navegador. Assim que você confirmar, o catálogo online será carregado automaticamente.",
                "Finish authorizing PeliGames in your open browser tab. Once confirmed, the online catalog will load here automatically.",
            ),
            AccountGateScope::Collections => t.pick(
                "Conclua a autorização do PeliGames na aba aberta do seu navegador. Assim que você confirmar, você já poderá carregar e instalar coleções aqui.",
                "Finish authorizing PeliGames in your open browser tab. Once confirmed, you can load and install collections here.",
            ),
        };
        return Control::Callout {
            icon: "connection-chainLinked".into(),
            title: t
                .pick("Aguardando login no navegador…", "Waiting for browser sign-in…")
                .into(),
            subtitle: pending_subtitle.into(),
            items: Vec::new(),
            actions: vec![
                Control::Button {
                    id: "conn.refresh.primary".into(),
                    label: t
                        .pick("Já autorizei · Verificar login", "Already authorized · Check sign-in")
                        .into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "conn.cancel".into(),
                    label: t.pick("Cancelar login", "Cancel sign-in").into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                },
            ],
        };
    }

    let mut subtitle = match scope {
        AccountGateScope::Catalog => {
            if t.pt {
                format!(
                    "Para explorar, pesquisar e baixar mods online para {game_name} diretamente pelo PeliGames, é necessário conectar uma conta do Nexus Mods."
                )
            } else {
                format!(
                    "To browse, search, and download online mods for {game_name} directly in PeliGames, you need to connect a Nexus Mods account."
                )
            }
        }
        AccountGateScope::Collections => {
            if t.pt {
                format!(
                    "Para carregar, inspecionar e instalar coleções online para {game_name} diretamente pelo PeliGames, é necessário conectar uma conta do Nexus Mods."
                )
            } else {
                format!(
                    "To load, inspect, and install online collections for {game_name} directly in PeliGames, you need to connect a Nexus Mods account."
                )
            }
        }
    };
    if let Some(ref kerr) = account.keyring_error {
        subtitle.push_str(&format!("\n\n{kerr}"));
    }

    Control::Callout {
        icon: "connection-chainLinked".into(),
        title: t
            .pick("Conecte sua conta do Nexus Mods", "Connect your Nexus Mods account")
            .into(),
        subtitle,
        items: Vec::new(),
        actions: vec![
            Control::Button {
                id: "conn.login.primary".into(),
                label: t
                    .pick("Fazer login no navegador", "Sign in via browser")
                    .into(),
                enabled: true,
                danger: false,
                confirmation: None,
            },
            Control::Link {
                label: t
                    .pick("Criar conta no Nexus Mods", "Create Nexus Mods account")
                    .into(),
                url: "https://users.nexusmods.com/register".into(),
            },
        ],
    }
}

pub(super) fn handle_action(
    svc: &mut Service,
    id: &str,
    val: &str,
    lang: &str,
    t: &UiText,
) -> Result<Option<Value>, peligames_addon_kit::protocol::RpcError> {
    match id {
        "conn.login" | "conn.login.primary" => {
            let url = svc
                .rt
                .block_on(api::start_oauth(lang))
                .map_err(|e| rpc_err(&e))?;
            svc.state.note = Some(
                t.pick(
                    "Autorize o PeliGames na aba do navegador e volte aqui.",
                    "Authorize PeliGames in your browser tab and return here.",
                )
                .into(),
            );
            Ok(Some(json!({ "ok": true, "open_url": url })))
        }
        "conn.cancel" => {
            svc.rt.block_on(api::cancel_oauth());
            Ok(Some(json!({ "ok": true })))
        }
        "conn.disconnect" => {
            svc.rt
                .block_on(api::disconnect_oauth())
                .map_err(|e| rpc_err(&e))?;
            Ok(Some(json!({ "ok": true })))
        }
        "conn.refresh" | "conn.refresh.primary" => {
            let _ = svc.rt.block_on(api::refresh_account_state());
            Ok(Some(json!({ "ok": true })))
        }
        "conn.storage.temporary" => {
            api::set_temporary_storage(val == "true").map_err(|e| rpc_err(&e))?;
            Ok(Some(json!({ "ok": true })))
        }
        _ => Ok(None),
    }
}
