//! Real uninstallation and entry removal for PeliGames and Steam entries.
use crate::{
    game_logs,
    game_profiles::{self, GameProfile, ProfileKind},
    installation_layout,
    installation_records::{self, EntryOverride, InstallationRecord, Metadata, write_json},
    installation_registry, installation_validation,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    io::{ErrorKind, Read},
    path::{Component, Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct UninstallOptions {
    #[serde(default = "default_true")]
    pub remove_prefix: bool,
    #[serde(default = "default_true")]
    pub remove_settings: bool,
}

fn default_true() -> bool {
    true
}

impl Default for UninstallOptions {
    fn default() -> Self {
        Self {
            remove_prefix: true,
            remove_settings: true,
        }
    }
}

fn same_location(a: &Path, b: &Path) -> bool {
    a == b
        || a.canonicalize()
            .ok()
            .zip(b.canonicalize().ok())
            .is_some_and(|(a, b)| a == b)
}

fn real_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink())
}

fn initialized_prefix(path: &Path) -> bool {
    real_directory(path)
        && real_directory(&path.join("drive_c"))
        && fs::symlink_metadata(path.join("system.reg"))
            .is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
}

fn resolve_new_prefix(path: &Path) -> Result<PathBuf, String> {
    if path
        .components()
        .any(|part| matches!(part, Component::ParentDir))
    {
        return Err("Informe o caminho completo da nova pasta, sem '..'.".into());
    }
    let mut parent = path;
    let mut missing = Vec::new();
    loop {
        match fs::symlink_metadata(parent) {
            Ok(_) => {
                if !parent.is_dir() {
                    return Err("A pasta pai do prefixo não é um diretório.".into());
                }
                let mut result = parent.canonicalize().map_err(|e| e.to_string())?;
                for name in missing.into_iter().rev() {
                    result.push(name);
                }
                return Ok(result);
            }
            Err(error) if error.kind() == ErrorKind::NotFound => {
                missing.push(
                    parent
                        .file_name()
                        .ok_or("Caminho de prefixo inválido.")?
                        .to_os_string(),
                );
                parent = parent.parent().ok_or("Caminho de prefixo inválido.")?;
            }
            Err(error) => return Err(format!("Prefixo indisponível: {error}")),
        }
    }
}

pub fn resolve_prefix(value: &str, allow_new: bool) -> Result<PathBuf, String> {
    let path = installation_validation::absolute(value)?;
    match fs::symlink_metadata(&path) {
        Err(error) if allow_new && error.kind() == ErrorKind::NotFound => {
            return resolve_new_prefix(&path);
        }
        Err(error) => return Err(format!("Prefixo indisponível: {error}")),
        Ok(meta) if !meta.is_dir() || meta.file_type().is_symlink() => {
            return Err("Escolha uma pasta real de prefixo Wine/Proton.".into());
        }
        _ => {}
    }
    let canonical = path.canonicalize().map_err(|e| e.to_string())?;
    if canonical.parent().is_none() {
        return Err("Não use a raiz do sistema como prefixo.".into());
    }
    if initialized_prefix(&canonical) {
        return Ok(canonical);
    }
    let legacy = installation_layout::prefix_for(&canonical);
    let mut nested: Vec<_> = [legacy, canonical.join("pfx")]
        .into_iter()
        .filter(|candidate| candidate != &canonical && initialized_prefix(candidate))
        .collect();
    nested.sort();
    nested.dedup();
    if nested.len() > 1 {
        return Err(
            "Há mais de um prefixo nesta pasta. Selecione a pasta do prefixo desejado.".into(),
        );
    }
    if let Some(prefix) = nested.pop() {
        return prefix.canonicalize().map_err(|e| e.to_string());
    }
    if allow_new
        && fs::read_dir(&canonical)
            .map_err(|e| e.to_string())?
            .next()
            .transpose()
            .map_err(|e| e.to_string())?
            .is_none()
    {
        return Ok(canonical);
    }
    Err("A pasta escolhida não parece um prefixo Wine/Proton válido.".into())
}

