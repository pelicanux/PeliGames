//! Real game installer execution, baseline executable discovery, official launcher
//! recipes, and drag-and-drop executable inspection.
use crate::{
    execution::ExecutionPaths,
    installation_destination::Destination,
    installation_layout,
    installation_records::{
        self, InstallationRecord, InstalledEntry, destinations, write_json,
    },
    installation_registry, installation_targets,
    installation_validation::{InstallationRequest, append_windows_file, native_wine, validate_executable, validate_proton},
    launcher_download::download_installer,
    paths,
    prefix_preparation::{self, CANCELLED, check_cancelled},
    prefix_processes::{self, Ended},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::AtomicBool,
};
use walkdir::WalkDir;

/// Hidden marker inside a launcher prefix so the library classifies it under `Launchers`.
pub const LAUNCHER_MARKER: &str = ".peligames-launcher.json";
const NOTHING_INSTALLED: &str =
    "O instalador foi fechado sem instalar nada. Nenhum arquivo ficou na pasta escolhida.";
pub const NO_EXECUTABLE: &str =
    "Nenhum executável instalado foi encontrado no prefixo após a instalação.";
const HELPER_TOKENS: &[&str] = &[
    "unins",
    "uninstall",
    "desinstalar",
    "setup",
    "crash",
    "reporter",
    "helper",
    "update",
    "updater",
    "vc_redist",
    "vcredist",
    "dxsetup",
    "dotnet",
    "physx",
    "directx",
    "ue4prereq",
    "ueprereq",
    "easyanticheat",
    "battleye",
    "webkit",
    "crashpad",
];
const SKIP_DIRS: &[&str] = &[
    "windows",
    "system32",
    "syswow64",
    "winsxs",
    "installer",
    "$recycle.bin",
    "logs",
    "tmp",
    "temp",
    ".git",
    "node_modules",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DropImportMode {
    Install,
    Add,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DroppedExecutableCandidate {
    pub path: String,
    pub label: String,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherDependency {
    pub verb: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub apply: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherDownload {
    pub url: String,
    pub filename: String,
    pub kind: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub mutable_upstream: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherMitigation {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub enabled_by_default: bool,
    #[serde(default)]
    pub settings: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub launch_arguments: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherRecipe {
    pub id: String,
    pub name: String,
    pub category: String,
    pub download: LauncherDownload,
    #[serde(default)]
    pub dependencies: Vec<LauncherDependency>,
    #[serde(default)]
    pub mitigations: Vec<LauncherMitigation>,
    pub executable: LauncherExecutable,
}

#[derive(Deserialize)]
struct CatalogIndex {
    launchers: Vec<CatalogEntry>,
}

#[derive(Deserialize)]
struct CatalogEntry {
    id: String,
    path: String,
    sha256: String,
}

#[derive(Clone, Debug)]
pub struct LauncherInstallRequest {
    pub recipe_id: String,
    pub directory: String,
    pub proton: String,
    pub dependencies: Vec<String>,
    /// Replaces the download in offline tests.
    pub installer_override: Option<DownloadedInstaller>,
}

pub use crate::{launcher_download::DownloadedInstaller, launcher_program::LauncherExecutable};

/// What the installation of a launcher is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LauncherStep {
    Downloading { received: u64, total: Option<u64> },
    /// The prefix and what the launcher needs in it.
    Preparing,
    /// The installer of the launcher is open and waits for the person.
    Setup,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallationOutcome {
    pub name: String,
    pub directory: String,
    pub prefix: String,
    pub executable: String,
    pub log_path: PathBuf,
    /// Executables registered in the library; none when the installer left no program.
    pub entries: usize,
    /// The installer finished, but the library did not register it.
    pub library_error: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct LauncherMarker {
    id: String,
    executable: String,
}

fn embedded_recipe_json(rel_path: &str) -> Option<&'static str> {
    match rel_path {
        "recipes/ubisoft-connect.json" => Some(include_str!(
            "../../../installers/recipes/ubisoft-connect.json"
        )),
        "recipes/ea-app.json" => Some(include_str!("../../../installers/recipes/ea-app.json")),
        "recipes/battle-net.json" => {
            Some(include_str!("../../../installers/recipes/battle-net.json"))
        }
        _ => None,
    }
}

/// Loads all embedded launcher recipes and verifies every digest against `installers/index.json`.
pub fn launcher_recipes() -> Result<Vec<LauncherRecipe>, String> {
    let catalog: CatalogIndex = serde_json::from_str(include_str!("../../../installers/index.json"))
        .map_err(|e| format!("Catálogo de launchers inválido: {e}"))?;
    let mut recipes = Vec::with_capacity(catalog.launchers.len());
    for entry in catalog.launchers {
        let raw = embedded_recipe_json(&entry.path).ok_or_else(|| {
            format!(
                "Receita de launcher ausente para {} ({}).",
                entry.id, entry.path
            )
        })?;
        let actual_sha = format!("{:x}", Sha256::digest(raw.as_bytes()));
        if actual_sha != entry.sha256 {
            return Err(format!(
                "Integridade da receita {} falhou (esperado {}, obtido {}).",
                entry.id, entry.sha256, actual_sha
            ));
        }
        let recipe: LauncherRecipe = serde_json::from_str(raw)
            .map_err(|e| format!("Receita {} inválida: {e}", entry.id))?;
        recipes.push(recipe);
    }
    Ok(recipes)
}

/// Returns the verified recipe matching `id`.
pub fn find_launcher_recipe(id: &str) -> Result<LauncherRecipe, String> {
    launcher_recipes()?
        .into_iter()
        .find(|recipe| recipe.id == id)
        .ok_or_else(|| format!("Receita de launcher desconhecida: {id}."))
}

/// Returns true when `path` (or `<path>/prefix`) carries a valid `.peligames-launcher.json` marker.
pub fn is_launcher_prefix(path: &Path, executable: Option<&str>) -> bool {
    let candidates = [
        path.join(LAUNCHER_MARKER),
        path.join("prefix").join(LAUNCHER_MARKER),
    ];
    for candidate in candidates {
        let Ok(bytes) = fs::read(&candidate) else {
            continue;
        };
        let Ok(marker) = serde_json::from_slice::<LauncherMarker>(&bytes) else {
            continue;
        };
        if marker.id.trim().is_empty() {
            continue;
        }
        let Some(target) = executable else {
            return true;
        };
        if paths_match(Path::new(&marker.executable), Path::new(target)) {
            return true;
        }
    }
    false
}

/// The program of the launcher installed in `prefix`, when an update of it left `executable`, the
/// registered one, behind.
pub fn moved_launcher_program(prefix: &Path, executable: &Path) -> Option<PathBuf> {
    if executable.exists() {
        return None;
    }
    let marker: LauncherMarker =
        serde_json::from_slice(&fs::read(prefix.join(LAUNCHER_MARKER)).ok()?).ok()?;
    // Its games open the same program, maybe already registered from a later folder.
    let own = Path::new(&marker.executable);
    if own != executable
        && (own.file_name() != executable.file_name() || !executable.starts_with(prefix))
    {
        return None;
    }
    find_launcher_recipe(&marker.id).ok()?.executable.find(prefix)
}

/// Whether `directory` has an installation of this launcher that did not reach the library.
pub fn unfinished_launcher(directory: &Path, id: &str) -> bool {
    !directory.join("installation.json").exists()
        && DownloadedInstaller::launcher_of(directory).is_some_and(|launcher| launcher == id)
}

fn paths_match(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b))
        && ca == cb
    {
        return true;
    }
    a.file_name().is_some()
        && b.file_name().is_some()
        && a.file_name()
            .and_then(OsStr::to_str)
            .zip(b.file_name().and_then(OsStr::to_str))
            .is_some_and(|(na, nb)| na.eq_ignore_ascii_case(nb))
}

fn write_launcher_marker(prefix: &Path, id: &str, executable: &Path) -> Result<(), String> {
    write_json(
        &prefix.join(LAUNCHER_MARKER),
        &LauncherMarker {
            id: id.into(),
            executable: executable.to_string_lossy().into_owned(),
        },
    )
}

fn extension_lower(path: &Path) -> String {
    path.extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn has_elf_magic(path: &Path) -> bool {
    let mut header = [0u8; 4];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut header))
        .is_ok()
        && &header == b"\x7fELF"
}

fn is_ignored_dir(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 {
        return false;
    }
    let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
    SKIP_DIRS.contains(&name.as_str())
}

pub(crate) fn is_helper_name(path: &Path) -> bool {
    let stem = path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    HELPER_TOKENS.iter().any(|token| stem.contains(token))
}

fn classify_candidate(path: &Path, mode: DropImportMode) -> Option<&'static str> {
    match (mode, extension_lower(path).as_str()) {
        (DropImportMode::Install, "exe") => Some("exe"),
        (DropImportMode::Install, "msi") => Some("msi"),
        (DropImportMode::Install | DropImportMode::Add, "cmd") => Some("cmd"),
        (DropImportMode::Install, "bat") => Some("bat"),
        (DropImportMode::Add, "exe") => Some("exe"),
        (DropImportMode::Add, "bat") => Some("bat"),
        (DropImportMode::Add, "sh") => Some("sh"),
        (DropImportMode::Add, "appimage") => Some("AppImage"),
        (DropImportMode::Add, "") if has_elf_magic(path) => Some("Linux"),
        _ => None,
    }
}

fn walk_executables(root: &Path, include_helpers: bool) -> Vec<PathBuf> {
    if !root.is_dir() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let walker = WalkDir::new(root)
        .follow_links(false)
        .max_depth(8)
        .into_iter()
        .filter_entry(|entry| entry.depth() == 0 || !entry.file_type().is_dir() || !is_ignored_dir(entry));
    for entry in walker.flatten() {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.into_path();
        if !include_helpers && is_helper_name(&path) {
            continue;
        }
        let ext = extension_lower(&path);
        if matches!(ext.as_str(), "exe" | "msi" | "bat" | "cmd" | "sh" | "appimage")
            || (ext.is_empty() && has_elf_magic(&path))
        {
            found.push(path);
        }
    }
    found
}

/// Captures the set of executables already inside `prefix` before an installer runs.
pub fn prefix_executables(prefix: &Path) -> BTreeSet<PathBuf> {
    walk_executables(prefix, true).into_iter().collect()
}

/// Discovers new candidate executables inside `root`, excluding `baseline` and helper redistributables.
pub fn discover_game_executables(root: &Path, baseline: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = walk_executables(root, false)
        .into_iter()
        .filter(|path| {
            let ext = extension_lower(path);
            ext != "msi" && !baseline.contains(path)
        })
        .collect();
    found.sort_by_key(|path| executable_rank_key(root, path, ""));
    found
}

/// The Windows program inside `root` most likely to be the game called `name`.
/// Used where no launcher tells which executable a game starts, as for its icon.
pub fn likely_game_executable(root: &Path, name: &str) -> Option<PathBuf> {
    walk_executables(root, false)
        .into_iter()
        .filter(|path| extension_lower(path) == "exe")
        .min_by_key(|path| executable_rank_key(root, path, name))
}

fn executable_rank_key(root: &Path, path: &Path, query_name: &str) -> (i32, usize, u64) {
    let stem = path
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let depth = path
        .strip_prefix(root)
        .map(|rel| rel.components().count())
        .unwrap_or(10);
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let tokens: Vec<String> = query_name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 2)
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let matches = tokens.iter().filter(|token| stem.contains(token.as_str())).count() as i32;
    let helper_penalty = if is_helper_name(path) { -50 } else { 0 };
    let score = matches * 25 + helper_penalty;
    (-score, depth, std::u64::MAX.saturating_sub(size))
}

/// Inspects a dropped file or folder for installer or game executables, ranked by relevance.
pub fn inspect_dropped_executables(
    path: &Path,
    custom_name: &str,
    mode: DropImportMode,
) -> Result<Vec<DroppedExecutableCandidate>, String> {
    if path.is_file() {
        let kind = classify_candidate(path, mode).ok_or_else(|| match mode {
            DropImportMode::Install => {
                "O arquivo solto não é um instalador suportado (.exe, .msi, .bat ou .cmd).".to_string()
            }
            DropImportMode::Add => {
                "O arquivo solto não é um executável suportado (.exe, .bat, .cmd, .sh, .AppImage ou binário Linux).".to_string()
            }
        })?;
        let label = path
            .file_name()
            .and_then(OsStr::to_str)
            .unwrap_or("executable")
            .to_string();
        return Ok(vec![DroppedExecutableCandidate {
            path: path.to_string_lossy().into_owned(),
            label,
            kind: kind.into(),
        }]);
    }
    if !path.is_dir() {
        return Err(format!("Caminho indisponível: {}", path.display()));
    }
    let query = if custom_name.trim().is_empty() {
        path.file_name()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_string()
    } else {
        custom_name.trim().to_string()
    };
    let mut matches: Vec<(PathBuf, &'static str)> = walk_executables(path, true)
        .into_iter()
        .filter_map(|candidate| classify_candidate(&candidate, mode).map(|kind| (candidate, kind)))
        .collect();
    matches.sort_by_key(|(candidate, _)| executable_rank_key(path, candidate, &query));
    if matches.is_empty() {
        return Err("Nenhum executável compatível encontrado na pasta.".into());
    }
    Ok(matches
        .into_iter()
        .take(24)
        .map(|(candidate, kind)| {
            let label = candidate
                .strip_prefix(path)
                .ok()
                .map(|rel| rel.to_string_lossy().into_owned())
                .unwrap_or_else(|| candidate.to_string_lossy().into_owned());
            DroppedExecutableCandidate {
                path: candidate.to_string_lossy().into_owned(),
                label,
                kind: kind.into(),
            }
        })
        .collect())
}

// Inno Setup accepts /DIR; its data header is looked for before supplying that option.
fn inno_destination(executable: &Path, name: &str) -> Result<Option<String>, String> {
    const MARKER: &[u8] = b"Inno Setup Setup Data (";
    let mut file = File::open(executable)
        .map_err(|e| e.to_string())?
        .take(16 * 1024 * 1024);
    let mut window = Vec::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            return Ok(None);
        }
        window.extend_from_slice(&buffer[..count]);
        if window.windows(MARKER.len()).any(|bytes| bytes == MARKER) {
            break;
        }
        window.drain(..window.len().saturating_sub(MARKER.len() - 1));
    }
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let clean = clean.trim_matches(['.', ' ']);
    let folder = if clean.is_empty() { "Programa" } else { clean };
    Ok(Some(format!("/DIR=C:\\Games\\{folder}")))
}

