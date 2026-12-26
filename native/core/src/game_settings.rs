//! Per-game settings updates, executable choice resolution, launcher shortcuts, and desktop shortcuts.

use crate::{
    advanced_settings::AdvancedSettings,
    game_profiles::{self, GameProfile, ProfileKind},
    game_reset,
    installation_layout,
    installation_records::{
        self, EntryOverride, InstallationRecord, InstalledEntry, copy_allows_executable,
        destinations, with_library_lock,
    },
    installation_registry,
    installation_targets::{self, Shortcut},
    installation_validation::{validate_executable, validate_proton},
    uninstall,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub type SettingsInstalledEntry = InstalledEntry<AdvancedSettings, GameProfile>;
pub type SettingsRecord = InstallationRecord<AdvancedSettings, GameProfile, ProfileKind>;

fn deserialize_proton<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let value = String::deserialize(d)?;
    Ok(crate::paths::migrated_runner_path(&value))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EntrySettings {
    #[serde(default)]
    pub advanced: Option<AdvancedSettings>,
    #[serde(default)]
    pub prefix: Option<String>,
    pub path: String,
    pub name: String,
    #[serde(deserialize_with = "deserialize_proton")]
    pub proton: String,
    pub executable: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherShortcut {
    pub id: String,
    pub name: String,
    pub executable: Option<String>,
    pub url: Option<String>,
    pub icon: Option<String>,
    pub in_library: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileOptions {
    pub kind: ProfileKind,
    pub overlay: bool,
    pub reflink: bool,
}

fn same_location(a: &Path, b: &Path) -> bool {
    a == b
        || a.canonicalize()
            .ok()
            .zip(b.canonicalize().ok())
            .is_some_and(|(a, b)| a == b)
}

fn validate_copy_paths(
    directory: &Path,
    current_prefix: &Path,
    requested_prefix: Option<&str>,
    executable: &Path,
) -> Result<(), String> {
    if !directory.join("copy.json").is_file() {
        return Ok(());
    }
    let prefix = current_prefix.canonicalize().map_err(|e| e.to_string())?;
    if requested_prefix.is_some_and(|value| !same_location(Path::new(value), &prefix)) {
        return Err(
            "Esta cópia deve manter seu próprio prefixo. A versão do Proton pode ser alterada sem trocar essa pasta."
                .into(),
        );
    }
    if !copy_allows_executable(directory, &prefix, executable) {
        return Err(
            "Selecione um executável dentro do prefixo da cópia ou da pasta compartilhada registrada para este jogo."
                .into(),
        );
    }
    Ok(())
}

/// Validates and persists changes to an installed PeliGames library entry.
pub fn update_settings_at(
    index: &Path,
    settings: EntrySettings,
    prefix_in_use: impl Fn(&Path) -> bool,
) -> Result<SettingsInstalledEntry, String> {
    with_library_lock(index, || {
        let name = settings.name.trim();
        if name.is_empty() {
            return Err("Informe o nome do jogo ou programa.".into());
        }
        let roots = destinations(index)?;
        for directory in &roots {
            let Some(mut record) =
                installation_registry::read::<SettingsRecord>(index, Path::new(directory))?
            else {
                continue;
            };
            let Some(entry) = record.entries.iter_mut().find(|e| e.path == settings.path) else {
                continue;
            };
            let executable = validate_executable(&settings.executable)?;
            let requested_proton = if settings.proton.trim().is_empty() {
                entry.proton.as_str()
            } else {
                settings.proton.as_str()
            };
            if requested_proton.trim().is_empty() {
                return Err("Selecione uma versão do Proton antes de iniciar este jogo.".into());
            }
            let proton = validate_proton(requested_proton)?;
            uninstall::ensure_no_copy_dependents_at::<AdvancedSettings, ProfileKind>(
                index,
                &roots,
                Path::new(&entry.prefix),
            )?;
            validate_copy_paths(
                Path::new(directory),
                Path::new(&entry.prefix),
                settings.prefix.as_deref(),
                &executable,
            )?;

            if let Some(prefix) = settings.prefix.as_deref() {
                if prefix != entry.prefix {
                    if prefix_in_use(Path::new(&entry.prefix)) {
                        return Err("Encerre os programas do prefixo atual antes de alterá-lo.".into());
                    }
                    let resolved = uninstall::resolve_prefix(prefix, true)?;
                    if prefix_in_use(&resolved) {
                        return Err("Encerre os programas deste prefixo antes de alterá-lo.".into());
                    }
                    entry.prefix = resolved.to_string_lossy().into_owned();
                }
            }
            if let Some(advanced) = &settings.advanced {
                advanced.validate_runner(&proton)?;
                entry.advanced = advanced.clone();
            }
            entry.name = name.into();
            entry.proton = proton.to_string_lossy().into_owned();
            if Path::new(&entry.executable) != executable {
                entry.launch_arguments.clear();
                entry.discovery_source = None;
            }
            entry.executable = executable.to_string_lossy().into_owned();
            entry.directory = executable
                .parent()
                .ok_or("Diretório inválido.")?
                .to_string_lossy()
                .into_owned();
            let updated = entry.clone();
            record.overrides.retain(|item| item.source != settings.path);
            record.overrides.push(EntryOverride {
                cover_url: updated.cover_url.clone(),
                advanced: Some(updated.advanced.clone()),
                prefix: Some(updated.prefix.clone()),
                source: settings.path,
                name: updated.name.clone(),
                proton: updated.proton.clone(),
                executable: updated.executable.clone(),
            });
            installation_registry::store(index, &record)?;
            return Ok(updated);
        }
        Err("O registro desta instalação (installation.json) não foi encontrado. Remova a entrada da biblioteca e adicione o executável novamente para recriar o cadastro.".into())
    })
}

/// Resets tab-scoped `AdvancedSettings` of a registered PeliGames entry while preserving other tabs.
pub fn reset_peligames_settings_at(
    index: &Path,
    path: &str,
    section: game_reset::Section,
    prefix_in_use: impl Fn(&Path) -> bool,
) -> Result<SettingsInstalledEntry, String> {
    let entry = {
        let _roots = destinations(index)?;
        let Some((_, record)) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(index, path)?
        else {
            return Err("Entrada não registrada na biblioteca PeliGames.".into());
        };
        record
            .entries
            .into_iter()
            .find(|e| e.path == path)
            .ok_or("Entrada não registrada na biblioteca PeliGames.")?
    };
    let next = game_reset::settings(entry.advanced.clone(), section);
    next.validate()?;
    update_settings_at(
        index,
        EntrySettings {
            path: entry.path,
            name: entry.name,
            proton: entry.proton,
            executable: entry.executable,
            prefix: Some(entry.prefix),
            advanced: Some(next),
        },
        prefix_in_use,
    )
}

/// Installer-discovered entries use an absolute executable as their ID, with
/// the PeliGames namespace on GPUI records. Hand-added entries use UUIDs.
fn discovered_executable_path(id: &str) -> Option<&Path> {
    let path = Path::new(id.strip_prefix("peligames:").unwrap_or(id));
    path.is_absolute().then_some(path)
}

fn record_executable_choices(
    record: &SettingsRecord,
    path: &str,
) -> Vec<SettingsInstalledEntry> {
    if record.launcher_games.iter().any(|game| game == path)
        || record
            .entries
            .iter()
            .any(|entry| entry.path == path && entry.profile.is_some())
    {
        return record
            .entries
            .iter()
            .filter(|entry| entry.path == path)
            .cloned()
            .collect();
    }
    let separate = |candidate: &str| record.launcher_games.iter().any(|game| game == candidate);
    let selectable = |entry: &SettingsInstalledEntry| {
        entry.profile.is_none() && discovered_executable_path(&entry.path).is_some()
            && !separate(&entry.path)
    };
    let Some(template) = record
        .entries
        .iter()
        .find(|entry| entry.path == path)
        .or_else(|| {
            record
                .entries
                .iter()
                .find(|entry| selectable(entry))
        })
    else {
        return vec![];
    };
    if !selectable(template) {
        return vec![template.clone()];
    }
    let mut choices: Vec<_> = record
        .entries
        .iter()
        .filter(|entry| {
            selectable(entry) && Path::new(&entry.executable).is_file()
        })
        .cloned()
        .collect();
    for hidden in &record.overrides {
        let Some(executable) = discovered_executable_path(&hidden.source) else {
            continue;
        };
        if !hidden.executable.is_empty()
            || hidden.prefix.is_none()
            || separate(&hidden.source)
            || !executable.is_file()
            || choices.iter().any(|entry| entry.path == hidden.source)
        {
            continue;
        }
        let mut entry = template.clone();
        entry.path = hidden.source.clone();
        entry.executable = executable.to_string_lossy().into_owned();
        if let Some(folder) = executable.parent() {
            entry.directory = folder.to_string_lossy().into_owned();
        }
        if !hidden.name.is_empty() {
            entry.name.clone_from(&hidden.name);
        }
        if !hidden.proton.is_empty() {
            entry.proton.clone_from(&hidden.proton);
        }
        if let Some(advanced) = &hidden.advanced {
            entry.advanced = advanced.clone();
        }
        if let Some(cover) = &hidden.cover_url {
            entry.cover_url = Some(cover.clone());
        }
        entry.recommended = false;
        entry.discovery_source = None;
        entry.launch_arguments.clear();
        choices.push(entry);
    }
    choices
}

pub fn executable_choices_at(
    index: &Path,
    path: &str,
) -> Result<Vec<SettingsInstalledEntry>, String> {
    with_library_lock(index, || {
        for directory in destinations(index)? {
            let Some(record) =
                installation_registry::read::<SettingsRecord>(index, Path::new(&directory))?
            else {
                continue;
            };
            if record.entries.iter().any(|entry| entry.path == path) {
                return Ok(record_executable_choices(&record, path));
            }
        }
        Ok(vec![])
    })
}

pub fn choose_executable_at(index: &Path, path: &str) -> Result<SettingsInstalledEntry, String> {
    with_library_lock(index, || {
        for directory in destinations(index)? {
            let Some(mut record) =
                installation_registry::read::<SettingsRecord>(index, Path::new(&directory))?
            else {
                continue;
            };
            if !record.entries.iter().any(|entry| entry.path == path) {
                if let Some(restored) = record_executable_choices(&record, path)
                    .into_iter()
                    .find(|entry| entry.path == path)
                {
                    record.entries.push(restored);
                }
            }
            let Some(position) = record.entries.iter().position(|entry| entry.path == path) else {
                continue;
            };
            let mut chosen = record.entries[position].clone();
            let is_alternative = |entry: &SettingsInstalledEntry| {
                entry.profile.is_none() && discovered_executable_path(&entry.path).is_some()
                    && !record.launcher_games.contains(&entry.path)
            };
            let choose_primary = is_alternative(&chosen);
            let hidden: Vec<_> = record.entries.iter().filter(|entry| {
                choose_primary && entry.path != path && is_alternative(entry)
            }).cloned().collect();
            if choose_primary {
                record.selected_executable = Some(chosen.executable.clone());
            }
            if !record.overrides.iter().any(|item| item.source == path && !item.executable.is_empty()) {
                chosen.name = record.name.clone();
            }
            let hidden_ids: std::collections::BTreeSet<_> =
                hidden.iter().map(|entry| entry.path.as_str()).collect();
            record.entries.retain(|entry| !hidden_ids.contains(entry.path.as_str()));
            record.overrides.retain(|item| {
                !hidden_ids.contains(item.source.as_str()) && item.source != path
            });
            for entry in &hidden {
                record.overrides.push(EntryOverride {
                    cover_url: entry.cover_url.clone(),
                    advanced: Some(entry.advanced.clone()),
                    source: entry.path.clone(),
                    name: entry.name.clone(),
                    proton: entry.proton.clone(),
                    executable: String::new(),
                    prefix: Some(entry.prefix.clone()),
                });
            }
            record.overrides.push(EntryOverride {
                cover_url: chosen.cover_url.clone(),
                advanced: Some(chosen.advanced.clone()),
                prefix: Some(chosen.prefix.clone()),
                source: chosen.path.clone(),
                name: chosen.name.clone(),
                proton: chosen.proton.clone(),
                executable: chosen.executable.clone(),
            });
            if let Some(entry) = record.entries.iter_mut().find(|entry| entry.path == path) {
                *entry = chosen.clone();
            }
            installation_registry::store(index, &record)?;
            return Ok(chosen);
        }
        Err("Entrada não registrada na biblioteca PeliGames.".into())
    })
}

fn record_shortcuts(record: &SettingsRecord) -> Vec<Shortcut> {
    let prefix = Path::new(&record.prefix);
    installation_targets::epic_games(prefix)
        .into_iter()
        .chain(installation_targets::shortcut_files(prefix))
        .filter(|item| {
            let own = match &record.install_shortcuts {
                Some(list) => list.iter().any(|path| Path::new(path) == item.file),
                None => !record.entries.iter().any(|entry| {
                    entry
                        .executable
                        .eq_ignore_ascii_case(item.target.as_deref().unwrap_or(Path::new("")).to_string_lossy().as_ref())
                }),
            };
            !own
        })
        .collect()
}

pub fn launcher_shortcuts_at(index: &Path, path: &str) -> Result<Vec<LauncherShortcut>, String> {
    with_library_lock(index, || {
        let Some((_, record)) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(index, path)?
        else {
            return Ok(vec![]);
        };
        if record
            .entries
            .iter()
            .any(|entry| entry.path == path && entry.profile.is_some())
        {
            return Ok(vec![]);
        }
        Ok(record_shortcuts(&record)
            .into_iter()
            .map(|item| LauncherShortcut {
                in_library: record
                    .entries
                    .iter()
                    .any(|entry| entry.shortcut.as_deref() == Some(item.file.to_string_lossy().as_ref())),
                id: item.file.to_string_lossy().into_owned(),
                name: item.label,
                executable: item.target.map(|target| target.to_string_lossy().into_owned()),
                url: item.url,
                icon: item.icon.map(|icon| icon.to_string_lossy().into_owned()),
            })
            .collect())
    })
}

fn shortcut_program(
    record: &SettingsRecord,
    item: Shortcut,
) -> Result<(String, Vec<String>), String> {
    if let Some(target) = item.target {
        return Ok((target.to_string_lossy().into_owned(), item.arguments));
    }
    let url = item.url.ok_or("Atalho sem destino.")?;
    let start = Path::new(&record.prefix).join("drive_c/windows/system32/start.exe");
    if !start.is_file() {
        return Err("O prefixo não tem o start.exe do Wine.".into());
    }
    Ok((start.to_string_lossy().into_owned(), vec![url]))
}

pub fn shortcut_launch_at(
    index: &Path,
    path: &str,
    id: &str,
) -> Result<(String, Vec<String>), String> {
    with_library_lock(index, || {
        let (_, record) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(index, path)?
        .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        let item = record_shortcuts(&record)
            .into_iter()
            .find(|item| item.file.to_string_lossy() == id)
            .ok_or("Atalho não encontrado no prefixo.")?;
        shortcut_program(&record, item)
    })
}

pub fn profile_options_at(index: &Path, path: &str) -> Result<ProfileOptions, String> {
    with_library_lock(index, || {
        let (_, record) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(index, path)?
        .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        let reflink = game_profiles::reflink_available(Path::new(&record.prefix))
            && game_profiles::reflink_available(Path::new(&record.directory));
        Ok(ProfileOptions {
            kind: record.profile_kind,
            overlay: game_profiles::overlay_available(),
            reflink,
        })
    })
}

pub fn set_profile_kind_at(
    index: &Path,
    path: &str,
    kind: ProfileKind,
) -> Result<ProfileOptions, String> {
    with_library_lock(index, || {
        let (_, mut record) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(index, path)?
        .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        record.profile_kind = kind;
        installation_registry::store(index, &record)?;
        let reflink = game_profiles::reflink_available(Path::new(&record.prefix))
            && game_profiles::reflink_available(Path::new(&record.directory));
        Ok(ProfileOptions {
            kind: record.profile_kind,
            overlay: game_profiles::overlay_available(),
            reflink,
        })
    })
}

pub fn add_shortcut_to_library_at(
    index: &Path,
    path: &str,
    id: &str,
) -> Result<SettingsInstalledEntry, String> {
    with_library_lock(index, || {
        let (_, mut record) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(index, path)?
        .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        if let Some(existing) = record
            .entries
            .iter()
            .find(|entry| entry.shortcut.as_deref() == Some(id))
        {
            return Ok(existing.clone());
        }
        let launcher = record
            .entries
            .iter()
            .find(|entry| entry.path == path)
            .cloned()
            .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        let item = record_shortcuts(&record)
            .into_iter()
            .find(|item| item.file.to_string_lossy() == id)
            .ok_or("Atalho não encontrado no prefixo.")?;
        let name = item.label.clone();
        let folder = item.icon.as_ref().and_then(|icon| icon.parent()).map(Path::to_path_buf);
        let (executable, arguments) = shortcut_program(&record, item)?;
        let profiles =
            installation_layout::profiles_dir(Path::new(&record.directory), Path::new(&record.prefix))?;
        let profile =
            game_profiles::create(Path::new(&record.prefix), &profiles, record.profile_kind, &name)?;
        let directory = folder
            .or_else(|| Path::new(&executable).parent().map(Path::to_path_buf))
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let entry = SettingsInstalledEntry {
            discovery_source: Some("Atalho do launcher".into()),
            recommended: false,
            shortcut: Some(id.to_string()),
            launch_arguments: arguments.iter().map(|arg| profile.translate(arg)).collect(),
            advanced: launcher.advanced.clone(),
            name,
            path: format!("peligames:{}", uuid::Uuid::new_v4()),
            directory: profile.translate(&directory),
            executable: profile.translate(&executable),
            prefix: profile.prefix().to_string_lossy().into_owned(),
            proton: launcher.proton,
            cover_url: None,
            launcher: "PeliGames".into(),
            profile: Some(profile),
        };
        record.entries.push(entry.clone());
        installation_registry::store(index, &record)?;
        Ok(entry)
    })
}

pub fn remove_shortcut_from_library_at(
    index: &Path,
    path: &str,
    id: &str,
) -> Result<(), String> {
    with_library_lock(index, || {
        let (_, mut record) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(index, path)?
        .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        let removed: Vec<String> = record
            .entries
            .iter()
            .filter(|entry| entry.shortcut.as_deref() == Some(id))
            .map(|entry| entry.path.clone())
            .collect();
        for profile in record
            .entries
            .iter()
            .filter(|entry| entry.shortcut.as_deref() == Some(id))
            .filter_map(|entry| entry.profile.as_ref())
        {
            game_profiles::remove(profile)?;
        }
        record
            .entries
            .retain(|entry| entry.shortcut.as_deref() != Some(id));
        record
            .overrides
            .retain(|item| !removed.contains(&item.source));
        installation_registry::store(index, &record)?;
        Ok(())
    })
}

fn desktop_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn exec_arg(value: &str) -> Result<String, String> {
    if value.contains(['\0', '\n', '\r']) {
        return Err("Caminho inválido para o atalho.".into());
    }
    let mut quoted = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(ch);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    Ok(quoted)
}

/// Writes an XDG `.desktop` game launch shortcut file inside `directory`.
pub fn write_desktop_shortcut_at(
    directory: &Path,
    name: &str,
    entry: &str,
    launcher: &Path,
    icon: &str,
) -> Result<PathBuf, String> {
    let text = format!(
        "[Desktop Entry]\nVersion=1.0\nType=Application\nName={}\nComment=Executar com PeliGames\nExec={} --launch-game {}\nTerminal=false\nIcon={}\nCategories=Game;\n",
        desktop_value(name),
        exec_arg(&launcher.to_string_lossy())?,
        exec_arg(entry)?,
        desktop_value(icon),
    );
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join(format!("peligames-{}.desktop", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// Validates that `proton` supports Winetricks when required by `action`.
pub fn validate_winetricks_runner(proton: &Path, action: &str) -> Result<(), String> {
    if crate::installation_validation::native_wine(proton).is_some() {
        return Ok(());
    }
    if matches!(action, "install" | "winetricks-gui") && !proton.join("protonfixes").is_dir() {
        return Err(
            "O Proton selecionado não possui a pasta protonfixes exigida pelo UMU para executar o Winetricks. Nenhum instalador de componente foi iniciado. Use um runner compatível, como GE-Proton ou UMU-Proton."
                .into(),
        );
    }
    Ok(())
}

/// Builds a prefix maintenance command (`winecfg`, `regedit`, `explorer`, `uninstaller`, `winetricks-gui`, or `install`).
pub fn prepare_wine_tool_command(
    umu: &Path,
    proton: &Path,
    prefix: &Path,
    action: &str,
    packages: &[String],
    join_running: bool,
) -> std::process::Command {
    if let Some(wine) = crate::installation_validation::native_wine(proton) {
        let component = matches!(action, "install" | "winetricks-gui");
        let mut cmd = std::process::Command::new(if component {
            Path::new("winetricks")
        } else {
            &wine
        });
        peligames_mod_config::process::host_environment(&mut cmd);
        crate::installation_validation::wine_environment(&mut cmd, proton, prefix);
        if action == "install" {
            cmd.args(packages);
        } else if action == "winetricks-gui" {
            cmd.arg("--gui");
        } else {
            cmd.arg(action);
        }
        cmd.current_dir(prefix)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        return cmd;
    }
    let mut cmd = std::process::Command::new(umu);
    peligames_mod_config::process::host_environment(&mut cmd);
    cmd.arg(
        if matches!(action, "winecfg" | "regedit" | "explorer" | "uninstaller") {
            action
        } else {
            "winetricks"
        },
    );
    if action == "install" {
        cmd.args(packages);
    } else if action == "winetricks-gui" {
        cmd.arg("--gui");
    }
    cmd.env("WINEPREFIX", prefix)
        .env("PROTONPATH", proton)
        .env("GAMEID", "umu-default")
        .env("STORE", "none")
        .env(
            "PROTON_VERB",
            if join_running {
                "runinprefix"
            } else {
                "waitforexitandrun"
            },
        )
        .env("UMU_LOG", "1")
        .env_remove("UMU_NO_PROTON")
        .env_remove("WINETRICKS_SUPER_QUIET")
        .current_dir(prefix)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installation_validation::InstallationRequest;

    fn mz_exe(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"MZ").unwrap();
    }

    fn proton_runner(dir: &Path, body: &str) {
        fs::create_dir_all(dir).unwrap();
        let script = dir.join("proton");
        fs::write(&script, body).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn update_settings_executable_choice_and_tab_reset_roundtrip() {
        let root = std::env::temp_dir().join(format!(
            "peligames-game-settings-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).unwrap();
        let index = root.join("installed-destinations.json");
        let dest = root.join("game-dir");
        let exe_dir = root.join("bin");
        let exe1 = exe_dir.join("game.exe");
        let exe2 = exe_dir.join("launcher.exe");
        mz_exe(&exe1);
        mz_exe(&exe2);
        let proton = root.join("proton-ge");
        proton_runner(&proton, "UMU_USE_STEAM PROTON_ENABLE_WAYLAND");

        let added = installation_records::add_at::<AdvancedSettings, GameProfile, ProfileKind>(
            &index,
            InstallationRequest {
                name: "Test Game".into(),
                directory: dest.to_string_lossy().into_owned(),
                executable: exe1.to_string_lossy().into_owned(),
                proton: proton.to_string_lossy().into_owned(),
                cover_url: None,
            },
        )
        .unwrap();

        let mut adv = AdvancedSettings::default();
        adv.launch_options = Some("DXVK_HUD=fps %command% -dx11".into());
        adv.mangohud_enabled = Some(false);
        adv.mangohud_fps_limit = Some(90);
        adv.options.insert("steam_client".into(), true);
        adv.options.insert("wayland".into(), true);

        let updated = update_settings_at(
            &index,
            EntrySettings {
                path: added.path.clone(),
                name: "Renamed Game".into(),
                proton: proton.to_string_lossy().into_owned(),
                executable: exe2.to_string_lossy().into_owned(),
                prefix: None,
                advanced: Some(adv),
            },
            |_| false,
        )
        .unwrap();
        assert_eq!(updated.name, "Renamed Game");
        assert_eq!(updated.executable, exe2.canonicalize().unwrap().to_string_lossy());
        assert_eq!(updated.advanced.mangohud_fps_limit, Some(90));
        assert!(updated.advanced.on("steam_client"));

        let after_options_reset = reset_peligames_settings_at(
            &index,
            &added.path,
            game_reset::Section::Options,
            |_| false,
        )
        .unwrap();
        assert!(after_options_reset.advanced.launch_options.is_none());
        assert!(!after_options_reset.advanced.on("steam_client"));
        assert_eq!(after_options_reset.advanced.mangohud_fps_limit, Some(90));
        assert!(after_options_reset.advanced.on("wayland"));

        let choices = executable_choices_at(&index, &added.path).unwrap();
        assert_eq!(choices.len(), 1);
        let chosen = choose_executable_at(&index, &added.path).unwrap();
        assert_eq!(chosen.path, added.path);

        let shortcut_dir = root.join("desktop");
        let desktop_file = write_desktop_shortcut_at(
            &shortcut_dir,
            "Renamed Game",
            &added.path,
            Path::new("/usr/bin/peligames"),
            "applications-games",
        )
        .unwrap();
        assert!(fs::read_to_string(&desktop_file)
            .unwrap()
            .contains(&format!("--launch-game \"{}\"", added.path)));

        fs::remove_dir_all(root).unwrap();
    }
}