pub fn shortcut_directories(home: Option<&Path>) -> Vec<PathBuf> {
    let mut directories = Vec::new();
    if let Some(home) = home {
        directories.push(home.join("Desktop"));
        directories.push(home.join(".local/share/applications"));
        directories.push(home.join("Applications"));
    }
    directories.sort();
    directories.dedup();
    directories
}

fn desktop_exec_args(command: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut token = String::new();
    let mut quoted = false;
    let mut escaped = false;
    let mut started = false;
    for ch in command.chars() {
        if escaped {
            token.push(ch);
            escaped = false;
            started = true;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
            started = true;
        } else if ch.is_whitespace() && !quoted {
            if started {
                args.push(token.replace("%%", "%"));
                token.clear();
                started = false;
            }
        } else {
            token.push(ch);
            started = true;
        }
    }
    if escaped || quoted {
        return None;
    }
    if started {
        args.push(token.replace("%%", "%"));
    }
    Some(args)
}

fn shortcut_matches_text(text: &str, entry: &str) -> bool {
    let mut section = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line == "[Desktop Entry]";
            continue;
        }
        if section {
            if let Some(command) = line.strip_prefix("Exec=") {
                if let Some(args) = desktop_exec_args(command) {
                    let launcher = args
                        .first()
                        .and_then(|arg| Path::new(arg).file_name())
                        .and_then(|name| name.to_str());
                    if launcher.is_some_and(|name| {
                        matches!(
                            name,
                            "peligames" | "pelinstall" | "PeliGames" | "Pelinstall"
                        ) || (name.to_ascii_lowercase().starts_with("peligames")
                            && name.ends_with(".AppImage"))
                    }) && args.len() == 3
                        && args[1] == "--launch-game"
                        && args[2] == entry
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn read_shortcut(file: &Path) -> Result<Option<String>, String> {
    if file.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
        return Ok(None);
    }
    let metadata = match fs::symlink_metadata(file) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_file() || metadata.len() > 65536 {
        return Ok(None);
    }
    let mut options = fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW);
    }
    let opened = options.open(file).map_err(|e| e.to_string())?;
    let mut text = String::new();
    if let Err(error) = opened.take(65537).read_to_string(&mut text) {
        if error.kind() == ErrorKind::InvalidData {
            return Ok(None);
        }
        return Err(error.to_string());
    }
    Ok((text.len() <= 65536).then_some(text))
}

fn shortcut_icon(text: &str) -> Option<PathBuf> {
    let mut desktop_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            desktop_entry = line == "[Desktop Entry]";
        } else if desktop_entry && let Some(value) = line.strip_prefix("Icon=") {
            // These are file paths, not icon theme identifiers.
            let value = value.replace(r"\\", r"\");
            let path = PathBuf::from(value);
            return path.is_absolute().then_some(path);
        }
    }
    None
}

fn shortcut_files(directories: &[PathBuf]) -> Result<BTreeSet<PathBuf>, String> {
    let mut files = BTreeSet::new();
    for directory in directories {
        let resolved = match directory.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        };
        for file in fs::read_dir(resolved).map_err(|e| e.to_string())? {
            let path = file.map_err(|e| e.to_string())?.path();
            if path.extension().is_some_and(|ext| ext == "desktop") {
                files.insert(path);
            }
        }
    }
    Ok(files)
}

fn remove_shortcuts_at(
    directories: &[PathBuf],
    entries: &BTreeSet<String>,
) -> Result<BTreeSet<PathBuf>, String> {
    let mut icons = BTreeSet::new();
    for path in shortcut_files(directories)? {
        if let Some(text) = read_shortcut(&path)?
            && entries
                .iter()
                .any(|entry| shortcut_matches_text(&text, entry))
        {
            fs::remove_file(&path).map_err(|error| error.to_string())?;
            icons.extend(shortcut_icon(&text));
        }
    }
    Ok(icons)
}

