//! Installation metadata shared by Rust desktop hosts; no GUI dependency.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeSet, fs, path::Path, sync::Mutex};
pub trait Metadata: Clone + Serialize + DeserializeOwned {}
impl<T: Clone + Serialize + DeserializeOwned> Metadata for T {}
pub trait RecordInfo: Metadata {
    fn name(&self) -> &str;
    fn directory(&self) -> &str;
}
fn deserialize_proton<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let value = String::deserialize(d)?;
    Ok(crate::paths::migrated_runner_path(&value))
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(bound(deserialize = "A: Deserialize<'de> + Default, P: Deserialize<'de>"))]
pub struct InstalledEntry<A: Default, P> {
    #[serde(default)]
    pub discovery_source: Option<String>,
    /// The clear favourite among the installation's executables (see `rank`).
    #[serde(default)]
    pub recommended: bool,
    /// Launcher shortcut this library entry opens (Programs panel).
    #[serde(default)]
    pub shortcut: Option<String>,
    /// Its own prefix, mirrored from the launcher's (overlay or reflink).
    #[serde(default)]
    pub profile: Option<P>,
    #[serde(default)]
    pub launch_arguments: Vec<String>,
    #[serde(default)]
    pub advanced: A,
    pub name: String,
    pub path: String,
    pub directory: String,
    pub executable: String,
    pub prefix: String,
    #[serde(deserialize_with = "deserialize_proton")]
    pub proton: String,
    pub cover_url: Option<String>,
    pub launcher: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(bound(deserialize = "A: Deserialize<'de>"))]
pub struct EntryOverride<A> {
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub advanced: Option<A>,
    #[serde(default)]
    pub prefix: Option<String>,
    pub source: String,
    pub name: String,
    #[serde(deserialize_with = "deserialize_proton")]
    pub proton: String,
    pub executable: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(bound(
    deserialize = "A: Deserialize<'de> + Default, P: Deserialize<'de>, K: Deserialize<'de> + Default"
))]
pub struct InstallationRecord<A: Default, P, K: Default> {
    pub name: String,
    pub directory: String,
    pub prefix: String,
    #[serde(deserialize_with = "deserialize_proton")]
    pub proton: String,
    pub installer: String,
    pub cover_url: Option<String>,
    pub entries: Vec<InstalledEntry<A, P>>,
    /// Explicit executable choice; rescans must not register new helpers as games.
    #[serde(default)]
    pub selected_executable: Option<String>,
    #[serde(default)]
    pub overrides: Vec<EntryOverride<A>>,
    /// Executables already in the prefix before the installer ran (Proton's own
    /// files, other games): never offered as this installation's game.
    #[serde(default)]
    pub baseline: Vec<String>,
    /// Shortcut targets already seen in the prefix. A launcher (EA app,
    /// Battle.net…) that installs a game adds a shortcut; new ones are offered.
    #[serde(default)]
    pub known_shortcuts: Option<Vec<String>>,
    /// Games a launcher installed (added or declined), by their executable or shortcut: separate
    /// games, never alternatives to another executable of the installation.
    #[serde(default)]
    pub launcher_games: Vec<String>,
    /// Shortcut files the installer created: later ones belong to games a
    /// launcher installed (Programs panel).
    #[serde(default)]
    pub install_shortcuts: Option<Vec<String>>,
    /// How profiles of this launcher's games are made.
    #[serde(default)]
    pub profile_kind: K,
    /// Whether the next game added from this launcher gets a profile of its own.
    #[serde(default)]
    pub separate_games: bool,
}

impl<A: Default, P, K: Default> InstallationRecord<A, P, K> {
    /// The game with this shortcut does not enter the library by itself again.
    pub fn remember_launcher_game(&mut self, shortcut: &str) {
        if !self.launcher_games.iter().any(|known| known == shortcut) {
            self.launcher_games.push(shortcut.into());
        }
    }
}

