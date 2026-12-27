//! Steam linkage follows the original fixed PeliRun command and mutable per-game profile.
use super::{SavedExternalSettings, steam_accounts, steam_options, steam_processes, steam_proton};
use crate::{
    external_launchers::DiscoveredExternalGame,
    launch_profiles::{self, Export},
    steam_installation,
};
use std::{
    fs,
    path::{Path, PathBuf},
};
pub(crate) fn embedded_helper() -> Option<&'static [u8]> {
    Some(include_bytes!(env!("PELIGAMES_NATIVE_HELPER")))
}
pub fn selected_proton(home: &Path, flatpak: bool, id: &str) -> Option<(Option<String>, String)> {
    super::steam_selection::selected(home, flatpak, id).map(|s| (s.proton, s.name))
}
pub(super) fn flatpak_proton_pending(
    home: &Path,
    game: &DiscoveredExternalGame,
    settings: &SavedExternalSettings,
) -> bool {
    game.flatpak
        && settings.proton.as_ref().is_some_and(|wanted| {
            let selected = selected_proton(home, true, game.app_id.as_deref().unwrap_or_default())
                .and_then(|s| s.0);
            fn canonical(path: &str) -> PathBuf {
                fs::canonicalize(path).unwrap_or_else(|_| path.into())
            }
            selected.is_none_or(|selected| canonical(&selected) != canonical(wanted))
        })
}
fn app(game: &DiscoveredExternalGame) -> Result<&str, String> {
    let id = game.app_id.as_deref().ok_or("Steam AppID ausente.")?;
    crate::launch_profiles::profile::app_id(id)?;
    Ok(id)
}
fn steam_directory(home: &Path, flatpak: bool) -> Result<PathBuf, String> {
    let mut roots = Vec::new();
    for root in steam_installation::roots(home, flatpak) {
        if root.join("config/config.vdf").is_file() {
            let root = root.canonicalize().map_err(|e| e.to_string())?;
            if !roots.contains(&root) {
                roots.push(root);
            }
        }
    }
    if roots.len() != 1 {
        return Err("Não foi possível identificar uma única instalação Steam.".into());
    }
    Ok(roots.remove(0).join("config/peligames-launcher"))
}
/// The PeliRun folder inside Flatpak Steam, once Steam has been opened there.
pub fn flatpak_directory(home: &Path) -> Option<PathBuf> {
    steam_directory(home, true).ok()
}
fn profile_root(
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
) -> Result<PathBuf, String> {
    if game.flatpak {
        steam_directory(home, true)
    } else {
        Ok(profiles.to_path_buf())
    }
}
pub fn prepare_at(
    home: &Path,
    profiles: &Path,
    helper: Option<&[u8]>,
    game: &DiscoveredExternalGame,
    settings: &SavedExternalSettings,
) -> Result<Export, String> {
    let id = app(game)?;
    let selected = settings
        .steam_profile_proton
        .as_deref()
        .map(|p| steam_proton::resolve(home, id.parse().map_err(|_| "Steam AppID inválido.")?, p))
        .transpose()?;
    let root = profile_root(home, profiles, game)?;
    let legacy = steam_directory(home, game.flatpak)
        .ok()
        .map(|dir| dir.join("profiles").join(format!("{id}.json")))
        .map(|path| {
            launch_profiles::profile_io::legacy(
                &path,
                id.parse().map_err(|_| "Steam AppID inválido.")?,
            )
        })
        .transpose()?
        .flatten();
    let exported = launch_profiles::export_at(
        &root,
        helper,
        &game.name,
        Path::new(&game.path),
        &settings.advanced,
        Some(launch_profiles::SteamOrigin {
            proton: selected,
            legacy: legacy.as_ref(),
            flatpak: game.flatpak,
        }),
    )?;
    // An existing --app command still points at this reference. Preserve it on migration.
    {
        if let Ok(legacy) = steam_directory(home, game.flatpak) {
            let path = legacy.join("profiles").join(format!("{id}.json"));
            if path.is_file() {
                launch_profiles::helper_at(&legacy, helper)?;
                let reference = launch_profiles::profile_io::Reference {
                    version: 1,
                    app_id: id.parse().map_err(|_| "Steam AppID inválido.")?,
                    pelirun_reference: exported.id.clone(),
                    directory: root.join("profiles"),
                };
                launch_profiles::atomic_write(
                    &path,
                    &serde_json::to_vec_pretty(&reference).map_err(|e| e.to_string())?,
                    0o600,
                )?;
            }
        }
    }
    Ok(exported)
}
fn current(home: &Path, game: &DiscoveredExternalGame) -> Result<(PathBuf, String), String> {
    let configs =
        steam_accounts::manual_account_configs(steam_installation::roots(home, game.flatpak))?;
    let path = configs
        .into_iter()
        .next()
        .ok_or("Configuração Steam indisponível.")?;
    let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    Ok((path, text))
}
fn normalized(line: &str) -> Option<Vec<String>> {
    crate::advanced_settings::wrapper_args(line).ok()
}
fn linked_line(
    actual: &str,
    command: Option<&str>,
    game: &DiscoveredExternalGame,
    home: &Path,
) -> bool {
    let expected = command.map(|command| format!("{command} %command%"));
    // Arguments following %command% and wrappers preceding PeliRun remain valid.
    if let (Some(actual), Some(expected)) =
        (normalized(actual), expected.as_deref().and_then(normalized))
    {
        if actual
            .windows(expected.len())
            .any(|words| words == expected)
        {
            return true;
        }
    }
    steam_directory(home, game.flatpak).ok().is_some_and(|dir| {
        let expected = format!(
            "{} --app {} -- %command%",
            launch_profiles::quote(&dir.join("pelirun").to_string_lossy()),
            game.app_id.as_deref().unwrap_or_default()
        );
        match (normalized(actual), normalized(&expected)) {
            (Some(a), Some(b)) => a.windows(b.len()).any(|words| words == b),
            _ => false,
        }
    })
}
/// The game's launch options, with a renamed profile's former name read as the current one.
fn launch_options(
    config: &str,
    game: &DiscoveredExternalGame,
    profiles: &Path,
) -> Result<String, String> {
    let line = steam_options::read_launch_options(config, app(game)?)?;
    Ok(launch_profiles::current_line(profiles, &line))
}
pub fn linked(home: &Path, game: &DiscoveredExternalGame, export: &Export) -> Result<bool, String> {
    let (_, text) = current(home, game)?;
    Ok(linked_line(
        &launch_options(&text, game, Path::new(&export.profiles))?,
        Some(&export.line),
        game,
        home,
    ))
}
pub(super) fn already_linked(home: &Path, profiles: &Path, game: &DiscoveredExternalGame) -> bool {
    let Ok((_, config)) = current(home, game) else {
        return false;
    };
    let Ok(root) = profile_root(home, profiles, game) else {
        return false;
    };
    let Ok(actual) = launch_options(&config, game, &root.join("profiles")) else {
        return false;
    };
    let command = launch_profiles::existing_command(&root, Path::new(&game.path))
        .ok()
        .flatten();
    linked_line(&actual, command.as_deref(), game, home)
}

