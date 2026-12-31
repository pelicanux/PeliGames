//! Per-game external-launcher settings. Installation metadata remains owned by its launcher.
mod epic;
mod runner;
pub mod steam;
pub(crate) mod steam_accounts;
mod steam_options;
pub(crate) mod steam_processes;
mod steam_proton;
mod steam_selection;
pub mod steam_setup;
mod steam_tool;
pub(crate) mod vdf;

use crate::{
    advanced_settings::AdvancedSettings, external_launchers::{DiscoveredExternalGame, keeps_runner},
    game_overlay, installation_validation, paths,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SavedExternalSettings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    steam_before: Option<Box<SavedExternalSettings>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_profile_proton: Option<String>,
    #[serde(flatten)]
    pub advanced: AdvancedSettings,
    #[serde(default)]
    pub proton: Option<String>,
    #[serde(default)]
    pub directory: Option<String>,
}

fn read(path: &Path) -> Result<BTreeMap<String, SavedExternalSettings>, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| format!("Configurações externas inválidas: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(format!("Não foi possível ler configurações externas: {e}")),
    }
}
pub fn load_from(
    root: &Path,
    reference: &Path,
    id: &str,
) -> Result<Option<SavedExternalSettings>, String> {
    for dir in [root, reference] {
        for path in [
            paths::layout::join(dir, "external-game-settings.json"),
            dir.join("settings/external-game-settings.json"),
        ] {
            if let Some(settings) = read(&path)?.remove(id) {
                return Ok(Some(settings));
            }
        }
    }
    Ok(None)
}
fn write(root: &Path, records: &BTreeMap<String, SavedExternalSettings>) -> Result<(), String> {
    let path = paths::layout::join(root, "external-game-settings.json");
    let parent = path
        .parent()
        .ok_or("Diretório de configurações indisponível.")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temp = parent.join(format!(
        ".external-game-settings-{}.part",
        uuid::Uuid::new_v4()
    ));
    let result = (|| {
        use std::{io::Write, os::unix::fs::OpenOptionsExt};
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        file.write_all(&serde_json::to_vec_pretty(records).map_err(|e| e.to_string())?)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())?;
        fs::rename(&temp, &path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

struct ConfiguredGame {
    metadata: DiscoveredExternalGame,
    advanced: AdvancedSettings,
}
impl std::ops::Deref for ConfiguredGame {
    type Target = DiscoveredExternalGame;
    fn deref(&self) -> &Self::Target {
        &self.metadata
    }
}
fn custom_options(advanced: &AdvancedSettings) -> Result<std::process::Command, String> {
    let mut command = std::process::Command::new("options");
    if let Some(line) = &advanced.launch_options {
        let parsed = crate::advanced_settings::parse_custom_launch_options(line)?;
        for (key, value) in parsed.env {
            command.env(key, value);
        }
        command.args(parsed.args);
    }
    Ok(command)
}
/// The runner chosen for a game, with the UMU it needs in Lutris. The default changes nothing.
#[derive(Default)]
pub struct RunnerChange<'a> {
    proton: Option<&'a str>,
    umu: Option<PathBuf>,
}
/// Comes before `configure` and outside any lock: `resolve_umu` may download, and neither saving
/// other games nor opening Steam games may wait for it.
pub fn prepare_runner<'a>(
    root: &Path,
    home: &Path,
    game: &DiscoveredExternalGame,
    advanced: &AdvancedSettings,
    proton: Option<&'a str>,
    resolve_umu: impl FnOnce(&Path, &Path) -> Result<PathBuf, String>,
) -> Result<RunnerChange<'a>, String> {
    check(game, advanced, proton)?;
    let umu = match proton {
        Some(proton) if game.launcher == "Lutris" => {
            runner::lutris_umu_with(home, root, game, proton, resolve_umu)?
        }
        _ => None,
    };
    Ok(RunnerChange { proton, umu })
}
fn check(
    game: &DiscoveredExternalGame,
    advanced: &AdvancedSettings,
    proton_patch: Option<&str>,
) -> Result<(), String> {
    advanced.validate()?;
    if advanced.overlay_enabled == Some(true)
        && !game_overlay::reaches_launcher(&game.launcher, game.flatpak)
    {
        return Err("O overlay interno ainda não está disponível no Flatpak.".into());
    }
    if advanced.background_fps.is_some() && !game_overlay::limits_unfocused_fps(game.flatpak) {
        return Err("O limite de FPS sem foco ainda não está disponível no Flatpak.".into());
    }
    if game.native_linux && proton_patch.is_some() {
        return Err(
            "Este jogo usa a versão nativa de Linux. A troca de Proton está desabilitada.".into(),
        );
    }
    Ok(())
}
/// Validate and persist a patch without sending an external identity to the PeliGames installation registry.
pub fn configure(
    root: &Path,
    reference: &Path,
    home: &Path,
    profiles: &Path,
    helper: Option<&[u8]>,
    game: &DiscoveredExternalGame,
    advanced: AdvancedSettings,
    runner_change: RunnerChange<'_>,
    directory_patch: Option<&str>,
) -> Result<SavedExternalSettings, String> {
    let RunnerChange { proton: proton_patch, umu } = runner_change;
    check(game, &advanced, proton_patch)?;
    let _guard = LOCK.lock().map_err(|_| "Configurações ocupadas.")?;
    let path = paths::layout::join(root, "external-game-settings.json");
    let mut records = read(&path)?;
    let previous = load_from(root, reference, &game.external_id)?.unwrap_or_default();
    epic::reject_flatpak_changes(game, &previous.advanced, &advanced, proton_patch)?;
    let native_steam = game.launcher == "Steam" && !game.flatpak;
    let follows_steam = native_steam && proton_patch == Some("");
    let proton = match proton_patch {
        Some("") if follows_steam => game
            .app_id
            .as_deref()
            .and_then(|id| steam_selection::selected(home, false, id))
            .and_then(|s| s.proton),
        Some(p) => {
            if game.launcher == "Bottles" {
                return Err("O Bottles compartilha a versão entre os programas da mesma bottle. Altere o runner no Bottles.".into());
            }
            if keeps_runner(&game.launcher) {
                return Err(format!("O {} guarda a versão do Proton de cada jogo. Altere essa versão nele.", game.launcher));
            }
            let runner = installation_validation::validate_proton(p)?;
            if installation_validation::native_wine(&runner).is_some()
                && !matches!(game.launcher.as_str(), "Heroic" | "Lutris")
            {
                return Err("Este launcher exige um runner Proton. Use Wine nos jogos do PeliGames, Heroic ou Lutris.".into());
            }
            Some(runner.to_string_lossy().into_owned())
        }
        None if matches!(game.launcher.as_str(), "Steam" | "Epic Games") => {
            previous.proton.clone().or_else(|| game.proton.clone())
        }
        // The runner of the source launcher is not an adjustment made here.
        None => previous.proton.clone(),
    };
    let directory = match directory_patch {
        Some(value) => {
            let path = Path::new(value);
            if !path.is_absolute() || !path.is_dir() {
                return Err("Escolha um diretório do jogo existente.".into());
            }
            Some(
                path.canonicalize()
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .into_owned(),
            )
        }
        None => previous.directory.clone(),
    };
    let steam_profile_proton = if native_steam {
        if follows_steam {
            None
        } else if proton_patch.is_some() {
            proton.clone()
        } else {
            previous.steam_profile_proton.clone()
        }
    } else {
        None
    };
    let mut next = SavedExternalSettings {
        steam_before: None,
        advanced,
        proton,
        directory,
        steam_profile_proton,
    };
    // Stage/validate first. Never persist a rejected runner or an unusable Steam profile.
    if game.launcher == "Steam" {
        if steam_setup::pending(home, profiles, game, &next) {
            let mut baseline = if !steam_setup::pending(home, profiles, game, &previous) {
                previous.clone()
            } else if let Some(before) = previous.steam_before.as_deref() {
                before.clone()
            } else {
                steam_setup::legacy_previous(root, reference, &game.external_id)?
                    .and_then(|previous| previous.before)
                    .unwrap_or_default()
            };
            baseline.steam_before = None;
            next.steam_before = Some(Box::new(baseline));
        }
        steam::prepare_at(home, profiles, helper, game, &next)?;
    }
    let before = records.clone();
    records.insert(game.external_id.clone(), next.clone());
    write(root, &records)?;
    let apply = if game.launcher == "Epic Games" && !game.native_linux && !game.flatpak {
        epic::configure(
            home,
            &ConfiguredGame {
                metadata: game.clone(),
                advanced: next.advanced.clone(),
            },
            next.proton.as_deref().map(Path::new),
        )
    } else if proton_patch.is_some()
        && !native_steam
        && game.launcher != "Epic Games"
        && game.launcher != "Steam"
    {
        runner::apply_in(
            home,
            game,
            Path::new(next.proton.as_deref().ok_or("Proton indisponível.")?),
            umu.as_deref(),
        )
    } else {
        Ok(())
    };
    if let Err(error) = apply {
        write(root, &before)
            .map_err(|rollback| format!("{error}; falha ao restaurar preferências: {rollback}"))?;
        return Err(error);
    }
    if game.launcher != "Steam" {
        crate::launch_profiles::refresh_at(
            profiles,
            Path::new(&game.path),
            &game.name,
            &next.advanced,
        )?;
    }
    Ok(next)
}

#[cfg(test)]
mod tests;
