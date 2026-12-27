//! Lifecycle of PeliGames-owned Wine/Proton executions and tracked Steam/external game sessions.
use crate::{
    bounded_logs, execution_registry, game_logs,
    game_profiles::{self, GameProfile, ProfileKind},
    installation_records::{self, InstallationRecord, InstalledEntry},
    installation_registry,
    installation_validation::{absolute, append_windows_file, native_wine, runner_backend_with, validate_executable, validate_proton, wine_environment},
    launch_environment, mangohud_config, paths, playtime, umu_manager, uninstall,
};
pub use crate::execution_registry::ExecutionStatus;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

/// Refusal shown when only one start can be handled at a time.
pub const BUSY: &str = "Um jogo ou programa já está em execução.";

pub type RawSettings = BTreeMap<String, serde_json::Value>;
pub type InstalledRecord = InstallationRecord<RawSettings, GameProfile, ProfileKind>;
pub type InstalledGameEntry = InstalledEntry<RawSettings, GameProfile>;

#[derive(Clone, Debug)]
pub struct ExecutionPaths {
    pub root: PathBuf,
    pub home: PathBuf,
    pub index: PathBuf,
    pub registry: PathBuf,
    pub game_logs: PathBuf,
    pub playtime: PathBuf,
    pub mangohud: PathBuf,
    pub umu_runners: PathBuf,
    pub direct_log_capture: bool,
}

impl ExecutionPaths {
    pub fn at(root: &Path, home: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            home: home.to_path_buf(),
            index: paths::layout::join(root, "installed-destinations.json"),
            registry: execution_registry::directory_at(root),
            game_logs: paths::layout::join(root, "game-logs"),
            playtime: paths::layout::join(root, "playtime.json"),
            mangohud: paths::layout::join(root, "MangoHUD"),
            umu_runners: paths::layout::join(root, "runners/umu"),
            direct_log_capture: false,
        }
    }
}

pub struct PreparedLaunch {
    pub name: String,
    pub command: Command,
    pub prefix: PathBuf,
    pub executable: PathBuf,
}

fn apply_custom_launch_options(command: &mut Command, value: &str) -> Result<(), String> {
    let parsed = crate::advanced_settings::parse_custom_launch_options(value)?;
    let mut overrides = Command::new("options");
    for (k, v) in parsed.env {
        overrides.env(k, v);
    }
    launch_environment::apply(command, &overrides);
    command.args(parsed.args);
    Ok(())
}

pub fn lock_prefix(prefix: &Path) -> Result<File, String> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(prefix.join(".peligames-session.lock"))
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::fd::AsRawFd;
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            return Err("Outra sessão do PeliGames ou Pelinstall já usa este prefixo.".into());
        }
    }
    Ok(file)
}

fn find_registered_entry(
    index: &Path,
    path: &str,
) -> Result<(InstalledGameEntry, BTreeSet<String>), String> {
    let roots = installation_records::destinations(index)?;
    for root in &roots {
        if let Some(record) = installation_registry::read::<InstalledRecord>(index, Path::new(root))?
            && let Some(entry) = record.entries.into_iter().find(|entry| entry.path == path)
        {
            return Ok((entry, roots));
        }
    }
    Err("Executável não registrado na biblioteca PeliGames.".into())
}

fn prepare_peligames_launch(
    paths: &ExecutionPaths,
    path: &str,
    executable: Option<&str>,
    extra_arguments: &[String],
) -> Result<PreparedLaunch, String> {
    prepare_peligames_launch_with(
        paths,
        path,
        executable,
        extra_arguments,
        || umu_manager::resolve(&paths.umu_runners, &paths.home, &|| false),
        crate::advanced_settings::executable_on_path,
    )
}

fn prepare_peligames_launch_with(
    paths: &ExecutionPaths,
    path: &str,
    executable: Option<&str>,
    extra_arguments: &[String],
    resolve_umu: impl FnOnce() -> Result<PathBuf, String>,
    resolve_wrapper: impl Fn(&str) -> Result<PathBuf, String>,
) -> Result<PreparedLaunch, String> {
    let (entry, roots) = find_registered_entry(&paths.index, path)?;
    uninstall::ensure_no_copy_dependents_at::<RawSettings, ProfileKind>(
        &paths.index,
        &roots,
        Path::new(&entry.prefix),
    )?;
    if let Some(profile) = &entry.profile {
        game_profiles::ensure_ready(profile)?;
    }

    let registered_program = executable.is_none();
    let target_exec = executable.unwrap_or(&entry.executable);
    let executable_path = validate_executable(target_exec)?;
    let proton_path = validate_proton(&entry.proton)?;
    let prefix = absolute(&entry.prefix)?;
    fs::create_dir_all(&prefix)
        .map_err(|e| format!("Não foi possível preparar o prefixo: {e}"))?;
    let prefix = prefix.canonicalize().map_err(|e| e.to_string())?;

    let backend = runner_backend_with(&entry.proton, resolve_umu)?;
    let settings: crate::advanced_settings::AdvancedSettings = serde_json::from_value(
        serde_json::to_value(&entry.advanced).map_err(|e| e.to_string())?,
    )
    .unwrap_or_default();

    settings.validate_runner(&proton_path)?;

    let mut command = crate::advanced_settings::configured_launch_command_at(
        &paths.mangohud,
        &backend,
        Some(&settings),
        resolve_wrapper,
    )?;
    peligames_mod_config::process::host_environment(&mut command);

    append_windows_file(&mut command, &executable_path);
    command.current_dir(
        executable_path
            .parent()
            .ok_or("Diretório do executável indisponível.")?,
    );
    command
        .env("WINEPREFIX", &prefix)
        .env("PROTONPATH", &proton_path)
        .env("GAMEID", "umu-default")
        .env("STORE", "none")
        .env("PROTON_VERB", "waitforexitandrun")
        .env("PROTON_LOG", "0")
        .env_remove("UMU_NO_PROTON")
        .env_remove("UMU_NO_RUNTIME")
        .stdin(Stdio::null());
    if native_wine(&proton_path).is_some() {
        wine_environment(&mut command, &proton_path, &prefix);
    }

    if registered_program {
        if let Some(options) = &settings.launch_options {
            apply_custom_launch_options(&mut command, options)?;
        } else {
            command.args(&entry.launch_arguments);
        }
    } else {
        command.args(extra_arguments);
    }

    mangohud_config::apply_game_logs_at(
        &paths.mangohud,
        &mut command,
        &entry.name,
        settings.mangohud_preset.as_ref(),
    )?;

    Ok(PreparedLaunch {
        name: entry.name,
        command,
        prefix,
        executable: executable_path,
    })
}

fn prepare_umu(
    paths: &ExecutionPaths,
    path: &str,
    program: bool,
) -> Result<Option<ExecutionStatus>, String> {
    prepare_umu_with(paths, path, program, umu_manager::installed, umu_manager::resolve)
}