impl<A: Metadata + Default, P: Metadata, K: Metadata + Default> RecordInfo
    for InstallationRecord<A, P, K>
{
    fn name(&self) -> &str {
        &self.name
    }
    fn directory(&self) -> &str {
        &self.directory
    }
}
static LIBRARY_LOCK: Mutex<()> = Mutex::new(());
// The launcher and Pelinstall are separate processes sharing the same manifests.
fn process_lock(index: &Path) -> Result<fs::File, String> {
    fs::create_dir_all(index.parent().ok_or("Registro inválido.")?).map_err(|e| e.to_string())?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(index.with_extension("lock"))
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
    }
    Ok(file)
}
pub(crate) fn with_library_lock<T>(
    index: &Path,
    f: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let _guard = LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
    let _process_guard = process_lock(index)?;
    f()
}
pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    fs::create_dir_all(path.parent().ok_or("Destino inválido.")?).map_err(|e| e.to_string())?;
    let temp = path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
    fs::write(
        &temp,
        serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(temp);
        return Err(error.to_string());
    }
    Ok(())
}
pub fn destinations(index: &Path) -> Result<BTreeSet<String>, String> {
    match fs::read(index) {
        Ok(data) => serde_json::from_slice(&data)
            .map_err(|e| format!("Registro de instalações inválido: {e}")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(error.to_string()),
    }
}
/// Compare display names across registered PeliGames installations.
pub fn validate_available_name<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    index: &Path,
    name: &str,
    reinstall_directory: Option<&Path>,
) -> Result<(), String> {
    let name = name.trim().to_lowercase();
    let reinstall_directory = reinstall_directory.and_then(|path| path.canonicalize().ok());
    for directory in destinations(index)? {
        let directory = Path::new(&directory);
        if reinstall_directory.is_some() && directory.canonicalize().ok() == reinstall_directory
        {
            continue;
        }
        let Some(record) = crate::installation_registry::peek::<InstallationRecord<A, P, K>>(
            index, directory,
        )? else {
            continue;
        };
        // A folder kept on disk after its game left the library does not hold the name.
        if record.entries.is_empty() {
            continue;
        }
        if let Some(existing) = std::iter::once(record.name.as_str())
            .chain(record.entries.iter().map(|entry| entry.name.as_str()))
            .find(|existing| existing.trim().to_lowercase() == name)
        {
            return Err(format!(
                "Já existe um jogo ou programa cadastrado como «{existing}». Escolha outro nome."
            ));
        }
    }
    Ok(())
}

pub fn add_at<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    index: &Path,
    request: crate::installation_validation::InstallationRequest,
) -> Result<InstalledEntry<A, P>, String> {
    let _guard = LIBRARY_LOCK.lock().map_err(|e| e.to_string())?;
    let _process_guard = process_lock(index)?;
    let name = request.name.trim();
    if name.is_empty() {
        return Err("Confirme o nome do jogo ou programa.".into());
    }
    let executable = crate::installation_validation::validate_windows_program(&request.executable)?;
    let proton = crate::installation_validation::validate_proton(&request.proton)?;
    let mut directory = crate::installation_validation::absolute(&request.directory)?;
    // The add form may point at an older installation's prefix subfolder.
    // Resolve its recorded owner before applying new-destination validation.
    if directory.is_dir() && !directory.join("installation.json").exists() {
        let selected = directory.canonicalize().map_err(|e| e.to_string())?;
        if let Some(parent) = selected.parent() {
            if let Some(record) =
                crate::installation_registry::read::<InstallationRecord<A, P, K>>(index, parent)?
            {
                if Path::new(&record.directory).canonicalize().ok().as_deref() == Some(parent)
                    && Path::new(&record.prefix).canonicalize().ok().as_ref() == Some(&selected)
                    && crate::installation_layout::prefix_for(parent)
                        .canonicalize()
                        .ok()
                        .as_ref()
                        == Some(&selected)
                {
                    directory = parent.to_path_buf();
                }
            }
        }
    }
    crate::installation_layout::check_new_destination(&directory)?;
    let existing = if directory.is_dir() {
        directory = directory.canonicalize().map_err(|e| e.to_string())?;
        crate::installation_registry::read::<InstallationRecord<A, P, K>>(index, &directory)?
    } else {
        None
    };
    if let Some(record) = &existing {
        if Path::new(&record.directory) != directory {
            return Err("O destino registrado foi redirecionado.".into());
        }
        let prefix = crate::installation_layout::prefix_for(&directory);
        // A retry of the same registration returns the existing entry.
        if let Some(entry) = record.entries.iter().find(|entry| {
            Path::new(&entry.executable).canonicalize().ok().as_ref() == Some(&executable)
                && Path::new(&entry.prefix).canonicalize().ok().as_ref() == Some(&prefix)
        }) {
            let mut roots = destinations(index)?;
            roots.insert(record.directory.clone());
            write_json(index, &roots)?;
            return Ok(entry.clone());
        }
    }
    validate_available_name::<A, P, K>(index, name, None)?;
    let destination = crate::installation_destination::Destination::prepare(&directory)?;
    destination.conclude(add_in(index, &directory, name, &executable, &proton, request.cover_url, existing))
}