fn merge_launch_options(actual: &str, export: &Export) -> String {
    let actual = actual.replacen(&format!("{} ", export.line), "", 1);
    let rest = if actual.contains("%command%") {
        actual
    } else if actual.is_empty() {
        "%command%".into()
    } else {
        format!("%command% {actual}")
    };
    rest.replacen("%command%", &format!("{} %command%", export.line), 1)
}

pub(super) fn manual_line(
    home: &Path,
    game: &DiscoveredExternalGame,
    export: &Export,
) -> Result<String, String> {
    let (_, config) = current(home, game)?;
    let actual = launch_options(&config, game, Path::new(&export.profiles))?;
    if linked_line(&actual, Some(&export.line), game, home) {
        Ok(actual)
    } else {
        Ok(merge_launch_options(&actual, export))
    }
}

/// Apply initial linkage only while Steam is closed; a running client must save its own VDF.
pub fn before_launch(
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
    settings: &SavedExternalSettings,
) -> Result<(), String> {
    if !super::steam_setup::needs_profile(game, settings)
        && !flatpak_proton_pending(home, game, settings)
    {
        return Ok(());
    }
    let exported = prepare_at(home, profiles, None, game, settings)?;
    let (path, text) = current(home, game)?;
    let actual = launch_options(&text, game, Path::new(&exported.profiles))?;
    let proton_pending = flatpak_proton_pending(home, game, settings);
    if linked_line(&actual, Some(&exported.line), game, home) && !proton_pending {
        return Ok(());
    }
    if !steam_processes::clients(Path::new("/proc"), game.flatpak)?.is_empty() {
        return Err("Conclua a configuração da Steam nos detalhes deste jogo para jogar.".into());
    }
    if proton_pending {
        super::steam_tool::steam(
            home,
            game,
            Path::new(settings.proton.as_deref().ok_or("Proton indisponível.")?),
        )?;
    }
    let next = if linked_line(&actual, Some(&exported.line), game, home) {
        actual
    } else {
        merge_launch_options(&actual, &exported)
    };
    let after = steam_options::write_launch_options(&text, app(game)?, &next)?;
    // Recheck before committing: neither Steam nor a second editor may overwrite this snapshot.
    if !steam_processes::clients(Path::new("/proc"), game.flatpak)?.is_empty() {
        return Err("A Steam foi aberta durante a operação. Tente novamente.".into());
    }
    super::runner::save(&path, &text, &after)
}

/// Steam folders with profiles: the Flatpak ones and those written by older versions.
fn each_directory(
    home: &Path,
    action: impl Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let errors: Vec<_> = [false, true]
        .into_iter()
        .filter_map(|flatpak| steam_directory(home, flatpak).ok())
        .filter_map(|root| action(&root).err())
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}
pub fn refresh_all(home: &Path) -> Result<(), String> {
    each_directory(home, launch_profiles::refresh_all_at)
}
pub fn update_helpers(home: &Path) -> Result<(), String> {
    each_directory(home, |root| launch_profiles::update_helper_at(root, None))
}

/// The integration-owned options of the profile already linked to Steam.
pub fn mod_options(
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
) -> Result<Option<String>, String> {
    launch_profiles::mod_options_at(&profile_root(home, profiles, game)?, Path::new(&game.path))
}

/// Update only the integration-owned options in the profile already linked to Steam.
pub fn set_mod_options(
    home: &Path,
    profiles: &Path,
    game: &DiscoveredExternalGame,
    line: Option<&str>,
) -> Result<(), String> {
    launch_profiles::set_mod_options_at(
        &profile_root(home, profiles, game)?,
        Path::new(&game.path),
        line,
    )
}