pub fn referenced_shortcut_icons(directories: &[PathBuf]) -> Result<BTreeSet<PathBuf>, String> {
    let mut icons = BTreeSet::new();
    for path in shortcut_files(directories)? {
        if let Some(text) = read_shortcut(&path)? {
            icons.extend(shortcut_icon(&text));
        }
    }
    Ok(icons)
}

#[derive(Debug)]
pub struct RemovedInstallation {
    pub entries: BTreeSet<String>,
    pub shortcut_icons: BTreeSet<PathBuf>,
}

pub fn copy_dependents_at<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    roots: &BTreeSet<String>,
    prefix: &Path,
) -> Result<Vec<String>, String> {
    let mut result = Vec::new();
    for directory in roots {
        let root = Path::new(directory);
        let metadata = root.join("copy.json");
        if !metadata.is_file() {
            continue;
        }
        let copy: serde_json::Value =
            serde_json::from_slice(&fs::read(&metadata).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())?;
        if copy["kind"] != "overlay" {
            continue;
        }
        let source = copy["source"]
            .as_str()
            .ok_or("Referência de cópia inválida.")?;
        if same_location(Path::new(source), prefix) {
            let Some(record) =
                installation_registry::read::<InstallationRecord<A, GameProfile, K>>(index, root)?
            else {
                continue;
            };
            result.push(record.name);
        }
    }
    Ok(result)
}

pub fn ensure_no_copy_dependents_at<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    roots: &BTreeSet<String>,
    prefix: &Path,
) -> Result<(), String> {
    let copies = copy_dependents_at::<A, K>(index, roots, prefix)?;
    if copies.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Prefixo reservado como base de {} cópia(s) overlay: {}. Use as cópias; remova seus arquivos para liberar a base.",
            copies.len(),
            copies.join(", ")
        ))
    }
}

fn overlay_copy_entry<A: Metadata + Default, K: Metadata + Default>(
    directory: &Path,
    record: &InstallationRecord<A, GameProfile, K>,
    path: &str,
) -> bool {
    directory.join("copy.json").is_file()
        && record.entries.iter().any(|entry| {
            entry.path == path
                && entry
                    .profile
                    .as_ref()
                    .is_some_and(|p| p.kind == ProfileKind::Overlay)
        })
}

fn record_of<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    path: &str,
) -> Result<Option<(PathBuf, InstallationRecord<A, GameProfile, K>)>, String> {
    for directory in installation_records::destinations(index)? {
        let root = Path::new(&directory);
        let Some(record) =
            installation_registry::read::<InstallationRecord<A, GameProfile, K>>(index, root)?
        else {
            continue;
        };
        if record.entries.iter().any(|entry| entry.path == path) {
            return Ok(Some((root.to_path_buf(), record)));
        }
    }
    Ok(None)
}

fn remove_shortcut_from_library_at<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    path: &str,
    shortcut_id: &str,
) -> Result<(), String> {
    let Some((_, mut record)) = record_of::<A, K>(index, path)? else {
        return Err("Entrada não registrada na biblioteca PeliGames.".into());
    };
    let removed: Vec<String> = record
        .entries
        .iter()
        .filter(|entry| entry.shortcut.as_deref() == Some(shortcut_id))
        .map(|entry| entry.path.clone())
        .collect();
    for profile in record
        .entries
        .iter()
        .filter(|entry| entry.shortcut.as_deref() == Some(shortcut_id))
        .filter_map(|entry| entry.profile.as_ref())
    {
        game_profiles::remove(profile)?;
    }
    record
        .entries
        .retain(|entry| entry.shortcut.as_deref() != Some(shortcut_id));
    record
        .overrides
        .retain(|item| !removed.contains(&item.source));
    installation_registry::store(index, &record)
}

