//! Per-service credential storage. Temporary sessions never call the disk-backed provider, which is
//! the keyring of the system or, where there is none that works, the encrypted `vault`.
use super::vault::Vault;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[derive(Default)]
struct Store {
    temporary: bool,
    used: BTreeSet<String>,
    values: BTreeMap<String, String>,
}
static STORES: Mutex<BTreeMap<String, Arc<Mutex<Store>>>> = Mutex::new(BTreeMap::new());
fn store_for(service: &str) -> Result<Arc<Mutex<Store>>, String> {
    valid_group(service)?;
    Ok(STORES
        .lock()
        .map_err(|_| "Armazenamento de sessões indisponível.")?
        .entry(service.into())
        .or_default()
        .clone())
}
fn group(service: &str) -> Result<&'static str, String> {
    match service {
        "discord-oauth-session" => Ok("discord"),
        "matrix-community-chat" | "matrix-rtc-crypto-store" => Ok("matrix"),
        _ => Err("Serviço de credenciais desconhecido.".into()),
    }
}
fn valid_group(service: &str) -> Result<(), String> {
    if matches!(service, "discord" | "matrix") {
        Ok(())
    } else {
        Err("Serviço de conexão desconhecido.".into())
    }
}
#[derive(Serialize)]
pub struct StorageStatus {
    pub temporary: bool,
    pub in_use: bool,
}
fn change(store: &mut Store, temporary: bool) -> Result<(), String> {
    if store.temporary != temporary && !store.used.is_empty() {
        return Err("Desconecte esta conta antes de alterar como a sessão é guardada.".into());
    }
    if store.temporary != temporary {
        store.values.clear();
    }
    store.temporary = temporary;
    Ok(())
}
pub async fn connection_storage_status(service: String) -> Result<StorageStatus, String> {
    tokio::task::spawn_blocking(move || {
        let slot = store_for(&service)?;
        let store = slot
            .lock()
            .map_err(|_| "Armazenamento de sessões indisponível.")?;
        Ok(StorageStatus {
            temporary: store.temporary,
            in_use: !store.used.is_empty(),
        })
    })
    .await
    .map_err(|_| "Não foi possível consultar o modo da conexão.".to_string())?
}
pub async fn set_connection_temporary(
    service: String,
    temporary: bool,
) -> Result<StorageStatus, String> {
    tokio::task::spawn_blocking(move || {
        let slot = store_for(&service)?;
        let mut store = slot
            .lock()
            .map_err(|_| "Armazenamento de sessões indisponível.")?;
        change(&mut store, temporary)?;
        Ok(StorageStatus {
            temporary: store.temporary,
            in_use: !store.used.is_empty(),
        })
    })
    .await
    .map_err(|_| "Não foi possível alterar o modo da conexão.".to_string())?
}
fn access(
    store: &mut Store,
    action: &str,
    key: Option<&str>,
    service: &str,
    system: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<Option<String>, String> {
    if !matches!(action, "lookup" | "store" | "clear") {
        return Err("Operação de credencial inválida.".into());
    }
    if action == "store" && key.is_none_or(|value| value.len() > 65536) {
        return Err("Credencial inválida ou muito longa.".into());
    }
    let result = if store.temporary {
        match action {
            "lookup" => store.values.get(service).cloned(),
            "store" => {
                store.values.insert(service.into(), key.unwrap().into());
                None
            }
            "clear" => {
                store.values.remove(service);
                None
            }
            _ => unreachable!(),
        }
    } else {
        system()?
    };
    if service != "matrix-rtc-crypto-store"
        && (action == "store" || (action == "lookup" && result.is_some()))
    {
        store.used.insert(service.into());
    }
    if action == "clear" {
        store.used.remove(service);
    }
    Ok(result)
}
pub fn temporary(service: &str) -> Result<bool, String> {
    let slot = store_for(service)?;
    let result = slot
        .lock()
        .map_err(|_| "Armazenamento de sessões indisponível.")?
        .temporary;
    Ok(result)
}
pub fn credential(
    action: &str,
    key: Option<&str>,
    service: &str,
    system: impl FnOnce() -> Result<Option<String>, String>,
) -> Result<Option<String>, String> {
    let group = group(service)?;
    let slot = store_for(group)?;
    let mut store = slot
        .lock()
        .map_err(|_| "Armazenamento de sessões indisponível.")?;
    access(&mut store, action, key, service, system)
}
pub fn credential_for(
    action: &str,
    key: Option<&str>,
    service: &str,
    label: &str,
) -> Result<Option<String>, String> {
    credential(action, key, service, || {
        persistent(&Vault::here()?, action, key, service, || {
            keyring(action, key, service, label)
        })
    })
}
/// Why the keyring did not do what was asked.
enum Refusal {
    /// There is none in this computer.
    Missing,
    Failed(String),
}
impl From<&str> for Refusal {
    fn from(message: &str) -> Self {
        Self::Failed(message.into())
    }
}
fn persistent(
    vault: &Vault,
    action: &str,
    key: Option<&str>,
    service: &str,
    keyring: impl FnOnce() -> Result<Option<String>, Refusal>,
) -> Result<Option<String>, String> {
    match action {
        // It is only there when the keyring could not keep it.
        "lookup" => match vault.read(service)? {
            Some(kept) => Ok(Some(kept)),
            None => match keyring() {
                Ok(found) => Ok(found),
                Err(Refusal::Missing) => Ok(None),
                Err(Refusal::Failed(error)) => Err(error),
            },
        },
        "store" => match keyring() {
            Ok(_) => vault.forget(service).map(|_| None),
            Err(_) => vault.keep(service, key.unwrap_or_default()).map(|()| None),
        },
        _ => {
            let kept = vault.forget(service)?;
            match keyring() {
                Err(Refusal::Failed(error)) if !kept => Err(error),
                _ => Ok(None),
            }
        }
    }
}
fn keyring(
    action: &str,
    key: Option<&str>,
    service: &str,
    label: &str,
) -> Result<Option<String>, Refusal> {
    let mut command = Command::new("secret-tool");
    command.arg(action);
    command
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("LD_PRELOAD");
    if action == "store" {
        command.arg(format!("--label={label}"));
    }
    command
        .args([
            "application",
            super::credential_application(),
            "service",
            service,
        ])
        .stdin(if key.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|_| Refusal::Missing)?;
    if let Some(key) = key {
        let written = child
            .stdin
            .take()
            .ok_or("Chaveiro indisponível.")?
            .write_all(key.as_bytes());
        if written.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Não foi possível enviar a chave ao chaveiro.".into());
        }
    }
    let stdout = child.stdout.take().ok_or("Chaveiro indisponível.")?;
    let output_task = std::thread::spawn(move || {
        let mut output = String::new();
        stdout
            .take(65537)
            .read_to_string(&mut output)
            .map(|_| output)
    });
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < Duration::from_secs(60) => {
                std::thread::sleep(Duration::from_millis(50))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(
                    "O chaveiro não respondeu. Desbloqueie o chaveiro e tente novamente.".into(),
                );
            }
        }
    };
    let output = output_task
        .join()
        .map_err(|_| "Não foi possível ler o chaveiro.")?
        .map_err(|_| "Não foi possível ler o chaveiro.")?;
    if output.len() > 65536 {
        return Err("Credencial excedeu o limite do chaveiro.".into());
    }
    let mut diagnostic = Vec::new();
    if let Some(stderr) = child.stderr.take() {
        let _ = stderr.take(4096).read_to_end(&mut diagnostic);
    }
    credential_result(action, status.code(), output, &diagnostic)
}
/// What `secret-tool` says where no program offers a keyring.
const MISSING: [&str; 3] =
    ["DBus.Error.ServiceUnknown", "Cannot autolaunch D-Bus", "org.freedesktop.secrets was not provided"];