/// Runs an installer or a prefix tool until it and the programs it opened end.
fn run_cancellable(
    command: Command,
    prefix: &Path,
    executable: &Path,
    cancel: &AtomicBool,
) -> Result<(), String> {
    match prefix_processes::run(command, prefix, executable, true, cancel)? {
        Ended::Cancelled => Err(CANCELLED.into()),
        Ended::Exited(status) if status.success() => Ok(()),
        Ended::Exited(status) => Err(format!(
            "O instalador terminou com código de saída {}.",
            status.code().unwrap_or(-1)
        )),
    }
}

/// The PowerShell of Wine does nothing and always succeeds. Installers made by electron-builder
/// ask it whether the program is open, so the answer is always yes and they never go on. Without
/// it they ask `tasklist`, which works. Only the installer goes without it.
fn without_fake_powershell(command: &mut Command) {
    const OFF: &str = "powershell.exe=d";
    let overrides = match std::env::var("WINEDLLOVERRIDES") {
        Ok(current) if !current.trim().is_empty() => format!("{current};{OFF}"),
        _ => OFF.into(),
    };
    command.env("WINEDLLOVERRIDES", overrides);
}

fn build_install_command(
    paths: &ExecutionPaths,
    proton: &Path,
    executable: &Path,
    prefix: &Path,
    logs: &Path,
    name: &str,
    cancel: &AtomicBool,
) -> Result<Command, String> {
    let mut command = prefix_preparation::runner_command(paths, proton, prefix, logs, cancel)?;
    append_windows_file(&mut command, executable);
    if extension_lower(executable) == "exe"
        && let Some(destination) = inno_destination(executable, name)?
    {
        command.arg(destination);
    }
    command.current_dir(
        executable
            .parent()
            .ok_or("Diretório do instalador indisponível.")?,
    );
    Ok(command)
}