/// Removes only the library registration for `path`, preserving game files, prefix, and saves.
pub fn remove_entry_at<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    path: &str,
) -> Result<(), String> {
    installation_records::with_library_lock(index, || {
        let mut roots = installation_records::destinations(index)?;
        let previous_roots = roots.clone();
        let executable = Path::new(path).canonicalize().ok().filter(|p| p.is_file());
        for directory in previous_roots.iter() {
            let root = Path::new(directory);
            let mut record = match installation_registry::read::<
                InstallationRecord<A, GameProfile, K>,
            >(index, root)?
            {
                Some(record) => record,
                None => {
                    if executable.as_ref().is_some_and(|exe| {
                        root.canonicalize().is_ok_and(|base| exe.starts_with(base))
                    }) {
                        roots.remove(directory);
                    }
                    continue;
                }
            };
            if !record.entries.iter().any(|entry| entry.path == path) {
                continue;
            }
            if let Some(entry) = record.entries.iter().find(|entry| entry.path == path) {
                ensure_no_copy_dependents_at::<A, K>(index, &roots, Path::new(&entry.prefix))?;
            }
            if overlay_copy_entry(root, &record, path) {
                return Err(
                    "Use Desinstalar para remover esta cópia overlay e liberar sua referência com segurança."
                        .into(),
                );
            }
            record.entries.retain(|entry| entry.path != path);
            record.overrides.retain(|item| item.source != path);
            if !path.starts_with("peligames:") {
                record.overrides.push(EntryOverride {
                    source: path.into(),
                    name: String::new(),
                    proton: record.proton.clone(),
                    executable: String::new(),
                    prefix: None,
                    advanced: None,
                    cover_url: None,
                });
            }
            installation_registry::store(index, &record)?;
        }
        if roots != previous_roots {
            write_json(index, &roots)?;
        }
        Ok(())
    })
}

