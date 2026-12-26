//! Track Wine maintenance tools by prefix and executable, independently of the details view.
use std::{
    collections::HashSet,
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{LazyLock, Mutex, mpsc},
    time::{Duration, Instant},
};

static ACTIVE: LazyLock<Mutex<HashSet<(PathBuf, &'static str)>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));
const TOOL_ENV: &str = "PELIGAMES_WINE_TOOL";

struct Reservation((PathBuf, &'static str));

impl Drop for Reservation {
    fn drop(&mut self) {
        if let Ok(mut active) = ACTIVE.lock() {
            active.remove(&self.0);
        }
    }
}

pub(crate) fn launch(mut command: Command, prefix: &Path, action: &str) -> Result<(), String> {
    let executable = match action {
        "winecfg" => "winecfg.exe",
        "regedit" => "regedit.exe",
        "explorer" => "explorer.exe",
        "uninstaller" => "uninstaller.exe",
        "winetricks-gui" => "winetricks",
        _ => return Err("Ferramenta Wine inválida.".into()),
    };
    // Proton may expose a compatdata root to the wrapper and its pfx to Wine.
    let prefix = wine_prefix(prefix);
    let key = (prefix.clone(), executable);
    {
        let mut active = ACTIVE.lock().map_err(|error| error.to_string())?;
        if !active.insert(key.clone()) {
            return Ok(());
        }
    }
    let reservation = Reservation(key);
    if tool_is_running(&prefix, executable) {
        return Ok(());
    }
    let child = command
        .env(TOOL_ENV, executable)
        .spawn()
        .map_err(|error| format!("Não foi possível abrir {action}: {error}"))?;
    let (ready, result) = mpsc::channel();
    std::thread::spawn(move || monitor(child, reservation, ready));
    result
        .recv()
        .map_err(|_| "O monitor da ferramenta Wine foi encerrado.".to_owned())?
}

fn monitor(mut child: Child, reservation: Reservation, ready: mpsc::Sender<Result<(), String>>) {
    let started = Instant::now();
    let mut ready = Some(ready);
    let mut exited_at = None;
    let mut last_seen = None;
    let (prefix, executable) = &reservation.0;

    loop {
        let running = tool_is_running(prefix, executable);
        if running {
            last_seen = Some(Instant::now());
            if let Some(sender) = ready.take() {
                let _ = sender.send(Ok(()));
            }
        }
        if exited_at.is_none() {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if !status.success() {
                        if let Some(sender) = ready.take() {
                            let _ = sender
                                .send(Err(format!("A ferramenta Wine encerrou com {status}.")));
                        }
                    }
                    exited_at = Some(Instant::now());
                }
                Ok(None) => {}
                Err(error) => {
                    if let Some(sender) = ready.take() {
                        let _ = sender.send(Err(error.to_string()));
                    }
                    break;
                }
            }
        }
        if !running && last_seen.is_some_and(|at| at.elapsed() >= Duration::from_millis(750)) {
            // The wrapper can outlive the tool while other processes use the prefix.
            drop(reservation);
            let _ = child.wait();
            return;
        }
        if !running && exited_at.is_some_and(|at| at.elapsed() >= Duration::from_millis(750)) {
            if let Some(sender) = ready.take() {
                let _ = sender.send(Err(
                    "A ferramenta Wine encerrou antes de ser detectada.".into()
                ));
            }
            break;
        }
        if started.elapsed() >= Duration::from_secs(30) {
            if let Some(sender) = ready.take() {
                let _ = sender.send(Err(
                    "A ferramenta Wine demorou mais que o esperado para abrir.".into(),
                ));
            }
        }
        std::thread::sleep(if ready.is_some() {
            Duration::from_millis(125)
        } else {
            Duration::from_millis(750)
        });
    }
}

fn wine_prefix(path: &Path) -> PathBuf {
    let nested = path.join("pfx");
    let path = if nested.is_dir() { &nested } else { path };
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn tool_is_running(prefix: &Path, executable: &str) -> bool {
    use std::os::unix::ffi::OsStrExt;

    let Ok(processes) = fs::read_dir("/proc") else {
        return false;
    };
    let marker = format!("{TOOL_ENV}={executable}");
    processes.flatten().any(|process| {
        let dir = process.path();
        let comm = fs::read_to_string(dir.join("comm")).unwrap_or_default();
        let name = comm.trim();
        let matches_tool = name.eq_ignore_ascii_case(executable)
            || (name.starts_with("wine") && command_is_tool(&dir, executable));
        if !matches_tool {
            return false;
        }
        let env = fs::read(dir.join("environ")).unwrap_or_default();
        let vars = || env.split(|byte| *byte == 0);
        // Wine keeps a background explorer even when no file window was requested.
        if executable == "explorer.exe" && !vars().any(|value| value == marker.as_bytes()) {
            return false;
        }
        vars()
            .filter_map(|value| value.strip_prefix(b"WINEPREFIX="))
            .any(|raw| wine_prefix(Path::new(OsStr::from_bytes(raw))) == prefix)
    })
}

fn command_is_tool(process: &Path, executable: &str) -> bool {
    let args = fs::read(process.join("cmdline")).unwrap_or_default();
    let first = args.split(|byte| *byte == 0).next().unwrap_or_default();
    let name = first.rsplit(|byte| matches!(*byte, b'/' | b'\\')).next();
    name.is_some_and(|name| name.eq_ignore_ascii_case(executable.as_bytes()))
}
