//! Processes of one Wine prefix: who uses it, who may use it and how a program of ours ends in it.
//! Only processes of this prefix, or started by ours, are ever signalled.
use std::{
    collections::BTreeSet,
    fs::{self, File},
    os::{fd::AsRawFd, unix::process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, ExitStatus},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

/// Wine's own programs, which stay for a moment after the last Windows program ends.
const WINE_SERVICES: [&str; 7] = [
    "explorer.exe",
    "services.exe",
    "winedevice.exe",
    "rpcss.exe",
    "wineboot.exe",
    "conhost.exe",
    "plugplay.exe",
];
const STEP: Duration = Duration::from_millis(100);
/// How long the Wine services of an earlier program may take to leave the prefix.
const SERVICES_LIMIT: Duration = Duration::from_secs(10);

#[derive(Clone)]
pub(crate) struct Process {
    pub pid: i32,
    parent: i32,
    group: i32,
    birth: u64,
    prefix: bool,
    /// The program this session was started for.
    pub executable: bool,
    /// A Windows program other than Wine's own services.
    pub application: bool,
}

struct Stat {
    parent: i32,
    group: i32,
    birth: u64,
}

/// Nothing for a process that ended, zombies included.
fn stat(directory: &Path) -> Option<Stat> {
    let text = fs::read_to_string(directory.join("stat")).ok()?;
    let fields: Vec<_> = text.rsplit_once(") ")?.1.split_whitespace().collect();
    if fields.len() < 20 || fields[0] == "Z" {
        return None;
    }
    Some(Stat {
        parent: fields[1].parse().ok()?,
        group: fields[2].parse().ok()?,
        birth: fields[19].parse().ok()?,
    })
}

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
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_str()?.parse::<i32>().ok()?;
            let directory = entry.path();
            let stat = stat(&directory)?;
            let env = fs::read(directory.join("environ")).unwrap_or_default();
            let cmdline = fs::read(directory.join("cmdline")).unwrap_or_default();
            let first =
                String::from_utf8_lossy(cmdline.split(|b| *b == 0).next().unwrap_or_default());
            let program = first.rsplit(['/', '\\']).next().unwrap_or_default();
            let comm = fs::read_to_string(directory.join("comm")).unwrap_or_default();
            let lower = program.to_ascii_lowercase();
            Some(Process {
                pid,
                parent: stat.parent,
                group: stat.group,
                birth: stat.birth,
                prefix: env.split(|b| *b == 0).any(|s| s == prefix_env.as_bytes()),
                executable: program.eq_ignore_ascii_case(&name)
                    || comm.trim().eq_ignore_ascii_case(&name),
                application: lower.ends_with(".exe") && !WINE_SERVICES.contains(&lower.as_str()),
            })
        })
        .collect()
}

pub fn prefix_in_use(prefix: &Path) -> bool {
    processes(prefix, Path::new(""))
        .iter()
        .any(|process| process.prefix)
}

/// Held while a session uses the prefix, by the launcher or by Pelinstall.
pub struct PrefixLease(File);

impl Drop for PrefixLease {
    fn drop(&mut self) {
        // Closing the file is not enough: a program being started by another thread holds a
        // copy of the descriptor for an instant, and the lock would outlive this session.
        // SAFETY: the descriptor belongs to the file, alive for the whole call.
        unsafe { libc::flock(self.0.as_raw_fd(), libc::LOCK_UN) };
    }
}

pub fn lock_prefix(prefix: &Path) -> Result<PrefixLease, String> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(prefix.join(".peligames-session.lock"))
        .map_err(|e| e.to_string())?;
    // SAFETY: the descriptor belongs to `file`, alive for the whole call.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return Err("Outra sessão do PeliGames ou Pelinstall já usa este prefixo.".into());
    }
    Ok(PrefixLease(file))
}

/// Refuses a prefix with a program running; Wine services alone get `limit` to leave.
pub(crate) fn wait_until_free(
    prefix: &Path,
    executable: &Path,
    limit: Duration,
) -> Result<(), String> {
    let deadline = Instant::now() + limit;
    loop {
        let current = processes(prefix, executable);
        let mut owners = current.iter().filter(|process| process.prefix).peekable();
        if owners.peek().is_none() {
            return Ok(());
        }
        if owners.any(|process| process.application || process.executable)
            || Instant::now() >= deadline
        {
            return Err(
                "Já existe um processo usando este prefixo. Feche-o antes de iniciar pelo launcher."
                    .into(),
            );
        }
        std::thread::sleep(STEP);
    }
}

/// Follows a program started in its own process group and everything it leaves in the prefix.
pub(crate) struct Tracker {
    root: i32,
    prefix: PathBuf,
    executable: PathBuf,
    known: BTreeSet<(i32, u64)>,
}

impl Tracker {
    pub fn new(root: i32, prefix: &Path, executable: &Path) -> Self {
        Self {
            root,
            prefix: prefix.to_path_buf(),
            executable: executable.to_path_buf(),
            known: BTreeSet::new(),
        }
    }

