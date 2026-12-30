//! Pending Steam linkage, rollback and explicit application.
use super::{LOCK, SavedExternalSettings, load_from, read, steam, steam_processes, write};
use crate::{
    advanced_settings::AdvancedSettings, external_launchers::DiscoveredExternalGame, paths,
};
use serde::Deserialize;
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Deserialize)]
pub(super) struct Previous {
    pub(super) before: Option<SavedExternalSettings>,
}

pub struct Manual {
    pub line: String,
    pub proton: Option<String>,
}

pub(super) fn legacy_previous(
    root: &Path,
    reference: &Path,
    id: &str,
) -> Result<Option<Previous>, String> {
    for dir in [root, reference] {
        let path = paths::layout::join(dir, "steam-pending-settings.json");
        match fs::read(path) {
            Ok(bytes) => {
                let mut records: std::collections::BTreeMap<String, Previous> =
                    serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
                if let Some(previous) = records.remove(id) {
                    return Ok(Some(previous));
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(None)
}

fn normalized(advanced: &AdvancedSettings) -> serde_json::Value {
    let mut advanced = advanced.clone();
    advanced.legacy_extensions.clear();
    advanced.options.retain(|_, enabled| *enabled);
    advanced.wrappers.retain(|wrapper| wrapper.enabled);
    advanced.addon_launch.retain(|_, own| own.enabled);
    if advanced.options.get("dll_overrides") != Some(&true) {
        advanced.dll_overrides.clear();
    }
    if !advanced.gamescope.enabled() {
        advanced.gamescope = Default::default();
    }
    if advanced
        .launch_options
        .as_ref()
        .is_some_and(|line| line.trim().is_empty())
    {
        advanced.launch_options = None;
    }
    serde_json::to_value(advanced).unwrap_or_default()
}

pub(super) fn needs_profile(game: &DiscoveredExternalGame, saved: &SavedExternalSettings) -> bool {
    saved.steam_before.is_some()
        || saved.steam_profile_proton.is_some()
        || (game.flatpak
            && saved.proton.as_ref().is_some_and(|path| {
                let canonical = |path: &str| fs::canonicalize(path).unwrap_or_else(|_| path.into());
                game.proton
                    .as_ref()
                    .is_none_or(|current| canonical(current) != canonical(path))
            }))
        || normalized(&saved.advanced) != normalized(&AdvancedSettings::default())
}

pub fn pending(
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
    settings: &SavedExternalSettings,
) -> bool {
    (needs_profile(game, settings) && !steam::already_linked(home, profiles, game))
        || steam::flatpak_proton_pending(home, game, settings)
}

pub fn manual(
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
    settings: &SavedExternalSettings,
) -> Result<Manual, String> {
    let export = steam::prepare_at(home, profiles, None, game, settings)?;
    let line = steam::manual_line(home, game, &export)?;
    Ok(Manual {
        line,
        proton: steam::flatpak_proton_pending(home, game, settings)
            .then(|| settings.proton.clone())
            .flatten(),
    })
}

pub fn verify(
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
    settings: &SavedExternalSettings,
) -> Result<(), String> {
    if !steam::already_linked(home, profiles, game) {
        return Err("A Steam ainda não gravou as opções de inicialização deste jogo.".into());
    }
    if steam::flatpak_proton_pending(home, game, settings) {
        return Err("Selecione o Proton indicado nas opções de compatibilidade da Steam.".into());
    }
    Ok(())
}

pub fn revert(
    root: &Path,
    reference: &Path,
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
) -> Result<(), String> {
    let _guard = LOCK.lock().map_err(|_| "Configurações ocupadas.")?;
    let Some(current) = load_from(root, reference, &game.external_id)? else {
        return Ok(());
    };
    if !pending(home, profiles, game, &current) {
        return Ok(());
    }
    let before = match current.steam_before.as_ref() {
        Some(before) => Some(before.as_ref().clone()),
        None => legacy_previous(root, reference, &game.external_id)?.and_then(|v| v.before),
    };
    let mut restored = before.unwrap_or_default();
    restored.directory = current.directory.clone();
    restored.steam_before = None;
    let path = paths::layout::join(root, "external-game-settings.json");
    let mut records = read(&path)?;
    records.insert(game.external_id.clone(), restored.clone());
    steam::prepare_at(home, profiles, None, game, &restored)?;
    if let Err(error) = write(root, &records) {
        return match steam::prepare_at(home, profiles, None, game, &current) {
            Ok(_) => Err(error),
            Err(rollback) => Err(format!("{error} · {rollback}")),
        };
    }
    Ok(())
}

fn client_command(flatpak: bool) -> Command {
    if flatpak {
        let mut command = Command::new("flatpak");
        command.args(["run", "com.valvesoftware.Steam"]);
        command
    } else {
        Command::new("steam")
    }
}

fn run_client_command(mut command: Command) -> Result<(), String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Não foi possível chamar a Steam: {error}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

pub fn prepare_launch(
    root: &Path,
    reference: &Path,
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
) -> Result<(), String> {
    let _guard = LOCK
        .try_lock()
        .map_err(|_| "Aguarde a conclusão da configuração da Steam.")?;
    if let Some(settings) = load_from(root, reference, &game.external_id)? {
        steam::before_launch(home, profiles, game, &settings)?;
    }
    Ok(())
}

fn reopen(flatpak: bool, proc: &Path) -> Result<(), String> {
    run_client_command(client_command(flatpak))?;
    let deadline = Instant::now() + Duration::from_secs(12);
    while steam_processes::clients(proc, flatpak)?.is_empty() {
        if Instant::now() >= deadline {
            return Err("A abertura da Steam ainda não pôde ser confirmada.".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    Ok(())
}

pub fn restart(
    root: &Path,
    reference: &Path,
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
) -> Result<(), String> {
    let _guard = LOCK.lock().map_err(|_| "Configurações ocupadas.")?;
    let Some(settings) = load_from(root, reference, &game.external_id)? else {
        return Ok(());
    };
    if !pending(home, profiles, game, &settings) {
        return Ok(());
    }
    let was_open =
        while_closed(game.flatpak, || steam::before_launch(home, profiles, game, &settings))?;
    if was_open { Ok(()) } else { reopen(game.flatpak, Path::new("/proc")).map_err(applied_but) }
}

/// Applies a change that Steam only sees when it starts: closes it, if it is open and has no
/// game running, and opens it again. Returns whether it was open.
pub(crate) fn while_closed(
    flatpak: bool,
    apply: impl FnOnce() -> Result<(), String>,
) -> Result<bool, String> {
    let proc = Path::new("/proc");
    let clients = steam_processes::clients(proc, flatpak)?;
    let was_running = !clients.is_empty();
    if was_running {
        if steam_processes::games_running(proc, flatpak, &clients)? {
            return Err("Feche os jogos da Steam antes de reiniciar o cliente. Nada foi alterado.".into());
        }
        let mut shutdown = client_command(flatpak);
        shutdown.arg("-shutdown");
        run_client_command(shutdown)?;
        let deadline = Instant::now() + Duration::from_secs(12);
        while !steam_processes::clients(proc, flatpak)?.is_empty() {
            if Instant::now() >= deadline {
                return Err("A Steam ainda está aberta. Feche o cliente e tente novamente.".into());
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    let applied = apply();
    let reopened = if was_running { reopen(flatpak, proc) } else { Ok(()) };
    applied?;
    reopened.map_err(applied_but)?;
    Ok(was_running)
}

fn applied_but(error: String) -> String {
    format!("Configuração aplicada. {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_integration_turned_off_does_not_ask_steam_for_a_profile() {
        let with = |enabled: bool| -> AdvancedSettings {
            serde_json::from_value(serde_json::json!({"schema_version": 2, "addon_launch": {
                "frames": {"enabled": enabled, "group": "frame-generation", "data": {}}
            }}))
            .unwrap()
        };
        let default = normalized(&AdvancedSettings::default());
        assert_eq!(normalized(&with(false)), default);
        assert_ne!(normalized(&with(true)), default);
    }
}