/// Registers the program in a folder that is already prepared.
fn add_in<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    index: &Path,
    directory: &Path,
    name: &str,
    executable: &Path,
    proton: &Path,
    cover_url: Option<String>,
    existing: Option<InstallationRecord<A, P, K>>,
) -> Result<InstalledEntry<A, P>, String> {
    let directory = directory.canonicalize().map_err(|e| e.to_string())?;
    if directory.parent().is_none() {
        return Err("Escolha uma pasta dedicada ao jogo.".into());
    }
    let prefix = crate::installation_layout::prefix_for(&directory);
    if fs::symlink_metadata(&prefix).is_ok_and(|m| m.file_type().is_symlink() || !m.is_dir()) {
        return Err("O prefixo deve ser uma pasta real dentro do destino.".into());
    }
    fs::create_dir_all(&prefix).map_err(|e| e.to_string())?;
    let entry = InstalledEntry::<A, P> {
        discovery_source: None,
        recommended: false,
        shortcut: None,
        profile: None,
        launch_arguments: Vec::new(),
        advanced: Default::default(),
        name: name.into(),
        path: format!("peligames:{}", uuid::Uuid::new_v4()),
        directory: executable
            .parent()
            .ok_or("Executável sem diretório.")?
            .to_string_lossy()
            .into_owned(),
        executable: executable.to_string_lossy().into_owned(),
        prefix: prefix.to_string_lossy().into_owned(),
        proton: proton.to_string_lossy().into_owned(),
        cover_url,
        launcher: "PeliGames".into(),
    };
    let mut record = existing.unwrap_or_else(|| InstallationRecord {
        name: entry.name.clone(),
        directory: directory.to_string_lossy().into_owned(),
        prefix: entry.prefix.clone(),
        proton: entry.proton.clone(),
        installer: String::new(),
        cover_url: entry.cover_url.clone(),
        entries: vec![],
        selected_executable: None,
        overrides: vec![],
        baseline: vec![],
        known_shortcuts: None,
        launcher_games: vec![],
        install_shortcuts: None,
        profile_kind: Default::default(),
        separate_games: false,
    });
    record.entries.push(entry.clone());
    record.overrides.push(EntryOverride {
        cover_url: entry.cover_url.clone(),
        advanced: None,
        prefix: None,
        source: entry.path.clone(),
        name: entry.name.clone(),
        proton: entry.proton.clone(),
        executable: entry.executable.clone(),
    });
    crate::installation_registry::store(index, &record)?;
    let mut roots = destinations(index)?;
    roots.insert(record.directory);
    write_json(index, &roots)?;
    Ok(entry)
}