/// Uninstalls a PeliGames installation entry (and siblings sharing the prefix) according to `options`.
pub fn uninstall_at<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    logs_base: &Path,
    path: &str,
    shortcut_dirs: &[PathBuf],
    options: UninstallOptions,
    prefix_in_use: impl Fn(&Path) -> bool,
) -> Result<RemovedInstallation, String> {
    installation_records::with_library_lock(index, || {
        if let Some((_, record)) = record_of::<A, K>(index, path)? {
            if let Some(shortcut_id) = record
                .entries
                .iter()
                .find(|entry| entry.path == path && entry.profile.is_some())
                .and_then(|entry| entry.shortcut.as_deref())
            {
                let removed: BTreeSet<_> = record
                    .entries
                    .iter()
                    .filter(|entry| entry.shortcut.as_deref() == Some(shortcut_id))
                    .map(|entry| entry.path.clone())
                    .collect();
                for id in &removed {
                    if options.remove_settings {
                        game_logs::remove_at(logs_base, id, &prefix_in_use)?;
                    }
                }
                let shortcut_icons = remove_shortcuts_at(shortcut_dirs, &removed)?;
                remove_shortcut_from_library_at::<A, K>(index, path, shortcut_id)?;
                return Ok(RemovedInstallation {
                    entries: removed,
                    shortcut_icons,
                });
            }
        }

        let mut roots = installation_records::destinations(index)?;
        for directory in roots.clone() {
            let root = Path::new(&directory);
            let Some(record) =
                installation_registry::read::<InstallationRecord<A, GameProfile, K>>(index, root)?
            else {
                continue;
            };
            if directory != path && !record.entries.iter().any(|entry| entry.path == path) {
                continue;
            }
            let canonical = match root.canonicalize() {
                Ok(resolved) => resolved,
                Err(error) if error.kind() == ErrorKind::NotFound => root.to_path_buf(),
                Err(error) => return Err(error.to_string()),
            };
            if Path::new(&record.directory) != canonical {
                return Err("O destino registrado foi redirecionado.".into());
            }
            let raw_prefix = record
                .entries
                .iter()
                .find(|entry| entry.path == path)
                .map(|entry| entry.prefix.clone())
                .unwrap_or_else(|| record.prefix.clone());
            let prefix = PathBuf::from(&raw_prefix);
            ensure_no_copy_dependents_at::<A, K>(index, &roots, &prefix)?;
            if !options.remove_prefix && overlay_copy_entry(root, &record, path) {
                return Err(
                    "Para desinstalar um overlay, mantenha marcada a remoção do prefixo. A base e as outras cópias serão preservadas."
                        .into(),
                );
            }

            let mut affected = Vec::new();
            let mut shortcut_entries = BTreeSet::new();
            let mut managed = false;
            let mut profiles = Vec::new();

            for destination in &roots {
                let other_root = Path::new(destination);
                let Some(mut other) = installation_registry::read::<
                    InstallationRecord<A, GameProfile, K>,
                >(index, other_root)?
                else {
                    continue;
                };
                let same_prefix = |entry: &installation_records::InstalledEntry<A, GameProfile>| {
                    Path::new(&entry.prefix) == prefix
                        || entry
                            .profile
                            .as_ref()
                            .is_some_and(|profile| Path::new(&profile.base) == prefix)
                };
                let any = other.entries.iter().any(same_prefix);
                if any || (destination == &directory && other.entries.is_empty()) {
                    let other_canonical = match other_root.canonicalize() {
                        Ok(resolved) => resolved,
                        Err(error) if error.kind() == ErrorKind::NotFound => {
                            other_root.to_path_buf()
                        }
                        Err(error) => return Err(error.to_string()),
                    };
                    if Path::new(&other.directory) != other_canonical {
                        return Err("Destino registrado inválido.".into());
                    }
                    managed |= prefix == other_canonical.join("prefix")
                        || (prefix == other_canonical
                            && installation_layout::owned(&other_canonical));
                    profiles.extend(
                        other
                            .entries
                            .iter()
                            .filter(|entry| same_prefix(entry))
                            .filter_map(|entry| entry.profile.clone()),
                    );
                    let removed: BTreeSet<String> = other
                        .entries
                        .iter()
                        .filter(|entry| same_prefix(entry))
                        .map(|entry| entry.path.clone())
                        .collect();
                    shortcut_entries.extend(removed.iter().cloned());
                    other.entries.retain(|entry| !same_prefix(entry));
                    other
                        .overrides
                        .retain(|item| !removed.contains(&item.source));
                    for source in removed {
                        other.overrides.push(EntryOverride {
                            cover_url: None,
                            advanced: None,
                            source,
                            name: String::new(),
                            proton: String::new(),
                            executable: String::new(),
                            prefix: Some(prefix.to_string_lossy().into_owned()),
                        });
                    }
                    affected.push((destination.clone(), other));
                }
            }

            match fs::symlink_metadata(&prefix) {
                Ok(_) if !options.remove_prefix => {}
                Ok(metadata) => {
                    if metadata.file_type().is_symlink() || !metadata.is_dir() {
                        return Err("Não é permitido remover um prefixo redirecionado.".into());
                    }
                    if !managed && resolve_prefix(&raw_prefix, true)? != prefix {
                        return Err("Prefixo registrado inválido.".into());
                    }
                    if prefix_in_use(&prefix) {
                        return Err(
                            "Encerre os programas deste prefixo antes de desinstalar.".into()
                        );
                    }
                    for profile in &profiles {
                        game_profiles::remove(profile).map_err(|error| {
                            format!(
                                "Não foi possível remover o perfil de um jogo do launcher: {error}"
                            )
                        })?;
                    }
                    if !options.remove_settings && prefix == canonical {
                        installation_layout::clear_prefix_keeping_settings(&prefix)
                    } else {
                        match fs::remove_dir_all(&prefix) {
                            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
                            result => result,
                        }
                    }
                    .map_err(|e| format!("Não foi possível remover o prefixo: {e}"))?;
                }
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.to_string()),
            }

            shortcut_entries.insert(path.to_owned());
            if options.remove_settings {
                for entry in &shortcut_entries {
                    game_logs::remove_at(logs_base, entry, &prefix_in_use)?;
                }
            }

            let shortcut_icons = remove_shortcuts_at(shortcut_dirs, &shortcut_entries)
                .map_err(|error| format!(
                    "Não foi possível remover todos os atalhos. Tente desinstalar novamente: {error}"
                ))?;

            for (destination, remaining) in affected {
                let destination_path = Path::new(&destination);
                if remaining.entries.is_empty() {
                    if options.remove_settings {
                        let _ = fs::remove_file(destination_path.join("copy.json"));
                        match fs::remove_file(destination_path.join("installation.json")) {
                            Err(error) if error.kind() != ErrorKind::NotFound => {
                                return Err(error.to_string());
                            }
                            _ => {}
                        }
                        installation_layout::remove_leftovers(destination_path, &prefix);
                        installation_registry::forget(index, destination_path)?;
                    } else {
                        installation_registry::store(index, &remaining)?;
                    }
                    roots.remove(&destination);
                } else {
                    installation_registry::store(index, &remaining)?;
                }
            }

            write_json(index, &roots)?;
            return Ok(RemovedInstallation {
                entries: shortcut_entries,
                shortcut_icons,
            });
        }

        Err("Entrada não registrada na biblioteca PeliGames.".into())
    })
}

