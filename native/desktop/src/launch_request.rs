//! Desktop shortcuts enter the same execution service as the library's Play button.
use crate::{DesktopServices, execution::ExecutionStatus, library::LibraryGame};
use peligames_core::{
    desktop_shortcuts::REPLACED,
    pelinstall::{self, LaunchReport},
};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdout, Command, Stdio},
    time::{Duration, SystemTime},
};

pub(crate) const MONITOR_ARG: &str = "--monitor-game";
const REPORT_PREFIX: &str = "peligames-session:";

pub struct ExecutionMonitor {
    child: Child,
    reports: BufReader<ChildStdout>,
}

impl ExecutionMonitor {
    pub async fn finish(mut self) -> Result<ExecutionStatus, String> {
        let (send, receive) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let result = read_report(&mut self.reports)
                .and_then(|status| status.ok_or("O monitor encerrou sem um estado final.".into()));
            let _ = self.child.wait();
            let _ = send.send(result);
        });
        receive.await.map_err(|e| e.to_string())?
    }
}

fn read_report(reader: &mut impl BufRead) -> Result<Option<ExecutionStatus>, String> {
    let mut line = String::new();
    while reader.read_line(&mut line).map_err(|e| e.to_string())? != 0 {
        if let Some(report) = line.strip_prefix(REPORT_PREFIX) {
            return serde_json::from_str::<Result<Option<ExecutionStatus>, String>>(report)
                .map_err(|e| e.to_string())?;
        }
        line.clear();
    }
    Err("O monitor de execução encerrou sem resposta.".into())
}

/// What a desktop entry opens. A launcher in the temporary folder, as one that is being developed,
/// is gone after a restart, so the installed one is used in its place.
pub(crate) fn shortcut_launcher() -> Result<PathBuf, String> {
    let own = own_launcher()?;
    Ok(lasting(own, &std::env::temp_dir(), || {
        let root = pelinstall::install_root().ok();
        root.map(|root| root.join("peligames"))
            .into_iter()
            .chain([PathBuf::from("/usr/bin/peligames")])
            .find(|command| command.is_file())
    }))
}

fn lasting(
    own: PathBuf,
    temporary: &Path,
    installed: impl FnOnce() -> Option<PathBuf>,
) -> PathBuf {
    if own.starts_with(temporary) { installed().unwrap_or(own) } else { own }
}

/// This same launcher: the installed command or the AppImage path, which survives unmounting its
/// AppDir.
pub(crate) fn own_launcher() -> Result<PathBuf, String> {
    if let Some(command) = pelinstall::installed_command() {
        return Ok(command);
    }
    if let Some(image) = pelinstall::running_appimage() {
        return Ok(image);
    }
    std::env::current_exe().map(in_place).map_err(|e| e.to_string())
}

/// The system marks the path of a program that was updated while it is open.
fn in_place(program: PathBuf) -> PathBuf {
    match program.to_str().and_then(|path| path.strip_suffix(REPLACED)) {
        Some(path) => path.into(),
        None => program,
    }
}

/// This launcher, opened to own one game session.
pub fn monitor_command() -> Result<Command, String> {
    #[cfg(target_os = "linux")]
    let executable = Path::new("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut command = Command::new(executable);
    command.arg(MONITOR_ARG);
    Ok(command)
}

pub fn start_monitor(
    mut command: Command,
    game: &LibraryGame,
) -> Result<Option<(ExecutionStatus, ExecutionMonitor)>, String> {
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;

    let payload = serde_json::to_vec(game).map_err(|e| e.to_string())?;
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let mut reports = BufReader::new(child.stdout.take().expect("piped monitor stdout"));
    let sent = {
        let mut request = child.stdin.take().expect("piped monitor stdin");
        request.write_all(&payload).map_err(|e| e.to_string())
    };
    // The monitor reads one JSON document from stdin and waits for EOF.
    let initial = sent.and_then(|_| read_report(&mut reports));
    match initial {
        Ok(Some(status)) => Ok(Some((status, ExecutionMonitor { child, reports }))),
        Ok(None) => {
            let _ = child.wait();
            Ok(None)
        }
        Err(error) => {
            let _ = child.wait();
            Err(error)
        }
    }
}

fn write_report(result: Result<Option<ExecutionStatus>, String>) {
    if let Ok(json) = serde_json::to_string(&result) {
        // A closed UI drops the pipe while the monitor still owns the game.
        let _ = writeln!(std::io::stdout().lock(), "{REPORT_PREFIX}{json}");
    }
}

fn wait_for_session(
    services: &DesktopServices,
    home: &Path,
    mut status: ExecutionStatus,
) -> Result<ExecutionStatus, String> {
    while status.active() {
        std::thread::sleep(Duration::from_millis(250));
        let statuses = services.execution_statuses(home)?;
        if let Some(current) = statuses.into_iter().find(|current| current.id == status.id) {
            status = current;
        } else {
            status.state = "exited".into();
            status.error = None;
        }
    }
    Ok(status)
}

/// Owns one game session for the launcher that started this process.
pub fn run_monitor(services: &DesktopServices, home: &Path) {
    let initial = serde_json::from_reader::<_, LibraryGame>(std::io::stdin().lock())
        .map_err(|e| e.to_string())
        .and_then(|game| services.start_game(home, &game));
    write_report(initial.clone());
    if let Ok(Some(status)) = initial {
        write_report(wait_for_session(services, home, status).map(Some));
    }
}

pub(crate) fn refuse_monitor(error: String) {
    write_report(Err(error));
}

/// Position of the only game a shortcut identification refers to.
pub fn requested_game(games: &[LibraryGame], id: &str) -> Option<usize> {
    let mut matches = games.iter().enumerate().filter(|(_, game)| {
        if let Some(external) = id.strip_prefix("external:") {
            game.external_id.as_deref() == Some(external)
        } else {
            game.id() == id
        }
    });
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index)
}