/// Registers newly discovered executables from `directory` into `installed-destinations.json`.
/// A game without any keeps its registration, so its folder can be reused. Of a launcher, given by
/// its recipe and program, only that program is registered: its helpers are not games.
pub fn scan_and_register_at<S, P, K>(
    index: &Path,
    request: &InstallationRequest,
    baseline: &BTreeSet<PathBuf>,
    launcher: Option<(&LauncherRecipe, &Path)>,
) -> Result<Vec<InstalledEntry<S, P>>, String>
where
    S: installation_records::Metadata + Default,
    P: installation_records::Metadata,
    K: installation_records::Metadata + Default,
{
    let directory = Path::new(&request.directory);
    let prefix = installation_layout::prefix_for(directory);
    let candidates = if let Some((_, executable)) = launcher {
        vec![executable.to_path_buf()]
    } else {
        let mut candidates = discover_game_executables(&prefix, baseline);
        if prefix != directory {
            for extra in discover_game_executables(directory, baseline) {
                if !candidates.contains(&extra) {
                    candidates.push(extra);
                }
            }
        }
        candidates.retain(|candidate| candidate != Path::new(&request.executable));
        candidates
    };
    let hints = installation_targets::discover(&prefix);
    let largest = candidates.iter().filter_map(|path| fs::metadata(path).ok())
        .map(|metadata| metadata.len()).max().unwrap_or_default();
    let mut scored: Vec<_> = candidates.into_iter().map(|path| {
        let hint = hints.get(&path);
        let score = installation_targets::installed_executable_score(
            &path, &request.name, largest, hint.map(|target| target.source.as_str()),
        );
        (score, path)
    }).collect();
    scored.sort_by(|(a_score, a), (b_score, b)| b_score.cmp(a_score).then_with(||
        executable_rank_key(&prefix, a, &request.name)
            .cmp(&executable_rank_key(&prefix, b, &request.name))
            .then_with(|| a.cmp(b))
    ));
    let clearly_recommended = match scored.as_slice() {
        [_] => true,
        [(first, _), (second, _), ..] => *first >= 30 && first - second >= 25,
        [] => false,
    };
    if let Some((recipe, executable)) = launcher {
        write_launcher_marker(&prefix, &recipe.id, executable)?;
    }
    let dir_str = directory.to_string_lossy().into_owned();
    let prefix_str = prefix.to_string_lossy().into_owned();
    let proton_str = paths::migrated_runner_path(&request.proton);
    let entries: Vec<InstalledEntry<S, P>> = scored
        .into_iter()
        .enumerate()
        .map(|(idx, (_, exe))| {
            let entry_name = if idx == 0 {
                request.name.clone()
            } else {
                exe.file_stem()
                    .and_then(OsStr::to_str)
                    .unwrap_or(&request.name)
                    .to_string()
            };
            let exe_str = exe.to_string_lossy().into_owned();
            let entry_dir = exe
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| dir_str.clone());
            InstalledEntry {
                discovery_source: hints.get(&exe).map(|hint| hint.source.clone()),
                recommended: idx == 0 && clearly_recommended,
                shortcut: None,
                profile: None,
                launch_arguments: Vec::new(),
                advanced: S::default(),
                name: entry_name,
                path: format!("peligames:{exe_str}"),
                directory: entry_dir,
                executable: exe_str,
                prefix: prefix_str.clone(),
                proton: proton_str.clone(),
                cover_url: request.cover_url.clone(),
                launcher: "PeliGames".into(),
            }
        })
        .collect();
    let record = InstallationRecord::<S, P, K> {
        name: request.name.clone(),
        directory: dir_str.clone(),
        prefix: prefix_str,
        proton: proton_str,
        installer: request.executable.clone(),
        cover_url: request.cover_url.clone(),
        entries: entries.clone(),
        selected_executable: launcher.map(|(_, path)| path.to_string_lossy().into_owned()),
        overrides: Vec::new(),
        baseline: baseline
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        known_shortcuts: Some(
            installation_targets::shortcut_files(&prefix)
                .into_iter()
                .map(|s| s.file.to_string_lossy().into_owned())
                .collect(),
        ),
        launcher_games: Vec::new(),
        install_shortcuts: None,
        profile_kind: K::default(),
        separate_games: false,
    };
    installation_records::with_library_lock(index, || {
        if launcher.is_none() {
            installation_records::validate_available_name::<S, P, K>(
                index, &request.name, Some(directory),
            )?;
        }
        installation_registry::store(index, &record)?;
        let mut all_destinations = destinations(index)?;
        all_destinations.insert(dir_str);
        write_json(index, &all_destinations)
    })?;
    Ok(entries)
}