/// Installs UMU when the game's Proton needs it and the system has none. Meanwhile the
/// game is published as starting, so any launcher window can show and stop it.
///
/// Returns a status when the launch ends here: the user cancelled, or this game (not
/// another `program` of it) is already being prepared. Anything else asked of a prefix
/// that is being prepared is refused, so a repeated click never opens a program twice.
fn prepare_umu_with(
    paths: &ExecutionPaths,
    path: &str,
    program: bool,
    installed: impl FnOnce(&Path, &Path) -> Result<Option<PathBuf>, String>,
    resolve: impl FnOnce(&Path, &Path, umu_manager::Cancelled) -> Result<PathBuf, String>,
) -> Result<Option<ExecutionStatus>, String> {
    let (entry, _) = find_registered_entry(&paths.index, path)?;
    if native_wine(&validate_proton(&entry.proton)?).is_some()
        || installed(&paths.umu_runners, &paths.home)?.is_some()
    {
        return Ok(None);
    }
    if let Some(current) = preparing(paths, &entry.prefix) {
        return if !program && current.path == path {
            Ok(Some(current))
        } else {
            Err(BUSY.into())
        };
    }
    let mut status = ExecutionStatus {
        id: uuid::Uuid::new_v4().to_string(),
        path: path.into(),
        state: "starting".into(),
        log: String::new(),
        error: None,
    };
    execution_registry::publish(&paths.registry, &status)?;
    let cancelled = || execution_registry::cancellation_requested(&paths.registry, &status.id);
    let result = resolve(&paths.umu_runners, &paths.home, &cancelled);
    let stopped = cancelled();
    execution_registry::finish(&paths.registry, &status.id);
    if stopped {
        status.state = "cancelled".into();
        return Ok(Some(status));
    }
    result.map(|_| None)
}

/// A session on this prefix that is still being prepared. Only those have no log:
/// `start_prepared_registered` creates it before publishing a session.
fn preparing(paths: &ExecutionPaths, prefix: &str) -> Option<ExecutionStatus> {
    let same_prefix = |other: &str| {
        let canonical = |path: &str| Path::new(path).canonicalize().ok();
        other == prefix || canonical(other).is_some_and(|other| Some(other) == canonical(prefix))
    };
    execution_registry::statuses_at(&paths.registry)
        .into_iter()
        .filter(|status| status.active() && status.log.is_empty())
        .find(|status| {
            find_registered_entry(&paths.index, &status.path)
                .is_ok_and(|(entry, _)| same_prefix(&entry.prefix))
        })
}

fn capture_execution_log(
    paths: &ExecutionPaths,
    path: &str,
    prepared: &mut PreparedLaunch,
) -> Result<PathBuf, String> {
    let (log_dir, log_path) = game_logs::prepare_at(
        &paths.game_logs,
        path,
        &prepared.name,
        &prepared.executable,
        &prepared.prefix,
    )?;
    prepared.command.env("PROTON_LOG_DIR", &log_dir);
    if paths.direct_log_capture {
        let out = fs::OpenOptions::new()
            .append(true)
            .open(&log_path)
            .map_err(|e| e.to_string())?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        prepared.command.stdout(Stdio::from(out)).stderr(Stdio::from(err));
    } else {
        bounded_logs::capture(&mut prepared.command, &log_path)?;
    }
    Ok(log_path)
}

#[cfg(target_os = "linux")]
#[derive(Clone)]
struct Process {
    pid: i32,
    parent: i32,
    group: i32,
    birth: u64,
    prefix: bool,
    executable: bool,
    application: bool,
}

#[cfg(target_os = "linux")]
fn processes(prefix: &Path, executable: &Path) -> Vec<Process> {
    let prefix_env = format!("WINEPREFIX={}", prefix.display());
    let name = if executable
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("msi"))
    {
        std::borrow::Cow::Borrowed("msiexec.exe")
    } else {
        executable.file_name().unwrap_or_default().to_string_lossy()
    };
    let mut result = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return result;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        let directory = entry.path();
        let Ok(stat) = fs::read_to_string(directory.join("stat")) else {
            continue;
        };
        let Some((_, fields)) = stat.rsplit_once(") ") else {
            continue;
        };
        let fields: Vec<_> = fields.split_whitespace().collect();
        if fields.len() < 20 || fields[0] == "Z" {
            continue;
        }
        let (Ok(parent), Ok(group), Ok(birth)) =
            (fields[1].parse(), fields[2].parse(), fields[19].parse())
        else {
            continue;
        };
        let env = fs::read(directory.join("environ")).unwrap_or_default();
        let owns_prefix = env.split(|b| *b == 0).any(|s| s == prefix_env.as_bytes());
        let cmdline = fs::read(directory.join("cmdline")).unwrap_or_default();
        let first = String::from_utf8_lossy(cmdline.split(|b| *b == 0).next().unwrap_or_default());
        let comm = fs::read_to_string(directory.join("comm")).unwrap_or_default();
        let is_executable = first
            .rsplit(['/', '\\'])
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case(&name))
            || comm.trim().eq_ignore_ascii_case(&name);
        let app_name = first
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let application = app_name.ends_with(".exe")
            && ![
                "explorer.exe",
                "services.exe",
                "winedevice.exe",
                "rpcss.exe",
                "wineboot.exe",
                "conhost.exe",
                "plugplay.exe",
            ]
            .contains(&app_name.as_str());
        result.push(Process {
            pid,
            parent,
            group,
            birth,
            prefix: owns_prefix,
            executable: is_executable,
            application,
        });
    }
    result
}

pub fn prefix_in_use(prefix: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        processes(prefix, Path::new(""))
            .iter()
            .any(|process| process.prefix)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = prefix;
        false
    }
}

pub fn steam_launch_uri(app_id: &str) -> Result<String, String> {
    let id = app_id
        .parse::<u32>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or("Steam AppID inválido.")?;
    Ok(format!("steam://launch/{id}/dialog"))
}

pub fn open_steam(app_id: &str) -> Result<Child, String> {
    Command::new("xdg-open")
        .arg(steam_launch_uri(app_id)?)
        .env_remove("LD_LIBRARY_PATH")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Falha ao abrir Steam: {e}"))
}

struct Session {
    status: Mutex<ExecutionStatus>,
    cancel: AtomicBool,
}

pub struct ExecutionManager {
    owned_sessions: Mutex<Vec<Arc<Session>>>,
    external_session: Mutex<Option<Arc<Session>>>,
}

impl Default for ExecutionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ExecutionManager {
    pub fn new() -> Self {
        Self {
            owned_sessions: Mutex::new(Vec::new()),
            external_session: Mutex::new(None),
        }
    }

    pub fn statuses(&self, paths: &ExecutionPaths) -> Result<Vec<ExecutionStatus>, String> {
        let mut result = execution_registry::statuses_at(&paths.registry);
        if let Some(session) = self
            .external_session
            .lock()
            .map_err(|e| e.to_string())?
            .clone()
        {
            let local = session.status.lock().map_err(|e| e.to_string())?.clone();
            result.retain(|s| s.id != local.id);
            result.push(local);
        }
        for session in self
            .owned_sessions
            .lock()
            .map_err(|e| e.to_string())?
            .iter()
        {
            let local = session.status.lock().map_err(|e| e.to_string())?.clone();
            result.retain(|s| s.id != local.id);
            result.push(local);
        }
        Ok(result)
    }

    pub fn active(&self, paths: &ExecutionPaths) -> bool {
        self.statuses(paths)
            .ok()
            .is_some_and(|list| list.iter().any(ExecutionStatus::active))
    }