fn credential_result(
    action: &str,
    code: Option<i32>,
    output: String,
    diagnostic: &[u8],
) -> Result<Option<String>, Refusal> {
    if code != Some(0) {
        if matches!(action, "lookup" | "clear")
            && code == Some(1)
            && output.is_empty()
            && diagnostic.is_empty()
        {
            return Ok(None);
        }
        let said = String::from_utf8_lossy(diagnostic);
        if MISSING.iter().any(|one| said.contains(one)) {
            return Err(Refusal::Missing);
        }
        return Err("Não foi possível concluir a operação no chaveiro. Verifique se ele está disponível e desbloqueado.".into());
    }
    if action == "lookup" {
        Ok(Some(output.trim().to_string()))
    } else {
        Ok(None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_secrets_rotate_clear_and_never_reach_persistent_provider() {
        let mut store = Store::default();
        change(&mut store, true).unwrap();
        let no_disk = || -> Result<Option<String>, String> {
            panic!("temporary credentials must never access persistent storage")
        };
        assert_eq!(
            access(&mut store, "lookup", None, "discord-oauth-session", no_disk).unwrap(),
            None
        );
        access(
            &mut store,
            "store",
            Some("first"),
            "discord-oauth-session",
            no_disk,
        )
        .unwrap();
        access(
            &mut store,
            "store",
            Some("rotated"),
            "discord-oauth-session",
            no_disk,
        )
        .unwrap();
        assert_eq!(
            access(&mut store, "lookup", None, "discord-oauth-session", no_disk)
                .unwrap()
                .as_deref(),
            Some("rotated")
        );
        assert!(change(&mut store, false).is_err());
        access(&mut store, "clear", None, "discord-oauth-session", no_disk).unwrap();
        assert!(
            access(&mut store, "lookup", None, "discord-oauth-session", no_disk)
                .unwrap()
                .is_none()
        );
        change(&mut store, false).unwrap();
        assert!(Store::default().values.is_empty());
    }
    #[test]
    fn temporary_services_are_isolated_and_crypto_is_cleared_on_mode_change() {
        let mut store = Store::default();
        change(&mut store, true).unwrap();
        let no_disk =
            || -> Result<Option<String>, String> { panic!("persistent storage accessed") };
        access(
            &mut store,
            "store",
            Some("crypto"),
            "matrix-rtc-crypto-store",
            no_disk,
        )
        .unwrap();
        assert!(
            access(&mut store, "lookup", None, "matrix-community-chat", no_disk)
                .unwrap()
                .is_none()
        );
        change(&mut store, false).unwrap();
        assert!(store.values.is_empty());
        change(&mut store, true).unwrap();
        assert!(
            access(
                &mut store,
                "lookup",
                None,
                "matrix-rtc-crypto-store",
                no_disk
            )
            .unwrap()
            .is_none()
        );
    }
    #[test]
    fn without_a_keyring_the_login_goes_to_the_vault_and_back_once_there_is_one() {
        let vault = crate::connections::vault::tests::vault("fallback");
        let service = "discord-oauth-session";
        let ask = |action, key, keyring: Result<Option<String>, Refusal>| {
            persistent(&vault, action, key, service, || keyring)
        };
        let missing = || Err(Refusal::Missing);
        let locked = || Err(Refusal::from("locked"));
        assert_eq!(ask("lookup", None, missing()), Ok(None));
        assert!(ask("lookup", None, locked()).is_err(), "the login may be there");
        assert_eq!(ask("store", Some("first"), missing()), Ok(None));
        assert_eq!(ask("lookup", None, missing()).unwrap().as_deref(), Some("first"));
        assert_eq!(ask("store", Some("second"), locked()), Ok(None));
        assert_eq!(ask("lookup", None, locked()).unwrap().as_deref(), Some("second"));
        assert_eq!(ask("clear", None, locked()), Ok(None));
        assert!(ask("clear", None, locked()).is_err());
        assert_eq!(ask("store", Some("third"), missing()), Ok(None));
        assert_eq!(ask("store", Some("fourth"), Ok(None)), Ok(None));
        assert_eq!(ask("lookup", None, Ok(None)), Ok(None), "only the keyring has it now");

        let unknown = b"secret-tool: GDBus.Error:org.freedesktop.DBus.Error.ServiceUnknown: none";
        let refusal = |said: &[u8]| credential_result("store", Some(1), String::new(), said);
        assert!(matches!(refusal(unknown), Err(Refusal::Missing)));
        assert!(matches!(refusal(b"secret-tool: locked"), Err(Refusal::Failed(_))));
    }
    #[test]
    fn persistent_errors_remain_errors_and_services_do_not_mix() {
        let mut store = Store::default();
        assert!(
            access(
                &mut store,
                "store",
                Some("secret"),
                "discord-oauth-session",
                || Err("locked".into())
            )
            .is_err()
        );
        assert!(store.values.is_empty());
        assert!(store.used.is_empty());
        access(&mut store, "lookup", None, "discord-oauth-session", || {
            Ok(Some("saved".into()))
        })
        .unwrap();
        assert!(change(&mut store, true).is_err());
        assert_ne!(
            group("discord-oauth-session").unwrap(),
            group("matrix-community-chat").unwrap()
        );
        assert!(group("unknown").is_err());
    }
}