/// Runs a game installer inside a dedicated Wine/Proton prefix, supports live cancellation,
/// captures bounded installer logs, and registers newly created executables.
pub fn run_installer_at<S, P, K>(
    index: &Path,
    paths: &ExecutionPaths,
    request: InstallationRequest,
    cancel: &AtomicBool,
) -> Result<InstallationOutcome, String>
where
    S: installation_records::Metadata + Default,
    P: installation_records::Metadata,
    K: installation_records::Metadata + Default,
{
    check_cancelled(cancel)?;
    let name = request.name.trim();
    if name.is_empty() {
        return Err("Informe o nome do jogo.".into());
    }
    let executable = validate_executable(&request.executable)?;
    let directory = PathBuf::from(request.directory.trim());
    if !directory.is_absolute() {
        return Err("Informe uma pasta de destino absoluta.".into());
    }
    let proton = validate_proton(request.proton.trim())?;
    installation_records::validate_available_name::<S, P, K>(index, name, Some(&directory))?;
    let mut destination = Destination::prepare(&directory)?;
    let result = install_in::<S, P, K>(
        index, paths, &mut destination, &directory, name, &executable, &proton,
        request.cover_url, None, cancel, &|| {},
    );
    destination.conclude(result)
}

/// Runs the installer in a folder that is already prepared. `opens` is called right before it opens.
#[allow(clippy::too_many_arguments)]
fn install_in<S, P, K>(
    index: &Path,
    paths: &ExecutionPaths,
    destination: &mut Destination,
    directory: &Path,
    name: &str,
    executable: &Path,
    proton: &Path,
    cover_url: Option<String>,
    launcher: Option<&LauncherRecipe>,
    cancel: &AtomicBool,
    opens: &dyn Fn(),
) -> Result<InstallationOutcome, String>
where
    S: installation_records::Metadata + Default,
    P: installation_records::Metadata,
    K: installation_records::Metadata + Default,
{
    let prefix = installation_layout::prefix_for(directory);
    let logs = directory.join("logs");
    let log_path = logs.join("installer.log");
    fs::create_dir_all(&prefix)
        .and_then(|_| fs::create_dir_all(&logs))
        .map_err(|e| format!("Não foi possível preparar o prefixo: {e}"))?;
    // A new prefix is first created silently, so what Proton itself adds never looks like
    // the installed game.
    let installed = launcher.is_some_and(|recipe| recipe.executable.find(&prefix).is_some());
    if !installed && !prefix_preparation::initialized(&prefix) {
        prefix_preparation::update(paths, proton, &prefix, &log_path, name, cancel)?;
    }
    let baseline = destination.installer_starts();
    let ended = if installed {
        Ok(())
    } else {
        let mut command =
            build_install_command(paths, proton, executable, &prefix, &logs, name, cancel)?;
        // The stores of the recipes are known to install as they are.
        if launcher.is_none() {
            without_fake_powershell(&mut command);
        }
        prefix_preparation::log_to(&mut command, &log_path, name, proton, &prefix, executable)?;
        opens();
        run_cancellable(command, &prefix, executable, cancel)
    };
    check_cancelled(cancel)?;
    let program =
        launcher.and_then(|recipe| Some((recipe, recipe.executable.find(&prefix)?)));
    // A launcher that is there is installed, even if its first window was closed at the login.
    if program.is_none() {
        ended?;
        if destination.unused() {
            return Err(NOTHING_INSTALLED.into());
        }
        if launcher.is_some() {
            return Err(format!(
                "A instalação foi fechada antes de terminar. Tente de novo e siga o instalador até o fim. O que já foi feito ficou em {}.",
                directory.display()
            ));
        }
    }
    let registered = scan_and_register_at::<S, P, K>(
        index,
        &InstallationRequest {
            name: name.into(),
            directory: directory.to_string_lossy().into_owned(),
            executable: executable.to_string_lossy().into_owned(),
            proton: proton.to_string_lossy().into_owned(),
            cover_url,
        },
        &baseline,
        program.as_ref().map(|(recipe, path)| (*recipe, path.as_path())),
    );
    let (entries, library_error) = match registered {
        Ok(entries) => (entries, None),
        Err(error) if launcher.is_none() => (Vec::new(), Some(error)),
        Err(error) => return Err(error),
    };
    let primary_exe = entries
        .first()
        .map(|e| e.executable.clone())
        .unwrap_or_default();
    Ok(InstallationOutcome {
        name: name.into(),
        directory: directory.to_string_lossy().into_owned(),
        prefix: prefix.to_string_lossy().into_owned(),
        executable: primary_exe,
        log_path,
        entries: entries.len(),
        library_error,
    })
}

