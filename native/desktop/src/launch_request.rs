//! Desktop shortcuts enter the same execution service as the library's Play button.
use crate::{DesktopServices, execution::ExecutionStatus, library::LibraryGame};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Child, ChildStdout, Command, Stdio},
    time::Duration,
};

const MONITOR_ARG: &str = "--monitor-game";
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

/// Desktop entries must use the AppImage path, which survives unmounting its AppDir.
pub(crate) fn shortcut_launcher() -> Result<std::path::PathBuf, String> {
    if let Some(image) = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
    {
        return Ok(image);
    }
    std::env::current_exe().map_err(|e| e.to_string())
}

pub fn start_monitor(
    game: &LibraryGame,
) -> Result<Option<(ExecutionStatus, ExecutionMonitor)>, String> {
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;

    #[cfg(target_os = "linux")]
    let executable = Path::new("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let payload = serde_json::to_vec(game).map_err(|e| e.to_string())?;
    let mut command = Command::new(executable);
    command
        .arg(MONITOR_ARG)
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

fn requested(args: &[String]) -> Result<Option<&str>, String> {
    let Some(index) = args.iter().position(|arg| arg == "--launch-game") else {
        return Ok(None);
    };
    if args.len() != index + 2 || index != 1 {
        return Err("Use --launch-game seguido da identificação do jogo.".into());
    }
    args.get(index + 1)
        .filter(|arg| !arg.is_empty())
        .map(|arg| Some(arg.as_str()))
        .ok_or("Identificação do jogo ausente.".into())
}
pub fn run(services: &DesktopServices, home: &Path, args: &[String]) -> Result<bool, String> {
    if args.len() == 2 && args[1] == MONITOR_ARG {
        let initial = serde_json::from_reader::<_, LibraryGame>(std::io::stdin().lock())
            .map_err(|e| e.to_string())
            .and_then(|game| services.start_game(home, &game));
        write_report(initial.clone());
        if let Ok(Some(status)) = initial {
            write_report(wait_for_session(services, home, status).map(Some));
        }
        return Ok(true);
    }
    let Some(id) = requested(args)? else {
        return Ok(false);
    };
    let games = services.library()?;
    let selected: Vec<&LibraryGame> = games
        .iter()
        .filter(|game| {
            if let Some(external) = id.strip_prefix("external:") {
                game.external_id.as_deref() == Some(external)
            } else {
                game.id() == id
            }
        })
        .collect();
    if selected.len() != 1 {
        return Err(
            "Jogo não encontrado de forma única na biblioteca. Atualize o atalho pelo PeliGames."
                .into(),
        );
    }
    let Some(status) = services.start_game(home, selected[0])? else {
        return Ok(true);
    };
    let finished = wait_for_session(services, home, status)?;
    match finished.error {
        Some(error) => Err(error),
        None => Ok(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_arguments_are_not_interpreted_as_shell_commands() {
        let args = vec![
            "peligames".into(),
            "--launch-game".into(),
            "external:Steam:native:42".into(),
        ];
        assert_eq!(requested(&args).unwrap(), Some("external:Steam:native:42"));
        assert!(requested(&args[..2]).is_err());
        assert!(
            requested(&[
                "peligames".into(),
                "--launch-game".into(),
                "game".into(),
                "extra".into()
            ])
            .is_err()
        );
        assert_eq!(requested(&["peligames".into()]).unwrap(), None);
    }
}