    /// Those still alive. `running` says whether the program itself has not ended, as its
    /// group number may be reused afterwards.
    pub fn owned(&mut self, running: bool) -> Vec<Process> {
        let mut all = processes(&self.prefix, &self.executable);
        // Repeated to discover descendants, including those reparented after detection.
        loop {
            let before = self.known.len();
            for process in &all {
                let key = (process.pid, process.birth);
                if process.prefix
                    || (running && process.group == self.root)
                    || all.iter().any(|parent| {
                        parent.pid == process.parent
                            && self.known.contains(&(parent.pid, parent.birth))
                    })
                {
                    self.known.insert(key);
                }
            }
            if self.known.len() == before {
                break;
            }
        }
        all.retain(|process| self.known.contains(&(process.pid, process.birth)));
        all
    }

    pub fn kill(&self, owned: &[Process]) -> Result<(), String> {
        if owned.iter().any(|process| process.group == self.root) {
            // SAFETY: the group was created for this program and still has one of its processes.
            unsafe { libc::kill(-self.root, libc::SIGKILL) };
        }
        let mut result = Ok(());
        for process in owned {
            // Reads the birth time again before signalling, as the PID may have been reused.
            let directory = PathBuf::from(format!("/proc/{}", process.pid));
            if stat(&directory).is_none_or(|now| now.birth != process.birth) {
                continue;
            }
            // SAFETY: the process was just confirmed as one of this session.
            if unsafe { libc::kill(process.pid, libc::SIGKILL) } != 0 {
                let error = std::io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    result = Err(format!(
                        "Falha ao encerrar processo {}: {error}",
                        process.pid
                    ));
                }
            }
        }
        result
    }
}

pub(crate) enum Ended {
    Cancelled,
    Exited(ExitStatus),
}

/// Runs `command` as the only session of the prefix. Cancelling also ends what it left there.
/// `whole_prefix` waits for the programs it opened, not only for itself.
pub(crate) fn run(
    mut command: Command,
    prefix: &Path,
    executable: &Path,
    whole_prefix: bool,
    cancel: &AtomicBool,
) -> Result<Ended, String> {
    let _lease = lock_prefix(prefix)?;
    wait_until_free(prefix, executable, SERVICES_LIMIT)?;
    let mut child = command
        .process_group(0)
        .spawn()
        .map_err(|e| format!("Falha ao iniciar: {e}"))?;
    let mut tracker = Tracker::new(child.id() as i32, prefix, executable);
    let mut exit = None;
    let mut empty_scans = 0;
    loop {
        let cancelled = cancel.load(Ordering::Acquire);
        // Before the scan, which then sees everything the program left behind.
        if exit.is_none() {
            exit = child.try_wait().map_err(|e| e.to_string())?;
        }
        let owned = tracker.owned(exit.is_none());
        if cancelled {
            tracker.kill(&owned)?;
        }
        // A process replacing itself has no readable environment for an instant.
        empty_scans = if owned.is_empty() { empty_scans + 1 } else { 0 };
        if let Some(status) = exit
            && (empty_scans > 1 || (!whole_prefix && !cancelled))
        {
            return Ok(if cancelled {
                Ended::Cancelled
            } else {
                Ended::Exited(status)
            });
        }
        std::thread::sleep(STEP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(prefix: &Path, script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]).env("WINEPREFIX", prefix);
        command
    }

    #[test]
    fn cancelling_ends_every_process_left_in_the_prefix() {
        let prefix =
            std::env::temp_dir().join(format!("peligames-session-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&prefix).unwrap();
        let cancel = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let session = scope.spawn(|| {
                // Outside the program's group and reparented, as Wine's processes are.
                let script = "setsid sleep 60 & touch \"$WINEPREFIX/started\"; exit 0";
                run(
                    shell(&prefix, script),
                    &prefix,
                    Path::new("setup.exe"),
                    true,
                    &cancel,
                )
            });
            while !prefix.join("started").exists() && !session.is_finished() {
                std::thread::sleep(Duration::from_millis(10));
            }
            std::thread::sleep(Duration::from_millis(300));
            assert!(!session.is_finished());
            assert!(lock_prefix(&prefix).is_err());
            assert!(prefix_in_use(&prefix));
            cancel.store(true, Ordering::Release);
            assert!(matches!(session.join().unwrap(), Ok(Ended::Cancelled)));
        });
        assert!(!prefix_in_use(&prefix));
        assert!(lock_prefix(&prefix).is_ok());
        fs::remove_dir_all(prefix).unwrap();
    }

    #[test]
    fn an_ended_session_frees_the_prefix_even_with_a_copy_of_its_descriptor() {
        let prefix =
            std::env::temp_dir().join(format!("peligames-session-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&prefix).unwrap();
        let lease = lock_prefix(&prefix).unwrap();
        assert!(lock_prefix(&prefix).is_err());
        let copy = lease.0.try_clone().unwrap();
        drop(lease);
        assert!(lock_prefix(&prefix).is_ok());
        drop(copy);
        fs::remove_dir_all(prefix).unwrap();
    }

    #[test]
    fn a_program_ends_with_its_own_exit_status() {
        let prefix =
            std::env::temp_dir().join(format!("peligames-session-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&prefix).unwrap();
        let ended = run(
            shell(&prefix, "exit 3"),
            &prefix,
            Path::new("setup.exe"),
            true,
            &AtomicBool::new(false),
        );
        let Ok(Ended::Exited(status)) = ended else {
            panic!("the program was not cancelled");
        };
        assert_eq!(status.code(), Some(3));
        fs::remove_dir_all(prefix).unwrap();
    }
}