pub fn excluded_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "setup",
        "unins",
        "uninstall",
        "vc_redist",
        "vcredist",
        "dxsetup",
        "crashreport",
        "unitycrashhandler",
        "ueprereqsetup",
        "ue4prereqsetup",
        "ue5prereqsetup",
        "redistributable",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
        || (name.starts_with("ndp") && name.as_bytes().get(3).is_some_and(u8::is_ascii_digit))
        || [
            "webview2runtimeinstaller",
            "crashpad",
            "crashreport",
            "cefsubprocess",
            "webhelper",
            "qtwebengine",
            "anticheat_setup",
            "anticheat_eos_setup",
            "dxwebsetup",
            "dotnetfx",
            "oalinst",
            "physx",
        ]
        .iter()
        .any(|part| name.contains(part))
}

pub fn excluded_directory(name: &str) -> bool {
    [
        ".peligames",
        "prefix",
        "logs",
        "windows",
        "$recycle.bin",
        "system volume information",
        "_commonredist",
        "commonredist",
        "_redist",
        "redist",
        "redistributables",
        "prerequisites",
        "package cache",
    ]
    .contains(&name.to_ascii_lowercase().as_str())
}

pub fn proton_steam(path: &Path) -> bool {
    path.to_string_lossy()
        .to_ascii_lowercase()
        .ends_with("/drive_c/program files (x86)/steam/steam.exe")
}

pub fn excluded_game_executable(path: &Path) -> bool {
    let stem = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    let configuration_tool = ["_gamesetting", "_gamesettings", "_config", "_configuration"]
        .iter()
        .any(|suffix| stem.ends_with(suffix));
    matches!(stem.as_str(), "dw20" | "dwtrig20")
        || excluded_file(&path.file_name().unwrap_or_default().to_string_lossy())
        || configuration_tool
        || proton_steam(path)
}

pub fn shortcut_targets(prefix: &Path) -> std::collections::BTreeMap<String, String> {
    crate::installation_targets::discover(prefix)
        .into_iter()
        .filter(|(path, target)| {
            target.source == "Atalho do Windows"
                && path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
                && !excluded_file(&path.file_name().unwrap_or_default().to_string_lossy())
                && !proton_steam(path)
        })
        .map(|(path, target)| {
            let name = target.label.unwrap_or_else(|| {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            });
            (path.to_string_lossy().into_owned(), name)
        })
        .collect()
}

/// Initializes shortcut baselines so an existing copy never flags pre-installed shortcuts as new games.
pub fn initialize_copy_shortcuts<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    record: &mut InstallationRecord<A, P, K>,
) {
    let prefix = Path::new(&record.prefix);
    record.known_shortcuts = Some(
        shortcut_targets(prefix)
            .into_keys()
            .chain(record.entries.iter().map(|entry| entry.executable.clone()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect(),
    );
    record.install_shortcuts = Some(
        crate::installation_targets::shortcut_files(prefix)
            .into_iter()
            .map(|item| item.file.to_string_lossy().into_owned())
            .collect(),
    );
}

pub fn record_of_at<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    index: &Path,
    path: &str,
) -> Result<Option<(std::path::PathBuf, InstallationRecord<A, P, K>)>, String> {
    for directory in destinations(index)? {
        let Some(record) =
            crate::installation_registry::read::<InstallationRecord<A, P, K>>(
                index,
                Path::new(&directory),
            )?
        else {
            continue;
        };
        if record.entries.iter().any(|entry| entry.path == path) {
            return Ok(Some((
                Path::new(&directory).join("installation.json"),
                record,
            )));
        }
    }
    Ok(None)
}

/// Saves the cover of one entry, also over the choices kept for later scans.
pub fn set_cover_at<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    index: &Path,
    path: &str,
    cover: &str,
) -> Result<(), String> {
    with_library_lock(index, || {
        let (_, mut record) = record_of_at::<A, P, K>(index, path)?
            .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        let entry = record
            .entries
            .iter_mut()
            .find(|entry| entry.path == path)
            .ok_or("Entrada não registrada na biblioteca PeliGames.")?;
        entry.cover_url = Some(cover.into());
        match record.overrides.iter_mut().find(|item| item.source == path) {
            Some(custom) => custom.cover_url = Some(cover.into()),
            None => record.overrides.push(EntryOverride {
                cover_url: entry.cover_url.clone(),
                advanced: Some(entry.advanced.clone()),
                prefix: Some(entry.prefix.clone()),
                source: entry.path.clone(),
                name: entry.name.clone(),
                proton: entry.proton.clone(),
                executable: entry.executable.clone(),
            }),
        }
        crate::installation_registry::store(index, &record)
    })
}

