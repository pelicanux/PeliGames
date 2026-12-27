//! Launcher-neutral PeliRun profiles stored under `$XDG_DATA_HOME/pelirun`.
mod mod_options;
mod registry;
mod retained;
pub use mod_options::merge as merge_mod_options;
pub(crate) use registry::current_line;
pub use registry::{refresh_all_at, remove_installation_at, update_helper_at};
#[path = "../../launch-runtime/src/profile.rs"]
pub mod profile;
#[path = "../../launch-runtime/src/profile_io.rs"]
pub mod profile_io;

use crate::{
    addon_launch,
    advanced_settings::{AdvancedSettings, parse_custom_launch_options},
    game_overlay, launch_command, launch_environment, mangohud_config, paths,
};
use profile::{MARKER, MAX_BYTES, Profile, UNIVERSAL_VERSION, hashed_profile_id, profile_id};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
};

const SOURCE_KIND: &str = "peligames-steam-profile";
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Export {
    pub id: String,
    pub executable: String,
    pub arguments: String,
    pub line: String,
    pub profiles: String,
}

#[derive(Clone, Serialize)]
struct SourceMetadata<'a> {
    kind: &'static str,
    name: &'a str,
    flatpak: bool,
    advanced: &'a AdvancedSettings,
    mod_options: Option<&'a str>,
}

pub fn default_root() -> Result<PathBuf, String> {
    #[cfg(any(test, feature = "test-profile"))]
    {
        Ok(paths::launcher_root()?.join("pelirun"))
    }
    #[cfg(not(any(test, feature = "test-profile")))]
    {
        let base = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(dirs::data_dir)
            .ok_or("Pasta de dados indisponível.")?;
        Ok(base.join("pelirun"))
    }
}

/// Whether `root` is the launcher folder of the user, and not one opened somewhere else.
pub fn is_user_folder(root: &Path) -> Result<bool, String> {
    Ok(root == paths::launcher_root()?)
}

/// Commands pasted in other launchers point at one folder of the user. Any other launcher folder
/// keeps its own profiles and never touches those.
pub fn root_for(root: &Path) -> Result<PathBuf, String> {
    if is_user_folder(root)? {
        default_root()
    } else {
        Ok(root.join("pelirun"))
    }
}