/// Runs a desktop shortcut to the end of its session, without opening the launcher.
pub(crate) fn run_shortcut(
    services: &DesktopServices,
    home: &Path,
    id: &str,
) -> Result<(), LaunchReport> {
    let failed = |error: String, log: Option<String>| LaunchReport {
        entry: id.into(),
        error,
        log,
    };
    let started_at = SystemTime::now();
    let games = services.library().map_err(|error| failed(error, None))?;
    let index = requested_game(&games, id).ok_or_else(|| {
        failed(
            "Jogo não encontrado de forma única na biblioteca. Atualize o atalho pelo PeliGames."
                .into(),
            None,
        )
    })?;
    let Some(status) = services
        .start_game(home, &games[index])
        .map_err(|error| failed(error, None))?
    else {
        return Ok(());
    };
    let log = Some(status.log.clone()).filter(|log| !log.is_empty());
    let finished =
        wait_for_session(services, home, status).map_err(|error| failed(error, log.clone()))?;
    if finished.state == "cancelled" {
        return Ok(());
    }
    let Some(error) = finished.error else {
        return Ok(());
    };
    let hint = pelinstall::fatal_session_logs(&finished.log, started_at);
    let error = hint.map_or(error.clone(), |hint| format!("{error} {hint}"));
    Err(failed(error, log))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(path: &str, external_id: Option<&str>) -> LibraryGame {
        serde_json::from_value(serde_json::json!({
            "info": {"name": path, "path": path, "app_id": null, "cover_url": null, "launcher": "PeliGames"},
            "external_id": external_id,
        }))
        .unwrap()
    }

    #[test]
    fn a_program_updated_while_open_keeps_its_path() {
        assert_eq!(in_place("/opt/peligames (deleted)".into()), Path::new("/opt/peligames"));
        assert_eq!(in_place("/opt/peligames".into()), Path::new("/opt/peligames"));
    }

    #[test]
    fn a_launcher_that_will_be_gone_leaves_the_shortcuts_to_the_installed_one() {
        let installed = PathBuf::from("/home/ana/.local/share/PeliGames/peligames");
        let of = |own: &str, installed: Option<PathBuf>| {
            lasting(own.into(), Path::new("/tmp"), || installed)
        };
        let own = "/tmp/check/peligames-native";
        assert_eq!(of(own, Some(installed.clone())), installed);
        assert_eq!(of(own, None), Path::new(own));
        assert_eq!(of("/opt/peligames", Some(installed)), Path::new("/opt/peligames"));
    }

    #[test]
    fn shortcuts_resolve_only_one_game() {
        let games = [
            game("/games/a.exe", None),
            game("/games/b", Some("Steam:native:42")),
            game("/games/twice", None),
            game("/games/twice", None),
        ];
        assert_eq!(requested_game(&games, "/games/a.exe"), Some(0));
        assert_eq!(requested_game(&games, "external:Steam:native:42"), Some(1));
        assert_eq!(requested_game(&games, "external:Steam:native:4"), None);
        assert_eq!(requested_game(&games, "/games/twice"), None);
    }

    #[test]
    fn a_shortcut_to_a_missing_game_reports_its_entry() {
        let root = tempfile::tempdir().unwrap();
        let services = DesktopServices::open(root.path().join("config")).unwrap();
        let report = run_shortcut(&services, root.path(), "/games/missing.exe").unwrap_err();
        assert_eq!(report.entry, "/games/missing.exe");
        assert!(report.error.contains("Jogo não encontrado"));
        assert_eq!(report.log, None);
    }
}