    pub fn start_peligames_program(
        &self,
        paths: &ExecutionPaths,
        path: &str,
        executable: Option<&str>,
        arguments: &[String],
    ) -> Result<ExecutionStatus, String> {
        // Before taking the session lock: status polling and Stop must keep working
        // during a download.
        if let Some(status) = prepare_umu(paths, path, executable.is_some())? {
            return Ok(status);
        }
        let mut sessions = self.owned_sessions.lock().map_err(|e| e.to_string())?;
        let current = sessions
            .iter()
            .filter_map(|session| session.status.lock().ok().map(|s| s.clone()))
            .chain(execution_registry::statuses_at(&paths.registry))
            .find(|s| s.active() && s.path == path);
        if let Some(current) = current {
            if executable.is_none() {
                return Ok(current);
            }
            return Err(
                "Esta entrada já está em execução. Abra ferramentas pelo próprio prefixo.".into(),
            );
        }
        let may_reuse = executable.is_none();
        let prepared = prepare_peligames_launch(paths, path, executable, arguments)?;
        let session = match start_prepared_registered(
            path.to_string(),
            prepared,
            true,
            paths.clone(),
        ) {
            Ok(session) => session,
            Err(error) => {
                if may_reuse && error.contains("já usa este prefixo") {
                    for _ in 0..10 {
                        if let Some(state) = execution_registry::statuses_at(&paths.registry)
                            .into_iter()
                            .find(|s| s.path == path)
                        {
                            return Ok(state);
                        }
                        std::thread::sleep(Duration::from_millis(50));
                    }
                }
                return Err(error);
            }
        };
        let initial = session.status.lock().map_err(|e| e.to_string())?.clone();
        sessions.retain(|s| s.status.lock().map(|s| s.active()).unwrap_or(true));
        sessions.push(session);
        Ok(initial)
    }