fn private_directory(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            match fs::DirBuilder::new().mode(0o700).create(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    return private_directory(path);
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        Err(error) => return Err(error.to_string()),
        Ok(meta)
            if !meta.is_dir()
                || meta.file_type().is_symlink()
                || meta.uid() != unsafe { libc::geteuid() }
                || meta.mode() & 0o022 != 0 =>
        {
            return Err("Diretório PeliRun inválido ou sem acesso exclusivo.".into());
        }
        _ => {}
    }
    Ok(())
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8], mode: u32) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if !meta.is_file()
            || meta.file_type().is_symlink()
            || meta.uid() != unsafe { libc::geteuid() }
        {
            return Err("Destino PeliRun inválido.".into());
        }
    }
    let temporary = path.with_file_name(format!(".peligames-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temporary)
            .map_err(|error| error.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|error| error.to_string())?;
        fs::rename(&temporary, path).map_err(|error| error.to_string())?;
        fs::File::open(path.parent().ok_or("Destino sem diretório.")?)
            .and_then(|file| file.sync_all())
            .map_err(|error| error.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn lock(root: &Path) -> Result<fs::File, String> {
    private_directory(root)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(root.join(".lock"))
        .map_err(|e| e.to_string())?;
    let meta = lock.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o022 != 0 {
        return Err("Bloqueio do perfil PeliRun inválido.".into());
    }
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(lock)
}

fn canonical_installation(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("Escolha uma instalação com caminho absoluto.".into());
    }
    if !path.exists() {
        return Ok(path.to_path_buf());
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("Instalação indisponível: {e}"))?;
    Ok(if canonical.is_file() {
        canonical
            .parent()
            .ok_or("Instalação inválida.")?
            .to_path_buf()
    } else {
        canonical
    })
}

fn find(directory: &Path, installation: &str) -> Result<Option<Profile>, String> {
    if !directory.exists() {
        return Ok(None);
    }
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().and_then(|v| v.to_str()) != Some("json") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|v| v.to_str())
            .filter(|v| profile_id(v).is_ok())
        else {
            continue;
        };
        if let Some(p) = profile_io::universal(directory, id)?
            && p.installation.as_deref() == Some(installation)
        {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

fn readable_id(directory: &Path, name: &str, installation: &str) -> Result<String, String> {
    let label = if !name.trim().is_empty() {
        name.to_string()
    } else {
        Path::new(installation)
            .file_name()
            .map(|v| v.to_string_lossy().into_owned())
            .unwrap_or_else(|| "jogo".into())
    };
    let base = paths::names::slug(&label);
    let base = if base.bytes().any(|c| c.is_ascii_lowercase()) {
        base
    } else {
        format!("jogo-{base}")
    };
    let aliases = profile_io::aliases(directory)?;
    for number in 1..=16384 {
        let id = if number == 1 {
            base.clone()
        } else {
            format!("{base}-{number}")
        };
        if hashed_profile_id(&id) || aliases.contains_key(&id) {
            continue;
        }
        match fs::symlink_metadata(directory.join(format!("{id}.json"))) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(id),
            Err(e) => return Err(e.to_string()),
            Ok(_) => {}
        }
    }
    Err("Não foi possível reservar um nome para o perfil PeliRun.".into())
}

fn valid_binary(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.is_file()
            && !m.file_type().is_symlink()
            && m.uid() == unsafe { libc::geteuid() }
            && m.permissions().mode() & 0o111 != 0
            && m.mode() & 0o022 == 0
    })
}

pub(crate) fn helper_at(root: &Path, helper_bytes: Option<&[u8]>) -> Result<PathBuf, String> {
    private_directory(root)?;
    let binary = root.join("pelirun");
    if let Some(bytes) = helper_bytes {
        if bytes.is_empty() {
            return Err("Auxiliar PeliRun vazio.".into());
        }
        if !valid_binary(&binary) || fs::read(&binary).ok().as_deref() != Some(bytes) {
            atomic_write(&binary, bytes, 0o700)?;
        }
        return Ok(binary);
    }
    if let Some(bytes) = crate::external_settings::steam::embedded_helper() {
        if !valid_binary(&binary) || fs::read(&binary).ok().as_deref() != Some(bytes) {
            atomic_write(&binary, bytes, 0o700)?;
        }
        return Ok(binary);
    }
    let candidates = [
        std::env::var_os("PELIGAMES_LAUNCH_HELPER")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join("pelirun"))),
    ];
    for candidate in candidates.into_iter().flatten() {
        if valid_binary(&candidate) {
            let bytes = fs::read(&candidate).map_err(|e| e.to_string())?;
            if !valid_binary(&binary) || fs::read(&binary).ok().as_deref() != Some(bytes.as_slice())
            {
                atomic_write(&binary, &bytes, 0o700)?;
            }
            return Ok(binary);
        }
    }
    if valid_binary(&binary) {
        return Ok(binary);
    }
    Err("Auxiliar PeliRun não encontrado no sistema. Instale ou execute o pacote principal primeiro.".into())
}

pub(crate) fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}

/// The game a profile belongs to and the PeliRun folder that holds it.
struct Origin<'a> {
    name: &'a str,
    root: &'a Path,
    /// The profile runs inside Flatpak Steam.
    flatpak: bool,
}