/// Locates the selected entry and its owning installation folder from `index`.
pub fn copy_source_at<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    index: &Path,
    path: &str,
) -> Result<(InstalledEntry<A, P>, std::path::PathBuf), String> {
    with_library_lock(index, || {
        let (_, record) =
            record_of_at::<A, P, K>(index, path)?.ok_or("Jogo não registrado no PeliGames.")?;
        let entry = record
            .entries
            .into_iter()
            .find(|entry| entry.path == path)
            .ok_or("Jogo não encontrado.")?;
        Ok((entry, std::path::PathBuf::from(record.directory)))
    })
}

pub fn copy_allows_executable(directory: &Path, prefix: &Path, executable: &Path) -> bool {
    executable.starts_with(prefix)
        || fs::read(directory.join("copy.json"))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
            .and_then(|value| {
                value["shared_game_directory"]
                    .as_str()
                    .map(std::path::PathBuf::from)
            })
            .and_then(|path| path.canonicalize().ok())
            .is_some_and(|root| executable.starts_with(root))
}

/// Registers a single copied executable under `directory` in `index`.
pub fn register_copy_at<A: Metadata + Default, P: Metadata, K: Metadata + Default>(
    index: &Path,
    entry: InstalledEntry<A, P>,
    directory: &Path,
) -> Result<InstalledEntry<A, P>, String> {
    with_library_lock(index, || {
        let directory = directory.canonicalize().map_err(|e| e.to_string())?;
        let prefix = Path::new(&entry.prefix)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let executable = Path::new(&entry.executable)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !prefix.starts_with(&directory)
            || !copy_allows_executable(&directory, &prefix, &executable)
            || !executable.is_file()
            || directory.join("installation.json").exists()
        {
            return Err("Destino da cópia inválido ou já registrado.".into());
        }
        let mut record = InstallationRecord::<A, P, K> {
            name: entry.name.clone(),
            directory: directory.to_string_lossy().into_owned(),
            prefix: entry.prefix.clone(),
            proton: entry.proton.clone(),
            installer: String::new(),
            cover_url: entry.cover_url.clone(),
            entries: vec![entry.clone()],
            selected_executable: Some(entry.executable.clone()),
            overrides: vec![EntryOverride {
                cover_url: entry.cover_url.clone(),
                advanced: Some(entry.advanced.clone()),
                prefix: None,
                source: entry.path.clone(),
                name: entry.name.clone(),
                proton: entry.proton.clone(),
                executable: entry.executable.clone(),
            }],
            baseline: vec![],
            known_shortcuts: Some(vec![]),
            launcher_games: vec![],
            install_shortcuts: Some(vec![]),
            profile_kind: K::default(),
            separate_games: false,
        };
        initialize_copy_shortcuts(&mut record);
        crate::installation_registry::store(index, &record)?;
        let mut roots = destinations(index)?;
        roots.insert(record.directory.clone());
        let parent = index.parent().ok_or("Registro inválido.")?;
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        let temp = index.with_extension(format!("{}.tmp", uuid::Uuid::new_v4()));
        fs::write(
            &temp,
            serde_json::to_vec_pretty(&roots).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        if let Err(error) = fs::rename(&temp, index) {
            let _ = fs::remove_file(temp);
            return Err(error.to_string());
        }
        Ok(entry)
    })
}