    pub fn run_in_prefix(
        &self,
        paths: &ExecutionPaths,
        path: &str,
        executable: &str,
        arguments: &[String],
    ) -> Result<(), String> {
        if prepare_umu(paths, path, true)?.is_some() {
            return Ok(());
        }
        let mut prepared = prepare_peligames_launch(paths, path, Some(executable), arguments)?;
        capture_execution_log(paths, path, &mut prepared)?;
        prepared.command.env("PROTON_VERB", "runinprefix");
        let mut child = prepared
            .command
            .spawn()
            .map_err(|e| format!("Não foi possível abrir o programa: {e}"))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    pub fn start_steam(
        &self,
        paths: &ExecutionPaths,
        path: &str,
        app_id: &str,
    ) -> Result<ExecutionStatus, String> {
        self.start_steam_request(paths, path, app_id, || open_steam(app_id).map(Some))
    }

    pub fn start_steam_with(
        &self,
        paths: &ExecutionPaths,
        path: &str,
        app_id: &str,
        open: impl FnOnce() -> Result<Child, String>,
    ) -> Result<ExecutionStatus, String> {
        self.start_steam_request(paths, path, app_id, || open().map(Some))
    }

    /// A verified add-on may start the game itself. The Steam process monitor
    /// still owns the session and tracks the game by AppID in either case.
    pub fn start_steam_request(
        &self,
        paths: &ExecutionPaths,
        path: &str,
        app_id: &str,
        open: impl FnOnce() -> Result<Option<Child>, String>,
    ) -> Result<ExecutionStatus, String> {
        let id = app_id
            .parse::<u32>()
            .ok()
            .filter(|id| *id > 0)
            .ok_or("Steam AppID inválido.")?
            .to_string();
        self.watch_external(paths, path.to_string(), Some(id), "Steam", open)
    }

    pub fn start_external_with(
        &self,
        paths: &ExecutionPaths,
        path: &str,
        launcher: &str,
        open: impl FnOnce() -> Result<Child, String>,
    ) -> Result<ExecutionStatus, String> {
        self.watch_external(paths, path.to_string(), None, launcher, || open().map(Some))
    }

    pub fn cancel(&self, paths: &ExecutionPaths, id: &str) -> Result<ExecutionStatus, String> {
        let primary = self
            .external_session
            .lock()
            .map_err(|e| e.to_string())?
            .clone();
        let sessions = self.owned_sessions.lock().map_err(|e| e.to_string())?;
        let session = sessions
            .iter()
            .chain(primary.iter())
            .find(|s| s.status.lock().is_ok_and(|s| s.id == id));
        let Some(session) = session else {
            return execution_registry::cancel_at(&paths.registry, id);
        };
        let mut status = session.status.lock().map_err(|e| e.to_string())?;
        if status.id != id {
            return Err("Esta execução já foi substituída.".into());
        }
        if status.active() {
            status.state = "stopping".into();
            session.cancel.store(true, Ordering::Release);
        }
        Ok(status.clone())
    }

    fn watch_external(
        &self,
        paths: &ExecutionPaths,
        path: String,
        id: Option<String>,
        launcher: &str,
        open: impl FnOnce() -> Result<Option<Child>, String>,
    ) -> Result<ExecutionStatus, String> {
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (paths, path, id, launcher, open);
            return Err("Monitoramento de sessão disponível apenas no Linux.".into());
        }
        #[cfg(target_os = "linux")]
        {
            let launcher = launcher.to_string();
            let game = PathBuf::from(&path)
                .canonicalize()
                .map_err(|e| format!("Pasta do jogo indisponível: {e}"))?;
            let mut slot = self.external_session.lock().map_err(|e| e.to_string())?;
            if let Some(state) = slot
                .as_ref()
                .and_then(|s| s.status.lock().ok().map(|s| s.clone()))
                .filter(|s| s.active())
                .or_else(|| execution_registry::status_at(&paths.registry))
            {
                if state.path == path {
                    return Ok(state);
                }
                return Err(BUSY.into());
            }
            let session = Arc::new(Session {
                status: Mutex::new(ExecutionStatus {
                    id: uuid::Uuid::new_v4().to_string(),
                    path,
                    state: "starting".into(),
                    log: String::new(),
                    error: None,
                }),
                cancel: AtomicBool::new(false),
            });
            let initial = session.status.lock().map_err(|e| e.to_string())?.clone();
            execution_registry::publish(&paths.registry, &initial)?;
            let mut child = match open() {
                Ok(child) => child,
                Err(error) => {
                    execution_registry::finish(&paths.registry, &initial.id);
                    return Err(error);
                }
            };
            *slot = Some(session.clone());
            let registry = paths.registry.clone();
            let playtime_path = paths.playtime.clone();
            let session_id = initial.id.clone();
            std::thread::spawn(move || {
                let mut published_state = String::from("starting");
                let began = Instant::now();
                let mut playing: Option<(SystemTime, Instant)> = None;
                let mut last_seen = Instant::now();
                let mut stopping = None;
                let mut failure = None;
                let mut observed_launch = false;
                let mut last_process_seen = None;
                loop {
                    if let Some(opener) = child.as_mut() {
                        match opener.try_wait() {
                            Ok(Some(exit)) => {
                                child = None;
                                if !exit.success() && !session.cancel.load(Ordering::Acquire) {
                                    failure = Some(format!(
                                        "{launcher} não aceitou a solicitação de abertura."
                                    ));
                                    break;
                                }
                            }
                            Err(e) => {
                                failure = Some(e.to_string());
                                break;
                            }
                            _ => {}
                        }
                    }
                    if execution_registry::cancellation_requested(&registry, &session_id) {
                        session.cancel.store(true, Ordering::Release);
                    }
                    let processes = steam_snapshot(Path::new("/proc"), id.as_deref(), &game);
                    if !processes.is_empty() {
                        observed_launch = true;
                        last_process_seen = Some(Instant::now());
                    }
                    let cancelled = session.cancel.load(Ordering::Acquire);
                    if cancelled {
                        let since = stopping.get_or_insert_with(Instant::now);
                        for (pid, birth, _) in &processes {
                            let dir = Path::new("/proc").join(pid.to_string());
                            if steam_process_identity(&dir)
                                .is_some_and(|(_, current_birth)| current_birth == *birth)
                                && fs::read(dir.join("cmdline"))
                                    .is_ok_and(|command| !steam_client(&command))
                            {
                                unsafe {
                                    libc::kill(
                                        *pid,
                                        if since.elapsed() < Duration::from_secs(3) {
                                            libc::SIGTERM
                                        } else {
                                            libc::SIGKILL
                                        },
                                    );
                                }
                            }
                        }
                        let quiet = last_process_seen
                            .map(|last| last.max(*since).elapsed())
                            .unwrap_or_default();
                        if processes.is_empty()
                            && observed_launch
                            && quiet >= Duration::from_secs(3)
                        {
                            break;
                        }
                        if since.elapsed() >= Duration::from_secs(180) {
                            failure = Some("Não foi possível confirmar o cancelamento na Steam. Cancele a preparação pelo cliente Steam antes de tentar novamente.".into());
                            break;
                        }
                    } else if processes.iter().any(|p| p.2) {
                        playing.get_or_insert_with(|| (SystemTime::now(), Instant::now()));
                        last_seen = Instant::now();
                    } else if playing.is_some() && last_seen.elapsed() > Duration::from_secs(3) {
                        break;
                    } else if playing.is_none() && began.elapsed() > Duration::from_secs(180) {
                        failure = Some(format!(
                            "Nenhum processo do jogo foi detectado. Confira o {launcher} e tente novamente."
                        ));
                        break;
                    }
                    if let Ok(mut state) = session.status.lock() {
                        state.state = if cancelled {
                            "stopping"
                        } else if playing.is_some() {
                            "running"
                        } else {
                            "starting"
                        }
                        .into();
                        if published_state != state.state
                            && execution_registry::publish(&registry, &state).is_ok()
                        {
                            published_state = state.state.clone();
                        }
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                if let Some(mut opener) = child {
                    std::thread::spawn(move || {
                        let _ = opener.wait();
                    });
                }
                if let Ok(mut state) = session.status.lock() {
                    state.state = if failure.is_some() {
                        "failed"
                    } else if session.cancel.load(Ordering::Acquire) {
                        "cancelled"
                    } else {
                        "exited"
                    }
                    .into();
                    state.error = failure;
                    execution_registry::finish(&registry, &state.id);
                    if let Some((started, since)) = playing {
                        let _ = playtime::record_at(
                            &playtime_path,
                            &state.path,
                            started,
                            since.elapsed(),
                        );
                    }
                }
            });
            Ok(initial)
        }
    }
}

#[cfg(target_os = "linux")]
fn start_prepared_registered(
    path: String,
    mut prepared: PreparedLaunch,
    wait_for_children: bool,
    paths: ExecutionPaths,
) -> Result<Arc<Session>, String> {
    use std::os::unix::process::CommandExt;
    let lease = lock_prefix(&prepared.prefix)?;
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let current = processes(&prepared.prefix, &prepared.executable);
        let mut owners = current.iter().filter(|process| process.prefix);
        let Some(first) = owners.next() else {
            break;
        };
        // A game already using the prefix is a real conflict. Wine services
        // left briefly after a shutdown can finish before a new launch.
        if first.application || first.executable
            || owners.any(|process| process.application || process.executable)
            || Instant::now() >= deadline
        {
            return Err(
                "Já existe um processo usando este prefixo. Feche-o antes de iniciar pelo launcher."
                    .into(),
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let log = capture_execution_log(&paths, &path, &mut prepared)?;
    prepared.command.process_group(0);
    let mut child = prepared.command.spawn().map_err(|e| {
        format!(
            "Falha ao iniciar: {e}. Log: {}",
            log.display()
        )
    })?;
    let root = child.id() as i32;
    let session = Arc::new(Session {
        status: Mutex::new(ExecutionStatus {
            id: uuid::Uuid::new_v4().to_string(),
            path,
            state: "starting".into(),
            log: log.display().to_string(),
            error: None,
        }),
        cancel: AtomicBool::new(false),
    });
    if let Err(error) = execution_registry::publish(
        &paths.registry,
        &*session.status.lock().map_err(|e| e.to_string())?,
    ) {
        unsafe {
            libc::kill(-root, libc::SIGKILL);
        }
        let _ = child.wait();
        return Err(error);
    }
    let worker = session.clone();
    std::thread::spawn(move || {
        let _lease = lease;
        let mut published = worker.status.lock().ok().map(|s| s.clone());
        let mut tracked = BTreeSet::<(i32, u64)>::new();
        let mut responded = None;
        let mut playing: Option<(SystemTime, Instant)> = None;
        let mut stopping = None;
        let mut exit = None;
        let mut failure = None;
        loop {
            if let Ok(mut status) = worker.status.lock() {
                if execution_registry::cancellation_requested(&paths.registry, &status.id) {
                    worker.cancel.store(true, Ordering::Release);
                    status.state = "stopping".into();
                }
                if published.as_ref() != Some(&*status)
                    && execution_registry::publish(&paths.registry, &status).is_ok()
                {
                    published = Some(status.clone());
                }
            }
            let all = processes(&prepared.prefix, &prepared.executable);
            loop {
                let before = tracked.len();
                for p in &all {
                    if (p.group == root && (exit.is_none() || tracked.contains(&(p.pid, p.birth))))
                        || p.prefix
                        || all.iter().any(|parent| {
                            parent.pid == p.parent && tracked.contains(&(parent.pid, parent.birth))
                        })
                    {
                        tracked.insert((p.pid, p.birth));
                    }
                }
                if tracked.len() == before {
                    break;
                }
            }
            let owned: Vec<_> = all
                .iter()
                .filter(|p| tracked.contains(&(p.pid, p.birth)))
                .collect();
            if worker.cancel.load(Ordering::Acquire) {
                stopping.get_or_insert_with(Instant::now);
                if owned.iter().any(|p| p.group == root) {
                    unsafe {
                        libc::kill(-root, libc::SIGKILL);
                    }
                }
                for p in &owned {
                    if processes(&prepared.prefix, &prepared.executable)
                        .iter()
                        .any(|now| now.pid == p.pid && now.birth == p.birth)
                    {
                        if unsafe { libc::kill(p.pid, libc::SIGKILL) } != 0 {
                            let error = std::io::Error::last_os_error();
                            if error.raw_os_error() != Some(libc::ESRCH) {
                                failure = Some(format!(
                                    "Falha ao encerrar processo {}: {error}",
                                    p.pid
                                ));
                            }
                        }
                    }
                }
            } else if owned
                .iter()
                .any(|p| p.executable || (p.pid != root && p.application))
            {
                let since = responded.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_millis(500)
                    && let Ok(mut status) = worker.status.lock()
                    && status.state == "starting"
                {
                    status.state = "running".into();
                    playing.get_or_insert_with(|| (SystemTime::now(), Instant::now()));
                }
            } else {
                responded = None;
            }
            if exit.is_none() {
                match child.try_wait() {
                    Ok(value) => exit = value,
                    Err(error) => {
                        failure = Some(error.to_string());
                        break;
                    }
                }
            }
            if exit.is_some()
                && (owned.is_empty()
                    || (!wait_for_children && !worker.cancel.load(Ordering::Acquire)))
            {
                break;
            }
            if stopping.is_some_and(|since| since.elapsed() > Duration::from_secs(10))
                && let Ok(mut status) = worker.status.lock()
            {
                status.error = Some("Aguardando o sistema encerrar os processos restantes.".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let cancelled = worker.cancel.load(Ordering::Acquire);
        if !cancelled && exit.is_some_and(|s| !s.success()) {
            failure = Some(format!(
                "Proton encerrou com código {:?}. Log: {}",
                exit.and_then(|s| s.code()),
                log.display()
            ));
        }
        if let Ok(mut status) = worker.status.lock() {
            status.state = if failure.is_some() {
                "failed"
            } else if cancelled {
                "cancelled"
            } else {
                "exited"
            }
            .into();
            status.error = failure;
            execution_registry::finish(&paths.registry, &status.id);
            if let Some((started, since)) = playing {
                let _ = playtime::record_at(
                    &paths.playtime,
                    &status.path,
                    started,
                    since.elapsed(),
                );
            }
        }
    });
    Ok(session)
}

#[cfg(target_os = "linux")]
fn steam_belongs(env: &[u8], id: &str) -> bool {
    env.split(|b| *b == 0).any(|value| {
        ["SteamAppId=", "SteamGameId=", "STEAM_COMPAT_APP_ID="]
            .iter()
            .any(|key| value == format!("{key}{id}").as_bytes())
    })
}

#[cfg(target_os = "linux")]
fn steam_application(command: &[u8], executable: &Path, cwd: &Path, game: &Path) -> bool {
    let first = String::from_utf8_lossy(command.split(|b| *b == 0).next().unwrap_or_default());
    let normalized = first.replace('\\', "/");
    let normalized = normalized
        .strip_prefix("Z:")
        .or_else(|| normalized.strip_prefix("z:"))
        .unwrap_or(&normalized);
    let name = normalized
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let helper = [
        "wine",
        "wine64",
        "wine-preloader",
        "wine64-preloader",
        "wineserver",
        "python",
        "python3",
        "sh",
        "bash",
        "pressure-vessel",
        "reaper",
        "steam",
        "steamwebhelper",
        "steam-runtime-launcher-service",
        "explorer.exe",
        "services.exe",
        "winedevice.exe",
        "rpcss.exe",
        "wineboot.exe",
        "conhost.exe",
        "plugplay.exe",
    ];
    // A Flatpak launcher starts the game from the folder its sandbox sees.
    let inside = |path: &Path| {
        path.starts_with(game)
            || crate::document_portal::host_path(path).is_some_and(|path| path.starts_with(game))
    };
    !helper.contains(&name.as_str())
        && (inside(executable)
            || inside(Path::new(normalized))
            || (inside(cwd) && name.ends_with(".exe")))
}

#[cfg(target_os = "linux")]
fn steam_launch_marker(command: &[u8], id: &str) -> bool {
    let args: Vec<_> = command.split(|b| *b == 0).collect();
    args.windows(2)
        .any(|args| args[0] == b"SteamLaunch" && args[1] == format!("AppId={id}").as_bytes())
}

#[cfg(target_os = "linux")]
fn steam_client(command: &[u8]) -> bool {
    let first = command.split(|b| *b == 0).next().unwrap_or_default();
    matches!(
        first.rsplit(|b| *b == b'/').next(),
        Some(b"steam" | b"steamwebhelper")
    )
}

#[cfg(target_os = "linux")]
fn steam_process_identity(dir: &Path) -> Option<(i32, u64)> {
    use std::os::unix::fs::MetadataExt;
    if fs::metadata(dir).ok()?.uid() != unsafe { libc::geteuid() } {
        return None;
    }
    let stat = fs::read_to_string(dir.join("stat")).ok()?;
    let fields: Vec<_> = stat.rsplit_once(") ")?.1.split_whitespace().collect();
    if fields.first()? == &"Z" {
        return None;
    }
    Some((fields.get(1)?.parse().ok()?, fields.get(19)?.parse().ok()?))
}

#[cfg(target_os = "linux")]
fn steam_snapshot(root: &Path, id: Option<&str>, game: &Path) -> Vec<(i32, u64, bool)> {
    let Ok(entries) = fs::read_dir(root) else {
        return vec![];
    };
    let mut candidates = Vec::new();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|n| n.parse::<i32>().ok())
        else {
            continue;
        };
        let dir = entry.path();
        let Some((parent, birth)) = steam_process_identity(&dir) else {
            continue;
        };
        let Ok(command) = fs::read(dir.join("cmdline")) else {
            continue;
        };
        if steam_client(&command) {
            continue;
        }
        let matched = if let Some(id) = id {
            steam_launch_marker(&command, id)
                || steam_belongs(&fs::read(dir.join("environ")).unwrap_or_default(), id)
        } else {
            let executable = fs::read_link(dir.join("exe")).unwrap_or_default();
            let cwd = fs::read_link(dir.join("cwd")).unwrap_or_default();
            steam_application(&command, &executable, &cwd, game)
        };
        candidates.push((pid, parent, birth, command, matched));
    }
    loop {
        let parents: HashMap<_, _> = candidates
            .iter()
            .filter(|p| p.4)
            .map(|p| (p.0, p.2))
            .collect();
        let mut changed = false;
        for process in &mut candidates {
            if !process.4
                && parents
                    .get(&process.1)
                    .is_some_and(|birth| *birth <= process.2)
            {
                process.4 = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    candidates
        .into_iter()
        .filter(|p| p.4)
        .map(|p| {
            let dir = root.join(p.0.to_string());
            let own = steam_application(
                &p.3,
                &fs::read_link(dir.join("exe")).unwrap_or_default(),
                &fs::read_link(dir.join("cwd")).unwrap_or_default(),
                game,
            );
            (p.0, p.2, own)
        })
        .collect()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!("{tag}-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_exec(path: &Path, script: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn register_fixture_game(
        temp: &TempDir,
        name: &str,
        wine_script: &str,
    ) -> (ExecutionPaths, String, PathBuf) {
        let root = temp.0.join("cfg");
        let home = temp.0.join("home");
        fs::create_dir_all(&home).unwrap();
        let mut paths = ExecutionPaths::at(&root, &home);
        paths.direct_log_capture = true;

        let runner = temp.0.join("wine-runner");
        write_exec(&runner.join("bin/wine"), wine_script);
        write_exec(&runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n");

        let game_dir = temp.0.join("games").join(name);
        let prefix = game_dir.join("prefix");
        fs::create_dir_all(prefix.join("drive_c")).unwrap();
        let exe = game_dir.join("fixture.exe");
        fs::write(&exe, b"MZfixture").unwrap();

        let record = InstalledRecord {
            name: name.into(),
            directory: game_dir.to_string_lossy().into_owned(),
            prefix: prefix.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            installer: exe.to_string_lossy().into_owned(),
            cover_url: None,
            entries: vec![InstalledGameEntry {
                discovery_source: None,
                recommended: true,
                shortcut: None,
                profile: None,
                launch_arguments: vec!["--arg1".into()],
                advanced: RawSettings::new(),
                name: name.into(),
                path: exe.to_string_lossy().into_owned(),
                directory: game_dir.to_string_lossy().into_owned(),
                executable: exe.to_string_lossy().into_owned(),
                prefix: prefix.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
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
        installation_registry::store(&paths.index, &record).unwrap();
        let mut roots = installation_records::destinations(&paths.index).unwrap();
        roots.insert(game_dir.to_string_lossy().into_owned());
        fs::create_dir_all(paths.index.parent().unwrap()).unwrap();
        fs::write(&paths.index, serde_json::to_vec_pretty(&roots).unwrap()).unwrap();
        (paths, exe.to_string_lossy().into_owned(), game_dir)
    }

    #[test]
    fn peligames_execution_tracks_running_writes_log_and_records_playtime() {
        let temp = TempDir::new("peligames-exec-run");
        let sleep_bin = temp.0.join("fixture.exe");
        let runner_script = r#"#!/bin/sh
echo "mock wine running args=$*"
python3 -c 'import os, time; os.execv("/bin/sleep", ["fixture.exe", "0.9"])'
"#;
        let _ = sleep_bin;
        let (paths, entry_path, _) = register_fixture_game(&temp, "Fixture Game", runner_script);
        let manager = ExecutionManager::new();
        let initial = manager
            .start_peligames_program(&paths, &entry_path, None, &[])
            .unwrap();
        assert_eq!(initial.state, "starting");
        assert!(Path::new(&initial.log).is_file());

        let deadline = Instant::now() + Duration::from_secs(6);
        let mut saw_running = false;
        let mut final_state = String::new();
        while Instant::now() < deadline {
            let list = manager.statuses(&paths).unwrap();
            if let Some(status) = list.iter().find(|s| s.id == initial.id) {
                if status.state == "running" {
                    saw_running = true;
                }
                if !status.active() {
                    final_state = status.state.clone();
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        assert!(saw_running, "session should reach running state");
        assert_eq!(final_state, "exited");
        let log_text = fs::read_to_string(&initial.log).unwrap();
        assert!(log_text.contains("mock wine running args="));
        assert!(log_text.contains("--arg1"));
        let recorded = playtime::read_at(&paths.playtime);
        assert!(recorded.contains_key(&entry_path));
    }

    fn edit_entry(
        paths: &ExecutionPaths,
        game_dir: &Path,
        edit: impl FnOnce(&mut InstalledGameEntry),
    ) {
        let mut record = installation_registry::read::<InstalledRecord>(&paths.index, game_dir)
            .unwrap()
            .unwrap();
        edit(&mut record.entries[0]);
        installation_registry::store(&paths.index, &record).unwrap();
    }

    fn save_options(paths: &ExecutionPaths, game_dir: &Path, advanced: serde_json::Value) {
        edit_entry(paths, game_dir, |entry| {
            entry.advanced = serde_json::from_value(advanced).unwrap();
            entry.advanced.insert("schema_version".into(), 2.into());
        });
    }

    /// Switches the fixture to a Proton runner, which needs UMU to start.
    fn use_proton(temp: &TempDir, paths: &ExecutionPaths, game_dir: &Path) {
        let proton = temp.0.join("GE-Proton");
        write_exec(&proton.join("proton"), "#!/bin/sh\nexit 0\n");
        edit_entry(paths, game_dir, |entry| {
            entry.proton = proton.to_string_lossy().into_owned();
        });
    }

    /// Only what the fixture provides: the machine running the tests may have its own UMU.
    fn fixture_umu(base: &Path, home: &Path) -> Result<Option<PathBuf>, String> {
        umu_manager::installed_on(None, base, home)
    }

    fn prepared_words(paths: &ExecutionPaths, path: &str, program: Option<&str>) -> Vec<String> {
        let command = prepare_peligames_launch_with(
            paths,
            path,
            program,
            &["--extra".into()],
            || fixture_umu(&paths.umu_runners, &paths.home)?.ok_or("UMU ausente".into()),
            |tool| Ok(Path::new("/tools").join(tool)),
        )
        .unwrap()
        .command;
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn saved_launch_tools_wrap_the_runner_in_the_original_order() {
        let temp = TempDir::new("peligames-exec-tools");
        let (paths, path, game_dir) =
            register_fixture_game(&temp, "Tools Game", "#!/bin/sh\nexit 0\n");
        let wine = temp
            .0
            .canonicalize()
            .unwrap()
            .join("wine-runner/bin/wine")
            .to_string_lossy()
            .into_owned();
        let wrapper = |enabled| {
            serde_json::json!({"program": "/opt/my wrapper", "arguments": "--mode 'a b'", "enabled": enabled})
        };
        let gamescope = serde_json::json!({
            "model_version": 2, "enable_upscaling": true, "width": 1280, "height": 720,
            "output_width": 2560, "output_height": 1440, "filter": "fsr", "window_type": "fullscreen"
        });
        let scope_words = [
            "/tools/gamescope", "-w", "1280", "-h", "720", "-W", "2560", "-H", "1440", "-F", "fsr",
            "-f", "--",
        ];
        let gamemode = serde_json::json!({"gamemode": true});
        let cases: [(serde_json::Value, Vec<&str>); 6] = [
            (serde_json::json!({}), vec![]),
            (serde_json::json!({"wrappers": [wrapper(false)], "options": {"gamemode": false}}), vec![]),
            (serde_json::json!({"wrappers": [wrapper(true)]}), vec!["/opt/my wrapper", "--mode", "a b"]),
            (serde_json::json!({"gamescope": gamescope}), scope_words.to_vec()),
            (serde_json::json!({"options": gamemode}), vec!["/tools/gamemoderun"]),
            (
                serde_json::json!({"wrappers": [wrapper(true)], "gamescope": gamescope, "options": gamemode}),
                ["/opt/my wrapper", "--mode", "a b"]
                    .into_iter()
                    .chain(scope_words)
                    .chain(["/tools/gamemoderun"])
                    .collect(),
            ),
        ];
        for (options, tools) in cases {
            save_options(&paths, &game_dir, options.clone());
            let mut expected = tools;
            expected.extend([wine.as_str(), path.as_str(), "--arg1"]);
            assert_eq!(prepared_words(&paths, &path, None), expected, "{options}");
        }

        // Another program of the prefix gets the same tools and its own arguments.
        let words = prepared_words(&paths, &path, Some(&path));
        assert_eq!(words.first().unwrap(), "/opt/my wrapper");
        assert_eq!(words[words.len() - 3..], [wine.as_str(), &path, "--extra"]);

        save_options(
            &paths,
            &game_dir,
            serde_json::json!({"options": gamemode, "launch_options": "FOO=bar %command% -dx11"}),
        );
        assert_eq!(
            prepared_words(&paths, &path, None),
            ["/tools/gamemoderun", &wine, &path, "-dx11"]
        );

        let missing = prepare_peligames_launch_with(
            &paths,
            &path,
            None,
            &[],
            || panic!("UMU is not needed"),
            |tool| Err(format!("{tool} ausente")),
        );
        assert_eq!(missing.err().unwrap(), "gamemoderun ausente");
    }

    #[test]
    fn mangohud_follows_the_global_switch_and_the_choice_of_each_game() {
        let temp = TempDir::new("peligames-exec-mangohud");
        let (paths, path, game_dir) =
            register_fixture_game(&temp, "Hud Game", "#!/bin/sh\nexit 0\n");
        assert_eq!(paths.mangohud, paths.root.join("components/MangoHUD"));
        let global = |enabled: bool| {
            let mut profile = mangohud_config::defaults();
            profile.insert("launcher_enabled".into(), enabled.into());
            mangohud_config::write_in(&paths.mangohud, &profile, false).unwrap();
        };
        let launch = |settings: serde_json::Value| {
            save_options(&paths, &game_dir, settings);
            prepare_peligames_launch_with(
                &paths,
                &path,
                None,
                &[],
                || panic!("UMU is not needed"),
                |tool| Ok(Path::new("/tools").join(tool)),
            )
            .map(|prepared| prepared.command)
        };
        let program = |command: &Command| command.get_program().to_string_lossy().into_owned();
        let variable = |command: &Command, name: &str| {
            command
                .get_envs()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
        };
        let profile = paths
            .mangohud
            .join("game-configs/Hud Game.conf")
            .to_string_lossy()
            .into_owned();

        global(false);
        let plain = launch(serde_json::json!({})).unwrap();
        assert!(program(&plain).ends_with("wine-runner/bin/wine"));
        assert_eq!(variable(&plain, "MANGOHUD_CONFIGFILE"), None);
        let chosen = launch(serde_json::json!({"mangohud_enabled": true})).unwrap();
        assert_eq!(program(&chosen), "/tools/mangohud");
        assert_eq!(variable(&chosen, "MANGOHUD_CONFIGFILE"), Some(profile.clone()));
        // A limit alone also needs the tool, with the panel hidden.
        let limited = launch(serde_json::json!({"mangohud_fps_limit": 60})).unwrap();
        assert_eq!(program(&limited), "/tools/mangohud");
        assert_eq!(
            variable(&limited, "MANGOHUD_CONFIG").as_deref(),
            Some("read_cfg,fps_limit=60,no_display=1")
        );

        global(true);
        let monitored = launch(serde_json::json!({"options": {"gamemode": true}})).unwrap();
        assert_eq!(program(&monitored), "/tools/mangohud");
        assert_eq!(monitored.get_args().next().unwrap(), "/tools/gamemoderun");
        assert_eq!(variable(&monitored, "MANGOHUD_CONFIGFILE"), Some(profile));
        let refused = launch(serde_json::json!({"mangohud_enabled": false})).unwrap();
        assert!(program(&refused).ends_with("wine-runner/bin/wine"));
        assert_eq!(variable(&refused, "MANGOHUD").as_deref(), Some("0"));

        let gamescope = serde_json::json!({
            "model_version": 2, "enable_upscaling": true, "width": 1280, "height": 720,
            "output_width": 2560, "output_height": 1440, "filter": "fsr"
        });
        let error = launch(serde_json::json!({"gamescope": gamescope})).unwrap_err();
        assert!(error.contains("MangoHUD global não é compatível"), "{error}");
        let scoped =
            launch(serde_json::json!({"gamescope": gamescope, "mangohud_enabled": false})).unwrap();
        assert_eq!(program(&scoped), "/tools/gamescope");

        save_options(&paths, &game_dir, serde_json::json!({}));
        let missing = prepare_peligames_launch_with(
            &paths,
            &path,
            None,
            &[],
            || panic!("UMU is not needed"),
            |tool| Err(format!("{tool} ausente")),
        );
        assert_eq!(missing.err().unwrap(), "mangohud ausente");
    }

    #[test]
    fn enabled_wrapper_really_runs_around_the_game() {
        let temp = TempDir::new("peligames-exec-wrapper");
        let (paths, path, game_dir) = register_fixture_game(
            &temp,
            "Wrapped Game",
            "#!/bin/sh\necho \"wrapped=$PELI_WRAPPED args=$*\"\n",
        );
        save_options(
            &paths,
            &game_dir,
            serde_json::json!({"wrappers": [
                {"program": "/usr/bin/env", "arguments": "PELI_WRAPPED=yes", "enabled": true}
            ]}),
        );
        let manager = ExecutionManager::new();
        let initial = manager
            .start_peligames_program(&paths, &path, None, &[])
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(6);
        while Instant::now() < deadline && manager.active(&paths) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let log = fs::read_to_string(&initial.log).unwrap();
        assert!(log.contains("wrapped=yes args="), "{log}");
    }

    #[test]
    fn disabled_options_clear_inherited_variables_and_unsupported_ones_are_refused() {
        let temp = TempDir::new("peligames-exec-env");
        let (paths, path, game_dir) =
            register_fixture_game(&temp, "Env Game", "#!/bin/sh\nexit 0\n");
        let variable = |name: &str| {
            prepare_peligames_launch(&paths, &path, None, &[])
                .unwrap()
                .command
                .get_envs()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
        };
        assert_eq!(variable("DXVK_HDR"), Some(None));
        save_options(
            &paths,
            &game_dir,
            serde_json::json!({"options": {"dxvk_hdr": true, "pulse_latency": true}}),
        );
        assert_eq!(variable("PULSE_LATENCY_MSEC"), Some(Some("60".into())));
        assert_eq!(variable("DXVK_HDR"), Some(Some("1".into())));

        save_options(&paths, &game_dir, serde_json::json!({"options": {"wow64": true}}));
        let error = prepare_peligames_launch(&paths, &path, None, &[]).err().unwrap();
        assert!(error.contains("não funciona com Wine"), "{error}");
    }

    #[test]
    fn umu_preparation_is_visible_and_can_be_stopped() {
        let temp = TempDir::new("peligames-exec-umu-stop");
        let (paths, path, game_dir) =
            register_fixture_game(&temp, "Umu Game", "#!/bin/sh\nexit 0\n");
        use_proton(&temp, &paths, &game_dir);
        let manager = ExecutionManager::new();
        let outcome = std::thread::scope(|scope| {
            let start = scope.spawn(|| {
                prepare_umu_with(&paths, &path, false, fixture_umu, |base, _, cancelled| {
                    assert_eq!(base, paths.umu_runners);
                    let deadline = Instant::now() + Duration::from_secs(5);
                    while !cancelled() {
                        assert!(Instant::now() < deadline, "Stop never reached the download");
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err("interrompido".into())
                })
            });
            let deadline = Instant::now() + Duration::from_secs(5);
            let preparing = loop {
                if let Some(status) = manager.statuses(&paths).unwrap().pop() {
                    break status;
                }
                assert!(Instant::now() < deadline, "preparation was never published");
                std::thread::sleep(Duration::from_millis(10));
            };
            assert_eq!((preparing.path.as_str(), preparing.state.as_str()), (path.as_str(), "starting"));
            manager.cancel(&paths, &preparing.id).unwrap();
            start.join().unwrap()
        });
        let status = outcome.unwrap().expect("a stopped preparation ends the launch");
        assert_eq!(status.state, "cancelled");
        assert_eq!(status.error, None);
        assert!(!manager.active(&paths));
    }

    #[test]
    fn a_repeated_launch_waits_for_no_second_umu_download() {
        let temp = TempDir::new("peligames-exec-umu-twice");
        let (paths, path, game_dir) =
            register_fixture_game(&temp, "Umu Game", "#!/bin/sh\nexit 0\n");
        use_proton(&temp, &paths, &game_dir);
        let again = |program| {
            prepare_umu_with(&paths, &path, program, fixture_umu, |_, _, _| {
                panic!("the prefix is already being prepared")
            })
        };
        let first = prepare_umu_with(&paths, &path, true, fixture_umu, |_, _, _| {
            assert_eq!(again(true), Err(BUSY.into()), "second click on a program");
            let current = again(false).unwrap().expect("Play follows the running preparation");
            assert_eq!((current.path.as_str(), current.state.as_str()), (path.as_str(), "starting"));
            Ok(PathBuf::from("/fixture/umu-run"))
        });
        assert_eq!(first, Ok(None));
        assert!(execution_registry::statuses_at(&paths.registry).is_empty());

        // A game that is really running does not count as a preparation.
        let running = ExecutionStatus {
            id: uuid::Uuid::new_v4().to_string(),
            path: path.clone(),
            state: "running".into(),
            log: "/fixture/game.log".into(),
            error: None,
        };
        execution_registry::publish(&paths.registry, &running).unwrap();
        let prepared = prepare_umu_with(&paths, &path, true, fixture_umu, |_, _, _| {
            Ok(PathBuf::from("/fixture/umu-run"))
        });
        assert_eq!(prepared, Ok(None));
    }

    #[test]
    fn umu_failure_releases_the_game_and_a_ready_umu_runs_it() {
        let temp = TempDir::new("peligames-exec-umu");
        let (paths, path, game_dir) =
            register_fixture_game(&temp, "Umu Game", "#!/bin/sh\nexit 0\n");
        // Native Wine never asks for UMU.
        let unexpected = |_: &Path, _: &Path, _: umu_manager::Cancelled| -> Result<PathBuf, String> {
            panic!("UMU is not needed")
        };
        assert_eq!(prepare_umu_with(&paths, &path, false, fixture_umu, unexpected), Ok(None));

        use_proton(&temp, &paths, &game_dir);
        let failed = prepare_umu_with(&paths, &path, false, fixture_umu, |_, _, _| Err("sem conexão".into()));
        assert_eq!(failed, Err("sem conexão".into()));
        assert!(execution_registry::statuses_at(&paths.registry).is_empty());

        let umu = paths.home.join(".local/bin/umu-run");
        write_exec(&umu, "#!/bin/sh\nexit 0\n");
        assert_eq!(prepare_umu_with(&paths, &path, false, fixture_umu, unexpected), Ok(None));
        save_options(&paths, &game_dir, serde_json::json!({"options": {"gamemode": true}}));
        assert_eq!(
            prepared_words(&paths, &path, None),
            ["/tools/gamemoderun", umu.to_str().unwrap(), &path, "--arg1"]
        );
    }

    #[test]
    fn peligames_execution_cancels_active_session_gracefully() {
        let temp = TempDir::new("peligames-exec-cancel");
        let runner_script = r#"#!/bin/sh
python3 -c 'import os; os.execv("/bin/sleep", ["fixture.exe", "30"])'
"#;
        let (paths, entry_path, _) = register_fixture_game(&temp, "Cancel Game", runner_script);
        let manager = ExecutionManager::new();
        let initial = manager
            .start_peligames_program(&paths, &entry_path, None, &[])
            .unwrap();
        let cancelling = manager.cancel(&paths, &initial.id).unwrap();
        assert_eq!(cancelling.state, "stopping");

        let deadline = Instant::now() + Duration::from_secs(6);
        let mut settled = None;
        while Instant::now() < deadline {
            let list = manager.statuses(&paths).unwrap();
            if let Some(status) = list.iter().find(|s| s.id == initial.id)
                && !status.active()
            {
                settled = Some(status.state.clone());
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        assert_eq!(settled.as_deref(), Some("cancelled"));
    }

    #[test]
    fn reserved_base_prefix_is_rejected_before_launch() {
        let temp = TempDir::new("peligames-exec-reserved");
        let (paths, entry_path, game_dir) =
            register_fixture_game(&temp, "Base Game", "#!/bin/sh\nexit 0\n");

        // Register an overlay copy pointing to Base Game's prefix
        let copy_dir = temp.0.join("games/Base Copy");
        fs::create_dir_all(&copy_dir).unwrap();
        fs::write(
            copy_dir.join("copy.json"),
            serde_json::to_vec(&serde_json::json!({
                "kind": "overlay",
                "source": game_dir.join("prefix").canonicalize().unwrap()
            }))
            .unwrap(),
        )
        .unwrap();
        let copy_exe = copy_dir.join("fixture.exe");
        fs::write(&copy_exe, b"MZfixture").unwrap();
        let base_prefix = game_dir.join("prefix").canonicalize().unwrap();
        let copy_profile = GameProfile {
            kind: ProfileKind::Overlay,
            base: base_prefix.to_string_lossy().into_owned(),
            root: copy_dir
                .join(".peligames-overlay/profiles")
                .join(uuid::Uuid::new_v4().to_string())
                .to_string_lossy()
                .into_owned(),
            flat_copy: true,
        };
        let mut copy_record =
            installation_registry::read::<InstalledRecord>(&paths.index, &game_dir)
                .unwrap()
                .unwrap();
        copy_record.name = "Base Copy".into();
        copy_record.directory = copy_dir.to_string_lossy().into_owned();
        copy_record.entries[0].profile = Some(copy_profile);
        copy_record.entries[0].path = copy_exe.to_string_lossy().into_owned();
        installation_registry::store(&paths.index, &copy_record).unwrap();
        let mut roots = installation_records::destinations(&paths.index).unwrap();
        roots.insert(copy_dir.to_string_lossy().into_owned());
        fs::write(&paths.index, serde_json::to_vec_pretty(&roots).unwrap()).unwrap();

        let manager = ExecutionManager::new();
        let err = manager
            .start_peligames_program(&paths, &entry_path, None, &[])
            .unwrap_err();
        assert!(err.contains("reservado"), "unexpected error: {err}");
    }

    #[test]
    fn steam_execution_tracks_app_id_and_records_playtime() {
        use std::os::unix::process::CommandExt;
        let temp = TempDir::new("peligames-exec-steam");
        let root = temp.0.join("cfg");
        let home = temp.0.join("home");
        let game_dir = temp.0.join("steam/common/Fixture");
        fs::create_dir_all(&game_dir).unwrap();
        fs::create_dir_all(&home).unwrap();
        let mut paths = ExecutionPaths::at(&root, &home);
        paths.direct_log_capture = true;
        let manager = ExecutionManager::new();
        let fake_arg0 = game_dir.join("fixture-game");
        let initial = manager
            .start_steam_with(&paths, game_dir.to_str().unwrap(), "987654", || {
                Command::new("/bin/sleep")
                    .arg("0.6")
                    .arg0(&fake_arg0)
                    .env("SteamAppId", "987654")
                    .spawn()
                    .map_err(|e| e.to_string())
            })
            .unwrap();
        assert_eq!(initial.state, "starting");

        let deadline = Instant::now() + Duration::from_secs(10);
        let mut saw_running = false;
        let mut final_state = String::new();
        while Instant::now() < deadline {
            let list = manager.statuses(&paths).unwrap();
            if let Some(status) = list.iter().find(|s| s.id == initial.id) {
                if status.state == "running" {
                    saw_running = true;
                }
                if !status.active() {
                    final_state = status.state.clone();
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(saw_running, "Steam session should enter running state");
        assert_eq!(final_state, "exited");
        let recorded = playtime::read_at(&paths.playtime);
        assert!(recorded.contains_key(game_dir.to_str().unwrap()));
    }

    #[test]
    fn game_started_through_the_document_portal_belongs_to_its_real_folder() {
        let temp = TempDir::new("peligames-exec-portal");
        let game = temp.0.join("Fixture");
        let other = temp.0.join("Other");
        fs::create_dir_all(&game).unwrap();
        fs::create_dir_all(&other).unwrap();
        let shared = crate::document_portal::Shared::new(&game);
        let wine = Path::new("/app/wine64-preloader");
        let program = b"C:\\Fixture.exe\0";
        assert!(steam_application(program, wine, shared.path(), &game));
        assert!(!steam_application(program, wine, shared.path(), &other));
        let started = format!("Z:{}\0", shared.path().display()).replace('/', "\\");
        assert!(steam_application(started.as_bytes(), wine, Path::new("/"), &game));
        assert!(!steam_application(started.as_bytes(), wine, Path::new("/"), &other));
    }
}