pub fn request_steam_uninstall(app_id: &str) -> Result<(), String> {
    if !app_id.chars().all(|c| c.is_ascii_digit())
        || app_id.parse::<u64>().ok().filter(|&id| id > 0).is_none()
    {
        return Err("AppID Steam inválido.".into());
    }
    Command::new("xdg-open")
        .env_remove("LD_LIBRARY_PATH")
        .arg(format!("steam://uninstall/{app_id}"))
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{installation_records::InstalledEntry, paths};

    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    struct TestSettings(std::collections::BTreeMap<String, serde_json::Value>);

    fn setup_installation(
        base: &Path,
        folder_name: &str,
        owned: bool,
    ) -> (PathBuf, PathBuf, PathBuf, String) {
        let index = paths::layout::join(&base.join("config"), "installed-destinations.json");
        let directory = base.join("games").join(folder_name);
        let prefix = if owned {
            directory.clone()
        } else {
            directory.join("prefix")
        };
        let exe = prefix.join("drive_c/game.exe");
        fs::create_dir_all(&directory).unwrap();
        if owned {
            installation_layout::claim(&directory).unwrap();
        }
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, b"MZ\x90\0").unwrap();
        fs::write(prefix.join("system.reg"), b"WINE REGISTRY\n").unwrap();
        let path = format!("peligames:{}", uuid::Uuid::new_v4());
        let entry = InstalledEntry::<TestSettings, GameProfile> {
            discovery_source: None,
            recommended: false,
            shortcut: None,
            profile: None,
            launch_arguments: Vec::new(),
            advanced: Default::default(),
            name: folder_name.into(),
            path: path.clone(),
            directory: exe.parent().unwrap().to_string_lossy().into_owned(),
            executable: exe.to_string_lossy().into_owned(),
            prefix: prefix.to_string_lossy().into_owned(),
            proton: "/fixture/proton".into(),
            cover_url: None,
            launcher: "PeliGames".into(),
        };
        let record = InstallationRecord::<TestSettings, GameProfile, ProfileKind> {
            name: folder_name.into(),
            directory: directory.to_string_lossy().into_owned(),
            prefix: prefix.to_string_lossy().into_owned(),
            proton: "/fixture/proton".into(),
            installer: String::new(),
            cover_url: None,
            entries: vec![entry],
            selected_executable: Some(exe.to_string_lossy().into_owned()),
            overrides: vec![],
            baseline: vec![],
            known_shortcuts: None,
            launcher_games: vec![],
            install_shortcuts: None,
            profile_kind: ProfileKind::default(),
        };
        installation_registry::store(&index, &record).unwrap();
        let mut roots = installation_records::destinations(&index).unwrap();
        roots.insert(record.directory.clone());
        write_json(&index, &roots).unwrap();
        (index, directory, prefix, path)
    }

    #[test]
    fn uninstall_options_preserve_or_remove_prefix_settings_logs_and_shortcuts() {
        let base =
            std::env::temp_dir().join(format!("peligames-core-uninstall-{}", uuid::Uuid::new_v4()));
        let logs = base.join("game-logs");
        let shortcuts = base.join("shortcuts");
        fs::create_dir_all(&shortcuts).unwrap();

        // 1. remove_entry_at removes registration only and keeps everything on disk.
        let (index, dir, _prefix, path) = setup_installation(&base, "entry-only", true);
        let shortcut = shortcuts.join("entry-only.desktop");
        fs::write(
            &shortcut,
            format!("[Desktop Entry]\nExec=/usr/bin/peligames --launch-game \"{path}\"\n"),
        )
        .unwrap();
        remove_entry_at::<TestSettings, ProfileKind>(&index, &path).unwrap();
        assert!(dir.join("drive_c/game.exe").is_file());
        assert!(dir.join("installation.json").is_file());
        assert!(shortcut.is_file());

        // 2. remove_prefix: true, remove_settings: false clears prefix files and keeps installation.json & logs.
        let (index, dir, _, path) = setup_installation(&base, "prefix-only", true);
        let log_root = game_logs::prepare_root_at(
            &logs,
            &path,
            "prefix-only",
            &dir.join("drive_c/game.exe"),
            &dir,
        )
        .unwrap();
        fs::create_dir_all(log_root.join("current")).unwrap();
        fs::write(log_root.join("current/execution.log"), "keep log").unwrap();
        uninstall_at::<TestSettings, ProfileKind>(
            &index,
            &logs,
            &path,
            std::slice::from_ref(&shortcuts),
            UninstallOptions {
                remove_prefix: true,
                remove_settings: false,
            },
            |_| false,
        )
        .unwrap();
        assert!(!dir.join("drive_c").exists());
        assert!(dir.join("installation.json").is_file());
        assert!(log_root.join("current/execution.log").is_file());

        // 3. remove_prefix: false, remove_settings: true keeps game/prefix files, removes logs & installation.json.
        let (index, dir, _, path) = setup_installation(&base, "settings-only", true);
        let log_root = game_logs::prepare_root_at(
            &logs,
            &path,
            "settings-only",
            &dir.join("drive_c/game.exe"),
            &dir,
        )
        .unwrap();
        fs::create_dir_all(log_root.join("current")).unwrap();
        uninstall_at::<TestSettings, ProfileKind>(
            &index,
            &logs,
            &path,
            std::slice::from_ref(&shortcuts),
            UninstallOptions {
                remove_prefix: false,
                remove_settings: true,
            },
            |_| false,
        )
        .unwrap();
        assert!(dir.join("drive_c/game.exe").is_file());
        assert!(!dir.join("installation.json").exists());
        assert!(!log_root.exists());

        // 4. Both checked: removes prefix, logs, installation.json, shortcuts and index entry.
        let (index, dir, _, path) = setup_installation(&base, "remove-all", true);
        let log_root = game_logs::prepare_root_at(
            &logs,
            &path,
            "remove-all",
            &dir.join("drive_c/game.exe"),
            &dir,
        )
        .unwrap();
        let shortcut = shortcuts.join("remove-all.desktop");
        fs::write(
            &shortcut,
            format!("[Desktop Entry]\nExec=/usr/bin/peligames --launch-game \"{path}\"\n"),
        )
        .unwrap();
        uninstall_at::<TestSettings, ProfileKind>(
            &index,
            &logs,
            &path,
            std::slice::from_ref(&shortcuts),
            UninstallOptions::default(),
            |_| false,
        )
        .unwrap();
        assert!(!dir.exists());
        assert!(!log_root.exists());
        assert!(!shortcut.exists());
        assert!(
            !installation_records::destinations(&index)
                .unwrap()
                .contains(&dir.to_string_lossy().into_owned())
        );

        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn overlay_copy_protection_blocks_base_removal_and_requires_prefix_removal() {
        let base = std::env::temp_dir().join(format!(
            "peligames-core-overlay-guard-{}",
            uuid::Uuid::new_v4()
        ));
        let (index, base_dir, base_prefix, base_path) =
            setup_installation(&base, "base-game", true);
        let copy_dir = base.join("games/copy-game");
        let overlay_root = copy_dir
            .join(".peligames-overlay/profiles")
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&copy_dir).unwrap();
        installation_layout::claim(&copy_dir).unwrap();
        fs::create_dir_all(copy_dir.join("drive_c")).unwrap();
        fs::create_dir_all(&overlay_root).unwrap();
        fs::write(copy_dir.join("drive_c/game.exe"), b"MZ").unwrap();
        fs::write(copy_dir.join("system.reg"), b"WINE REGISTRY\n").unwrap();
        fs::write(
            copy_dir.join("copy.json"),
            serde_json::to_vec(&serde_json::json!({
                "kind": "overlay",
                "source": base_prefix.to_string_lossy(),
            }))
            .unwrap(),
        )
        .unwrap();
        let copy_path = format!("peligames:{}", uuid::Uuid::new_v4());
        let copy_record = InstallationRecord::<TestSettings, GameProfile, ProfileKind> {
            name: "copy-game".into(),
            directory: copy_dir.to_string_lossy().into_owned(),
            prefix: copy_dir.to_string_lossy().into_owned(),
            proton: "/fixture/proton".into(),
            installer: String::new(),
            cover_url: None,
            entries: vec![InstalledEntry {
                discovery_source: None,
                recommended: false,
                shortcut: None,
                profile: Some(GameProfile {
                    kind: ProfileKind::Overlay,
                    base: base_prefix.to_string_lossy().into_owned(),
                    root: overlay_root.to_string_lossy().into_owned(),
                    flat_copy: true,
                }),
                launch_arguments: Vec::new(),
                advanced: Default::default(),
                name: "copy-game".into(),
                path: copy_path.clone(),
                directory: copy_dir.join("drive_c").to_string_lossy().into_owned(),
                executable: copy_dir
                    .join("drive_c/game.exe")
                    .to_string_lossy()
                    .into_owned(),
                prefix: copy_dir.to_string_lossy().into_owned(),
                proton: "/fixture/proton".into(),
                cover_url: None,
                launcher: "PeliGames".into(),
            }],
            selected_executable: None,
            overrides: vec![],
            baseline: vec![],
            known_shortcuts: None,
            launcher_games: vec![],
            install_shortcuts: None,
            profile_kind: ProfileKind::Overlay,
        };
        installation_registry::store(&index, &copy_record).unwrap();
        let mut roots = installation_records::destinations(&index).unwrap();
        roots.insert(copy_record.directory.clone());
        write_json(&index, &roots).unwrap();

        let logs = base.join("game-logs");
        // Base cannot be uninstalled while overlay depends on it.
        assert!(
            uninstall_at::<TestSettings, ProfileKind>(
                &index,
                &logs,
                &base_path,
                &[],
                UninstallOptions::default(),
                |_| false,
            )
            .is_err()
        );
        assert!(base_dir.exists());

        // Overlay cannot skip prefix removal.
        assert!(
            uninstall_at::<TestSettings, ProfileKind>(
                &index,
                &logs,
                &copy_path,
                &[],
                UninstallOptions {
                    remove_prefix: false,
                    remove_settings: true,
                },
                |_| false,
            )
            .is_err()
        );

        // Removing overlay unlocks base.
        uninstall_at::<TestSettings, ProfileKind>(
            &index,
            &logs,
            &copy_path,
            &[],
            UninstallOptions::default(),
            |_| false,
        )
        .unwrap();
        uninstall_at::<TestSettings, ProfileKind>(
            &index,
            &logs,
            &base_path,
            &[],
            UninstallOptions::default(),
            |_| false,
        )
        .unwrap();
        assert!(!base_dir.exists());
        fs::remove_dir_all(base).unwrap();
    }
}