fn build_profile(
    origin: &Origin<'_>,
    advanced: &AdvancedSettings,
    mods: Option<&str>,
    previous: Option<&Profile>,
) -> Result<Profile, String> {
    advanced.validate()?;
    let mut effective = advanced.clone();
    effective.launch_options = mod_options::merge(advanced.launch_options.as_deref(), None, mods)?;
    let launcher = paths::app_root()?;
    // `advanced` stays as it was saved; the command never carries the scripts of old versions.
    addon_launch::migrate(&mut effective, &launcher)?;
    let places = launch_command::Places {
        launcher: &launcher,
        mangohud: &mangohud_config::directory()?,
        sandbox: origin.flatpak.then_some(origin.root),
    };
    // Whoever publishes the profile installs the PeliRun beside it.
    let mut command = launch_command::build(
        &places,
        Path::new(MARKER),
        &effective,
        crate::advanced_settings::executable_on_path,
        || Ok(origin.root.join("pelirun")),
    )?;
    mangohud_config::apply_game_logs(
        &mut command,
        origin.name,
        advanced.mangohud_preset.as_ref(),
    )?;
    let mut extra_args = Vec::new();
    if let Some(line) = &effective.launch_options {
        let parsed = parse_custom_launch_options(line)?;
        let mut overrides = Command::new("options");
        for (k, v) in parsed.env {
            overrides.env(k, v);
        }
        launch_environment::apply(&mut command, &overrides);
        extra_args = parsed.args;
    }
    let mut environment = command
        .get_envs()
        .map(|(k, v)| {
            (
                k.to_string_lossy().into_owned(),
                v.map(|s| s.to_string_lossy().into_owned()),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let mut words = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(|w| w.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    if effective.overlay_enabled == Some(true)
        && !game_overlay::bundled()
        && let Some(previous) = previous
    {
        retained::keep_overlay(previous, &mut words, &mut environment);
    }
    let mut source = serde_json::to_value(SourceMetadata {
        kind: SOURCE_KIND,
        name: origin.name,
        flatpak: origin.flatpak,
        advanced,
        mod_options: mods,
    })
    .map_err(|e| e.to_string())?;
    let steam_proton = previous.and_then(|p| p.steam_proton.clone());
    source["steam_proton"] = serde_json::to_value(&steam_proton).map_err(|e| e.to_string())?;
    Ok(Profile {
        version: UNIVERSAL_VERSION,
        app_id: 0,
        id: None,
        installation: None,
        command: words,
        environment,
        extra_args,
        source,
        steam_proton,
    })
}

/// Builds the command again from what the profile itself saved.
fn rebuild(root: &Path, previous: &Profile, mods: Option<&str>) -> Result<Profile, String> {
    if previous.source["kind"] != SOURCE_KIND {
        return Err("Origem do perfil PeliRun inválida.".into());
    }
    let advanced: AdvancedSettings =
        serde_json::from_value(previous.source["advanced"].clone()).map_err(|e| e.to_string())?;
    let origin = Origin {
        name: previous.source["name"].as_str().unwrap_or("Game"),
        root,
        flatpak: runs_in_flatpak(previous),
    };
    let mut next = build_profile(&origin, &advanced, mods, Some(previous))?;
    next.version = previous.version;
    next.app_id = previous.app_id;
    next.id = previous.id.clone();
    next.installation = previous.installation.clone();
    Ok(next)
}

fn runs_in_flatpak(profile: &Profile) -> bool {
    profile.source["flatpak"] == true
}

fn write_profile(path: &Path, profile: &Profile) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(profile).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Perfil PeliRun muito grande.".into());
    }
    atomic_write(path, &bytes, 0o600)
}

pub(crate) fn existing_command(root: &Path, path: &Path) -> Result<Option<String>, String> {
    let binary = root.join("pelirun");
    if !valid_binary(&binary) {
        return Ok(None);
    }
    let path = canonical_installation(path)?;
    let installation = path.to_str().ok_or("Instalação não usa UTF-8.")?;
    Ok(find(&root.join("profiles"), installation)?.and_then(|profile| profile.id).map(|id| {
        format!("{} --profile {id} --", quote(&binary.to_string_lossy()))
    }))
}

/// Exports or refreshes a launcher-neutral PeliRun profile in the given PeliRun root.
pub fn export_launch_profile_at(
    root: &Path,
    helper_bytes: Option<&[u8]>,
    name: &str,
    installation_path: &Path,
    advanced: &AdvancedSettings,
) -> Result<Export, String> {
    export_at(
        root,
        helper_bytes,
        name,
        installation_path,
        advanced,
        None,
    )
}

/// What only a Steam game brings to its profile.
pub(crate) struct SteamOrigin<'a> {
    pub proton: Option<profile::steam_proton::SteamProton>,
    /// The per-AppID profile of an older version.
    pub legacy: Option<&'a Profile>,
    pub flatpak: bool,
}

pub(crate) fn export_at(
    root: &Path,
    helper_bytes: Option<&[u8]>,
    name: &str,
    installation_path: &Path,
    advanced: &AdvancedSettings,
    steam: Option<SteamOrigin<'_>>,
) -> Result<Export, String> {
    advanced.validate()?;
    let _global_lock = LOCK
        .lock()
        .map_err(|_| "Perfil PeliRun ocupado.".to_string())?;
    let _file_lock = lock(root)?;
    let key_path = canonical_installation(installation_path)?;
    let installation = key_path
        .to_str()
        .ok_or("Instalação não usa UTF-8.")?
        .to_string();
    let directory = root.join("profiles");
    private_directory(&directory)?;
    let previous = find(&directory, &installation)?
        .or_else(|| steam.as_ref().and_then(|steam| steam.legacy.cloned()));
    let mods = previous
        .as_ref()
        .and_then(|p| p.source.get("mod_options"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let origin = Origin {
        name,
        root,
        flatpak: match &steam {
            Some(steam) => steam.flatpak,
            None => previous.as_ref().is_some_and(runs_in_flatpak),
        },
    };
    let mut profile = build_profile(&origin, advanced, mods.as_deref(), previous.as_ref())?;
    let id = match previous.and_then(|p| p.id) {
        Some(existing) => existing,
        None => readable_id(&directory, name, &installation)?,
    };
    if let Some(steam) = steam {
        profile.steam_proton = steam.proton;
        profile.source["steam_proton"] =
            serde_json::to_value(&profile.steam_proton).map_err(|e| e.to_string())?;
    }
    profile.version = UNIVERSAL_VERSION;
    profile.app_id = 0;
    profile.id = Some(id.clone());
    profile.installation = Some(installation);
    profile.validate_id(&id)?;
    let binary = helper_at(root, helper_bytes)?;
    write_profile(&directory.join(format!("{id}.json")), &profile)?;
    let executable = binary
        .to_str()
        .ok_or("Caminho PeliRun não usa UTF-8.")?
        .to_string();
    let arguments = format!("--profile {id} --");
    Ok(Export {
        id,
        line: format!("{} {arguments}", quote(&executable)),
        executable,
        arguments,
        profiles: directory.to_string_lossy().into_owned(),
    })
}

/// Refresh an existing profile; editing a game must not create an unrelated launcher link.
pub fn refresh_at(
    root: &Path,
    installation: &Path,
    name: &str,
    advanced: &AdvancedSettings,
) -> Result<(), String> {
    let key = canonical_installation(installation)?
        .to_string_lossy()
        .into_owned();
    if find(&root.join("profiles"), &key)?.is_some() {
        export_launch_profile_at(root, None, name, installation, advanced)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn exports_universal_profile_with_stable_readable_id() {
        let root = temp_dir("peligames-pelirun-root");
        let game_dir = temp_dir("peligames-pelirun-game");
        let mut settings = AdvancedSettings::default();
        settings.options.insert("gamemode".into(), false);
        settings.launch_options = Some("FOO=bar --windowed".into());

        let export = export_launch_profile_at(
            &root,
            Some(b"#!/bin/sh\necho pelirun\n"),
            "Hollow Knight",
            &game_dir,
            &settings,
        )
        .unwrap();
        assert_eq!(export.id, "hollow-knight");
        assert_eq!(export.arguments, "--profile hollow-knight --");
        assert!(export.line.contains("--profile hollow-knight --"));
        let saved = profile_io::universal(&root.join("profiles"), "hollow-knight")
            .unwrap()
            .unwrap();
        assert_eq!(
            saved.environment.get("FOO").and_then(|v| v.as_deref()),
            Some("bar")
        );
        assert_eq!(saved.extra_args, vec!["--windowed".to_string()]);
        let again = export_launch_profile_at(
            &root,
            Some(b"#!/bin/sh\necho pelirun\n"),
            "Hollow Knight Renamed",
            &game_dir,
            &settings,
        )
        .unwrap();
        assert_eq!(again.id, "hollow-knight");
        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&game_dir).unwrap();
    }
}

/// The mod-owned part of an existing profile.
pub(crate) fn mod_options_at(root: &Path, installation: &Path) -> Result<Option<String>, String> {
    let key = canonical_installation(installation)?
        .to_string_lossy()
        .into_owned();
    Ok(find(&root.join("profiles"), &key)?
        .and_then(|profile| profile.source["mod_options"].as_str().map(str::to_owned)))
}

/// Update the mod-owned part of an existing profile, preserving user options and runner.
pub fn set_mod_options_at(
    root: &Path,
    installation: &Path,
    line: Option<&str>,
) -> Result<(), String> {
    let _guard = LOCK.lock().map_err(|_| "Profile is busy")?;
    let _lock = lock(root)?;
    let key = canonical_installation(installation)?
        .to_string_lossy()
        .into_owned();
    let directory = root.join("profiles");
    let previous = find(&directory, &key)?.ok_or("Prepare the PeliRun profile first")?;
    let next = rebuild(root, &previous, line)?;
    let id = next.id.clone().ok_or("Missing profile identity")?;
    next.validate_id(&id)?;
    write_profile(&directory.join(format!("{id}.json")), &next)
}

#[cfg(test)]
mod native_mod_tests {
    use super::*;
    #[test]
    fn addon_requirements_survive_refresh_and_removal_preserves_user_options() {
        let root =
            std::env::temp_dir().join(format!("peligames-mod-profile-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let game = root.join("game");
        fs::create_dir(&game).unwrap();
        let profiles = root.join("pelirun");
        let mut advanced = AdvancedSettings::default();
        advanced.options.insert("gamemode".into(), false);
        advanced.launch_options =
            Some("FOO=bar WINEDLLOVERRIDES=\"xinput1_3=n,b\" %command% -dx12".into());
        let exported =
            export_launch_profile_at(&profiles, Some(b"#!/bin/sh\n"), "Example", &game, &advanced)
                .unwrap();
        set_mod_options_at(
            &profiles,
            &game,
            Some("WINEDLLOVERRIDES=\"dxgi=n,b\" %command%"),
        )
        .unwrap();
        let saved = profile_io::universal(&profiles.join("profiles"), &exported.id)
            .unwrap()
            .unwrap();
        assert_eq!(
            saved.environment["WINEDLLOVERRIDES"].as_deref(),
            Some("xinput1_3=n,b;dxgi=n,b")
        );
        export_launch_profile_at(&profiles, None, "Example renamed", &game, &advanced).unwrap();
        let saved = profile_io::universal(&profiles.join("profiles"), &exported.id)
            .unwrap()
            .unwrap();
        assert!(
            saved.environment["WINEDLLOVERRIDES"]
                .as_deref()
                .unwrap()
                .contains("dxgi=n,b")
        );
        set_mod_options_at(&profiles, &game, None).unwrap();
        let saved = profile_io::universal(&profiles.join("profiles"), &exported.id)
            .unwrap()
            .unwrap();
        assert_eq!(
            saved.environment["WINEDLLOVERRIDES"].as_deref(),
            Some("xinput1_3=n,b")
        );
        assert_eq!(saved.environment["FOO"].as_deref(), Some("bar"));
        assert_eq!(saved.extra_args, vec!["-dx12"]);
        fs::remove_dir_all(root).unwrap();
    }
}