fn apply_winetricks_dependencies(
    prefix: &Path,
    proton: &Path,
    dependencies: &[String],
    cancel: &AtomicBool,
) -> Result<(), String> {
    if dependencies.is_empty() {
        return Ok(());
    }
    let wine = native_wine(proton);
    let mut command = Command::new("winetricks");
    command
        .arg("-q")
        .args(dependencies)
        .env("WINEPREFIX", prefix)
        .stdin(Stdio::null());
    if let Some(bin) = wine {
        command.env("WINE", bin);
    }
    run_cancellable(command, prefix, Path::new("winetricks"), cancel).map_err(|error| {
        if error == CANCELLED {
            error
        } else {
            format!("Não foi possível instalar as dependências opcionais: {error}")
        }
    })
}

/// Wine must never run as root: the prefix would belong to it.
fn refuse_root(user: libc::uid_t) -> Result<(), String> {
    if user == 0 {
        return Err("Execute a instalação como usuário comum, sem root.".into());
    }
    Ok(())
}

/// Installs an official launcher from its pinned recipe with optional dependencies. Its installer
/// only comes from the publisher (see [`download_installer`]).
pub fn install_launcher<S, P, K>(
    index: &Path,
    paths: &ExecutionPaths,
    request: LauncherInstallRequest,
    cancel: &AtomicBool,
    runtime: &tokio::runtime::Runtime,
    tell: &dyn Fn(LauncherStep),
) -> Result<InstallationOutcome, String>
where
    S: installation_records::Metadata + Default,
    P: installation_records::Metadata,
    K: installation_records::Metadata + Default,
{
    check_cancelled(cancel)?;
    refuse_root(unsafe { libc::geteuid() })?;
    let recipe = find_launcher_recipe(&request.recipe_id)?;
    let allowed_verbs: BTreeSet<&str> = recipe.dependencies.iter().map(|d| d.verb.as_str()).collect();
    for dep in &request.dependencies {
        if !allowed_verbs.contains(dep.as_str()) {
            return Err(format!(
                "Dependência '{}' não autorizada para {}.",
                dep, recipe.name
            ));
        }
    }
    let directory = PathBuf::from(request.directory.trim());
    if !directory.is_absolute() {
        return Err("Informe uma pasta absoluta para o launcher.".into());
    }
    let proton = validate_proton(request.proton.trim())?;
    let installed = recipe.executable.find(&installation_layout::prefix_for(&directory));
    let installer = match request.installer_override {
        _ if installed.is_some() => None,
        Some(local) => Some(local),
        None => {
            let cache = paths.root.join("cache/launcher-installers");
            let dest = cache.join(&recipe.download.filename);
            Some(runtime.block_on(download_installer(
                &recipe.id,
                &recipe.download.url,
                &dest,
                recipe.download.sha256.as_deref(),
                cancel,
                &|received, total| tell(LauncherStep::Downloading { received, total }),
            ))?)
        }
    };
    check_cancelled(cancel)?;
    tell(LauncherStep::Preparing);
    let mut destination = Destination::prepare(&directory)?;
    let result = (|| {
        let prefix = installation_layout::prefix_for(&directory);
        fs::create_dir_all(&prefix).map_err(|e| e.to_string())?;
        if let Some(installer) = &installer {
            installer.record(&directory, &recipe.id, &request.proton)?;
        }
        let program = installer.map(|installer| installer.path).or(installed);
        let program = program.ok_or(NOTHING_INSTALLED)?;
        apply_winetricks_dependencies(&prefix, &proton, &request.dependencies, cancel)?;
        let executable = validate_executable(&program.to_string_lossy())?;
        install_in::<S, P, K>(
            index, paths, &mut destination, &directory, &recipe.name, &executable, &proton,
            None, Some(&recipe), cancel, &|| tell(LauncherStep::Setup),
        )
    })();
    destination.conclude(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        advanced_settings::AdvancedSettings,
        game_profiles::{GameProfile, ProfileKind},
    };
    use std::{os::unix::fs::PermissionsExt, sync::Arc};

    #[test]
    fn likely_game_executable_prefers_the_game_name_then_the_shallowest_program() {
        let root = std::env::temp_dir().join(format!(
            "peligames-likely-executable-{}",
            uuid::Uuid::new_v4()
        ));
        for (file, size) in [
            ("Engine/Binaries/Win64/CrashReportClient.exe", 4096),
            ("Palworld.exe", 16),
            ("Pal/Binaries/Win64/Palworld-Win64-Shipping.exe", 8192),
            ("Tools/Editor.exe", 32768),
            ("readme.txt", 8),
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, vec![0u8; size]).unwrap();
        }
        assert_eq!(
            likely_game_executable(&root, "Palworld"),
            Some(root.join("Palworld.exe"))
        );
        assert_eq!(
            likely_game_executable(&root, "Unrelated Title"),
            Some(root.join("Palworld.exe"))
        );
        assert_eq!(likely_game_executable(&root.join("missing"), "Palworld"), None);
        fs::remove_dir_all(root).unwrap();
    }

    fn make_executable(path: &Path, body: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn launcher_recipes_verify_pinned_index_sha256() {
        let recipes = launcher_recipes().unwrap();
        assert_eq!(recipes.len(), 3);
        let ids: Vec<_> = recipes.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["ubisoft-connect", "ea-app", "battle-net"]);
    }

    #[test]
    fn installer_execution_tracks_baseline_and_registers_installed_game() {
        let root = std::env::temp_dir().join(format!(
            "peligames-core-installer-{}",
            uuid::Uuid::new_v4()
        ));
        let home = root.join("home");
        let config = root.join("config/PeliGames");
        let runner = root.join("GE-test");
        let installer = root.join("downloads/GameSetup.exe");
        let dest = root.join("Games/MyRPG");
        make_executable(
            &runner.join("bin/wine"),
            r#"#!/bin/sh
if [ "$1" = wineboot ]; then
  mkdir -p "$WINEPREFIX/drive_c/Program Files (x86)/Steam"
  printf 'MZ' > "$WINEPREFIX/drive_c/Program Files (x86)/Steam/steam.exe"
  exit 0
fi
mkdir -p "$WINEPREFIX/drive_c/Games/MyRPG"
printf 'MZ' > "$WINEPREFIX/drive_c/Games/MyRPG/MyRPG.exe"
printf 'MZ' > "$WINEPREFIX/drive_c/Games/MyRPG/unins000.exe"
printf 'installed\n'
"#,
        );
        make_executable(&runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n");
        fs::create_dir_all(installer.parent().unwrap()).unwrap();
        fs::write(&installer, b"MZfake").unwrap();

        let index = crate::paths::layout::join(&config, "installed-destinations.json");
        let exec_paths = ExecutionPaths::at(&config, &home);
        let cancel = AtomicBool::new(false);
        let outcome = run_installer_at::<AdvancedSettings, GameProfile, ProfileKind>(
            &index,
            &exec_paths,
            InstallationRequest {
                name: "MyRPG".into(),
                directory: dest.to_string_lossy().into_owned(),
                executable: installer.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            },
            &cancel,
        )
        .unwrap();

        assert!(outcome.executable.ends_with("MyRPG.exe"));
        assert!(!outcome.executable.contains("unins000"));
        assert!(outcome.log_path.is_file());
        assert_eq!(outcome.entries, 1);
        assert!(dest.join("installation.json").is_file());
        assert!(!is_launcher_prefix(&dest, Some(&outcome.executable)));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_inno_setup_receives_an_initial_folder() {
        let file = std::env::temp_dir().join(format!("peligames-inno-{}.exe", uuid::Uuid::new_v4()));
        let mut bytes = vec![0u8; 65530];
        bytes.extend_from_slice(b"Inno Setup Setup Data (6.2.0)");
        fs::write(&file, &bytes).unwrap();
        let destination = |name| inno_destination(&file, name).unwrap();
        assert_eq!(destination("A: Game?."), Some("/DIR=C:\\Games\\A_ Game_".into()));
        assert_eq!(destination(" . "), Some("/DIR=C:\\Games\\Programa".into()));
        fs::write(&file, b"MZ made with Inno Setup").unwrap();
        assert_eq!(destination("Game"), None);
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn installer_cancellation_stops_process_and_cleans_empty_claimed_folder() {
        let root = std::env::temp_dir().join(format!(
            "peligames-core-cancel-{}",
            uuid::Uuid::new_v4()
        ));
        let home = root.join("home");
        let config = root.join("config/PeliGames");
        let runner = root.join("GE-test");
        let installer = root.join("downloads/SlowSetup.exe");
        let dest = root.join("Games/Cancelled");
        make_executable(&runner.join("bin/wine"), "#!/bin/sh\nsleep 5\n");
        make_executable(&runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n");
        fs::create_dir_all(installer.parent().unwrap()).unwrap();
        fs::write(&installer, b"MZslow").unwrap();

        let index = crate::paths::layout::join(&config, "installed-destinations.json");
        let exec_paths = ExecutionPaths::at(&config, &home);
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_trigger = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(120));
            cancel_trigger.store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let err = run_installer_at::<AdvancedSettings, GameProfile, ProfileKind>(
            &index,
            &exec_paths,
            InstallationRequest {
                name: "Cancelled".into(),
                directory: dest.to_string_lossy().into_owned(),
                executable: installer.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            },
            &cancel,
        )
        .unwrap_err();

        assert!(err.contains("cancelada"));
        assert!(!dest.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_installer_does_not_see_the_powershell_that_always_succeeds() {
        let mut command = Command::new("umu-run");
        without_fake_powershell(&mut command);
        let value = command.get_envs().find(|(key, _)| *key == "WINEDLLOVERRIDES").and_then(|(_, value)| value);
        assert!(value.unwrap().to_str().unwrap().split(';').any(|item| item == "powershell.exe=d"));
    }

    #[test]
    fn cancelling_while_umu_is_prepared_ends_the_installation() {
        let root = std::env::temp_dir().join(format!("peligames-install-umu-{}", uuid::Uuid::new_v4()));
        let paths = ExecutionPaths::at(&root.join("cfg"), &root.join("home"));
        let proton = root.join("GE-Proton");
        fs::create_dir_all(&proton).unwrap();
        let error = build_install_command(
            &paths,
            &proton,
            &root.join("setup.exe"),
            &root.join("prefix"),
            &root.join("logs"),
            "Fixture",
            &AtomicBool::new(true),
        )
        .unwrap_err();
        assert_eq!(error, "Instalação cancelada pelo usuário.");
        assert!(!paths.umu_runners.join("current.json").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn failed_preparation_removes_a_new_prefix_but_preserves_an_existing_folder() {
        let root = std::env::temp_dir().join(format!("peligames-preparation-cleanup-{}", uuid::Uuid::new_v4()));
        let home = root.join("home");
        let config = root.join("config/PeliGames");
        let runner = root.join("GE-test");
        let installer = root.join("Setup.exe");
        // The runner validates, but exec fails before a child can start.
        make_executable(&runner.join("bin/wine"), "#!/peligames-missing-interpreter\n");
        make_executable(&runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n");
        fs::write(&installer, b"MZfixture").unwrap();
        let created = root.join("games/New");
        let existing = root.join("Existing");
        fs::create_dir(&existing).unwrap();
        for destination in [&created, &existing] {
            let result = run_installer_at::<AdvancedSettings, GameProfile, ProfileKind>(
                &crate::paths::layout::join(&config, "installed-destinations.json"),
                &ExecutionPaths::at(&config, &home),
                InstallationRequest {
                    name: "Fixture".into(), directory: destination.to_string_lossy().into_owned(),
                    executable: installer.to_string_lossy().into_owned(),
                    proton: runner.to_string_lossy().into_owned(), cover_url: None,
                }, &AtomicBool::new(false),
            );
            assert!(result.is_err());
        }
        assert!(!created.exists());
        assert!(existing.is_dir());

        // The installer was closed before it installed anything.
        make_executable(&runner.join("bin/wine"), "#!/bin/sh\nmkdir -p \"$WINEPREFIX/drive_c\"\n");
        let error = run_installer_at::<AdvancedSettings, GameProfile, ProfileKind>(
            &crate::paths::layout::join(&config, "installed-destinations.json"),
            &ExecutionPaths::at(&config, &home),
            InstallationRequest {
                name: "Fixture".into(), directory: created.to_string_lossy().into_owned(),
                executable: installer.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(), cover_url: None,
            }, &AtomicBool::new(false),
        ).unwrap_err();
        assert_eq!(error, NOTHING_INSTALLED);
        assert!(!created.exists());
        let _ = fs::remove_dir_all(root);
    }

    const UBISOFT: &str = "Program Files (x86)/Ubisoft/Ubisoft Game Launcher/UbisoftConnect.exe";

    /// Installs Ubisoft Connect from a local file. Its installer leaves `program`, relative to `drive_c`, and a larger helper beside it.
    fn install_local_launcher(
        root: &Path,
        program: &str,
    ) -> Result<InstallationOutcome, String> {
        install_local(root, "ubisoft-connect", program, 0)
    }

    /// The same for any launcher, whose installer ends with the status `ending`.
    fn install_local(
        root: &Path,
        id: &str,
        program: &str,
        ending: u8,
    ) -> Result<InstallationOutcome, String> {
        let config = root.join("config/PeliGames");
        let runner = root.join("GE-test");
        let installer = root.join("UbisoftConnectInstaller.exe");
        make_executable(
            &runner.join("bin/wine"),
            &format!(
                r#"#!/bin/sh
[ "$1" = wineboot ] && exit 0
program="$WINEPREFIX/drive_c/{program}"
mkdir -p "$(dirname "$program")"
printf 'MZ' > "$program"
printf 'MZlarger' > "$(dirname "$program")/Ubisoft Connect.exe"
exit {ending}
"#
            ),
        );
        make_executable(&runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n");
        fs::create_dir_all(&config).unwrap();
        fs::write(&installer, b"MZvalid").unwrap();
        install_launcher::<AdvancedSettings, GameProfile, ProfileKind>(
            &crate::paths::layout::join(&config, "installed-destinations.json"),
            &ExecutionPaths::at(&config, &root.join("home")),
            LauncherInstallRequest {
                recipe_id: id.into(),
                directory: root.join("Launchers/Ubisoft").to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                dependencies: Vec::new(),
                installer_override: Some(DownloadedInstaller {
                    path: installer,
                    url: "https://ubisoft.com/Setup.exe".into(),
                    sha256: "abc".into(),
                    bytes: 7,
                }),
            },
            &AtomicBool::new(false),
            &tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap(),
            &|_| {},
        )
    }

    #[test]
    fn launcher_install_writes_marker_and_download_record() {
        let root = std::env::temp_dir().join(format!(
            "peligames-core-launcher-{}",
            uuid::Uuid::new_v4()
        ));
        let outcome = install_local_launcher(&root, UBISOFT).unwrap();
        let dest = root.join("Launchers/Ubisoft");
        assert_eq!(Path::new(&outcome.executable), dest.join("drive_c").join(UBISOFT));
        assert_eq!(outcome.entries, 1, "helpers are not games");
        assert!(is_launcher_prefix(&dest, Some(&outcome.executable)));
        assert!(dest.join(LAUNCHER_MARKER).is_file());
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(dest.join("installer-download.json")).unwrap())
                .unwrap();
        let runner = root.join("GE-test");
        assert_eq!(
            record,
            serde_json::json!({
                "launcher": "ubisoft-connect", "url": "https://ubisoft.com/Setup.exe",
                "sha256": "abc", "bytes": 7, "proton": runner,
            })
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_launcher_closed_at_its_login_is_installed_and_followed_through_updates() {
        let root = std::env::temp_dir().join(format!("peligames-core-ea-{}", uuid::Uuid::new_v4()));
        let at = |version: &str| {
            format!("Program Files/Electronic Arts/EA Desktop/{version}/EA Desktop/EALauncher.exe")
        };
        let prefix = root.join("Launchers/Ubisoft");
        // Left by a version of PeliGames that did not find the program.
        assert!(install_local(&root, "ea-app", "Other/EALauncher.exe", 1).is_err());
        assert!(unfinished_launcher(&prefix, "ea-app"));
        assert!(!unfinished_launcher(&prefix, "ubisoft-connect"));

        let first = install_local(&root, "ea-app", &at("13.9.0"), 1).unwrap();
        let program = PathBuf::from(&first.executable);
        assert_eq!(program, prefix.join("drive_c").join(at("13.9.0")));
        assert!(!unfinished_launcher(&prefix, "ea-app"));
        assert_eq!(moved_launcher_program(&prefix, &program), None);

        // It is already there: its installer does not run again.
        let again = install_local(&root, "ea-app", &at("99.0.0"), 1).unwrap();
        assert_eq!(again.executable, first.executable);

        let updated = prefix.join("drive_c").join(at("13.10.0"));
        fs::create_dir_all(updated.parent().unwrap()).unwrap();
        fs::rename(&program, &updated).unwrap();
        assert_eq!(moved_launcher_program(&prefix, &program), Some(updated));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn launchers_are_not_installed_as_root() {
        assert_eq!(
            refuse_root(0),
            Err("Execute a instalação como usuário comum, sem root.".into())
        );
        assert_eq!(refuse_root(1000), Ok(()));
    }

    #[test]
    fn a_launcher_outside_the_expected_folder_is_not_registered() {
        let root = std::env::temp_dir().join(format!(
            "peligames-core-launcher-missing-{}",
            uuid::Uuid::new_v4()
        ));
        let error = install_local_launcher(&root, "Other/UbisoftConnect.exe").unwrap_err();
        assert!(error.contains("fechada antes de terminar"), "{error}");
        let dest = root.join("Launchers/Ubisoft");
        assert!(dest.join("drive_c/Other/UbisoftConnect.exe").is_file(), "nothing is deleted");
        assert!(!dest.join(LAUNCHER_MARKER).exists() && !dest.join("installation.json").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_launcher_program_must_be_unique_valid_and_inside_the_prefix() {
        let root = std::env::temp_dir().join(format!(
            "peligames-launcher-program-{}",
            uuid::Uuid::new_v4()
        ));
        let prefix = root.join("prefix");
        fs::create_dir_all(prefix.join("1.0")).unwrap();
        fs::write(root.join("Outside.exe"), b"MZ").unwrap();
        fs::write(prefix.join("1.0/App.exe"), b"MZ").unwrap();
        fs::write(prefix.join("Other.exe"), b"MZ").unwrap();
        fs::write(prefix.join("Text.exe"), b"text").unwrap();
        std::os::unix::fs::symlink("1.0", prefix.join("current")).unwrap();
        std::os::unix::fs::symlink(root.join("Outside.exe"), prefix.join("Link.exe")).unwrap();
        let find = |paths: &[&str]| {
            LauncherExecutable {
                relative_paths: paths.iter().map(|p| p.to_string()).collect(),
                relative_globs: Vec::new(),
            }
            .find(&prefix)
        };
        assert_eq!(find(&["Missing.exe", "Other.exe"]), Some(prefix.join("Other.exe")));
        assert_eq!(find(&["current/App.exe"]), Some(prefix.join("current/App.exe")));
        assert!(find(&["1.0/App.exe", "current/App.exe"]).is_some(), "the same program");
        assert_eq!(find(&["1.0/App.exe", "Other.exe"]), None);
        for rejected in ["Missing.exe", "Text.exe", "Link.exe", "../Outside.exe"] {
            assert_eq!(find(&[rejected]), None, "{rejected}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn dropped_folder_inspection_ranks_matching_executable_first() {
        let root = std::env::temp_dir().join(format!(
            "peligames-core-drop-{}",
            uuid::Uuid::new_v4()
        ));
        let folder = root.join("Celeste");
        fs::create_dir_all(folder.join("sub")).unwrap();
        fs::write(folder.join("CrashReporter.exe"), b"MZ").unwrap();
        fs::write(folder.join("sub/Celeste.exe"), b"MZlong-payload").unwrap();
        fs::write(folder.join("Setup.msi"), b"\xD0\xCF\x11\xE0").unwrap();

        let add = inspect_dropped_executables(&folder, "Celeste", DropImportMode::Add).unwrap();
        assert_eq!(add[0].label, "sub/Celeste.exe");
        assert!(add.iter().all(|c| c.kind != "msi"));

        let install =
            inspect_dropped_executables(&folder, "Celeste", DropImportMode::Install).unwrap();
        assert!(install.iter().any(|c| c.kind == "msi"));
        let _ = fs::remove_dir_all(&root);
    }
}
