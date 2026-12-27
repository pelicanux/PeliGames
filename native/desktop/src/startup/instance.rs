//! One launcher window per profile. Game shortcuts and execution monitors stay independent.
//!
//! The kernel releases the lock with the process, so a crash never leaves the profile taken; the
//! socket file it may leave behind is replaced by the next owner. Lock, socket and message are the
//! same ones used by earlier launchers, which share this profile.
use super::request::OpenRequest;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::{
            fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

const MESSAGE_LIMIT: u64 = 65536;
const CLAIM_TIMEOUT: Duration = Duration::from_secs(10);
const RESTART_PARENT: &str = "PELIGAMES_RESTART_PARENT_PID";

pub struct LauncherInstance {
    listener: UnixListener,
    socket: PathBuf,
    /// Tells this socket apart from one that another launcher created at the same address.
    created: (u64, u64),
    _lock: File,
}

/// Requests received by the owning launcher, starting with its own.
pub struct OpenRequests(mpsc::UnboundedReceiver<OpenRequest>);

impl OpenRequests {
    pub async fn next(&mut self) -> Option<OpenRequest> {
        self.0.recv().await
    }
    /// Whether requests arrived since the last call. Their contents need an open launcher.
    pub fn received(&mut self) -> bool {
        std::iter::from_fn(|| self.0.try_recv().ok()).count() > 0
    }
}

/// Returns `false` when no launcher is listening.
fn send_at(socket: &Path, request: &OpenRequest) -> Result<bool, String> {
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    let mut stream = match UnixStream::connect(socket) {
        Ok(stream) => stream,
        Err(error) if matches!(error.kind(), NotFound | ConnectionRefused) => return Ok(false),
        Err(error) => return Err(format!("Não foi possível contatar o launcher: {error}")),
    };
    let failed = |error: std::io::Error| format!("O launcher não respondeu: {error}");
    stream.set_read_timeout(Some(CLAIM_TIMEOUT)).map_err(failed)?;
    stream.set_write_timeout(Some(CLAIM_TIMEOUT)).map_err(failed)?;
    let payload = serde_json::to_vec(&request.to_entry()).map_err(|e| e.to_string())?;
    stream.write_all(&payload).map_err(failed)?;
    stream.shutdown(std::net::Shutdown::Write).map_err(failed)?;
    let mut response = Vec::new();
    stream.take(4096).read_to_end(&mut response).map_err(failed)?;
    serde_json::from_slice::<Result<(), String>>(&response)
        .map_err(|e| format!("Resposta inválida do launcher: {e}"))?
        .map(|()| true)
}

fn try_lock(root: &Path) -> Result<Option<File>, String> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(root.join("launcher.lock"))
        .map_err(|e| e.to_string())?;
    // SAFETY: the descriptor belongs to `lock`, which outlives the call.
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Ok(Some(lock));
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(libc::EWOULDBLOCK) {
        Ok(None)
    } else {
        Err(error.to_string())
    }
}

impl LauncherInstance {
    /// Becomes the launcher of this profile, or hands the request to the one already open and
    /// returns `None`. A launcher that is closing refuses requests, and this one takes its place.
    pub fn claim_at(root: &Path, request: &OpenRequest) -> Result<Option<Self>, String> {
        Self::claim_within(root, request, CLAIM_TIMEOUT)
    }

    fn claim_within(
        root: &Path,
        request: &OpenRequest,
        timeout: Duration,
    ) -> Result<Option<Self>, String> {
        let socket = root.join("launcher.sock");
        let deadline = Instant::now() + timeout;
        loop {
            // Atomic ownership also settles simultaneous launches from different buttons.
            if let Some(lock) = try_lock(root)? {
                return Self::listen(lock, socket).map(Some);
            }
            let refusal = match send_at(&socket, request) {
                Ok(true) => return Ok(None),
                Ok(false) => {
                    "O launcher existente ainda não está pronto para receber pedidos.".into()
                }
                Err(error) => error,
            };
            if Instant::now() >= deadline {
                return Err(refusal);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn listen(lock: File, socket: PathBuf) -> Result<Self, String> {
        match fs::symlink_metadata(&socket) {
            Ok(meta) if meta.file_type().is_socket() => {
                fs::remove_file(&socket).map_err(|e| e.to_string())?
            }
            Ok(_) => return Err("O endereço do launcher não é um socket regular.".into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
        let listener = UnixListener::bind(&socket).map_err(|e| e.to_string())?;
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
        let created = file_identity(&socket).map_err(|e| e.to_string())?;
        Ok(Self {
            listener,
            socket,
            created,
            _lock: lock,
        })
    }

    /// Keeps ownership for the rest of the process and queues requests, starting with `first`.
    pub fn serve(self, first: OpenRequest) -> Result<OpenRequests, String> {
        let (send, receive) = mpsc::unbounded_channel();
        let _ = send.send(first);
        std::thread::Builder::new()
            .name("peligames-instance".into())
            .spawn(move || {
                for stream in self.listener.incoming().flatten() {
                    answer(stream, &send);
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(OpenRequests(receive))
    }
}

impl Drop for LauncherInstance {
    /// The profile folder may have been replaced meanwhile, and the new one taken by another
    /// launcher. While the folder is the same, the lock keeps every other launcher out.
    fn drop(&mut self) {
        if file_identity(&self.socket).is_ok_and(|current| current == self.created) {
            let _ = fs::remove_file(&self.socket);
        }
    }
}

fn file_identity(path: &Path) -> std::io::Result<(u64, u64)> {
    fs::symlink_metadata(path).map(|meta| (meta.dev(), meta.ino()))
}

fn answer(mut stream: UnixStream, requests: &mpsc::UnboundedSender<OpenRequest>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let result = (|| {
        let mut bytes = Vec::new();
        (&mut stream)
            .take(MESSAGE_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MESSAGE_LIMIT {
            return Err("Pedido de abertura muito longo.".to_string());
        }
        let entry = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        requests
            .send(OpenRequest::from_entry(entry))
            .map_err(|_| "Janela do launcher indisponível.".into())
    })();
    if let Ok(response) = serde_json::to_vec(&result) {
        let _ = stream.write_all(&response);
    }
}

/// Another copy of this launcher, without the loader variables of a mounted AppImage.
pub(super) fn launcher_command() -> Result<Command, String> {
    let mut command = Command::new(crate::launch_request::shortcut_launcher()?);
    if std::env::var_os("APPDIR").is_some() {
        for key in ["LD_LIBRARY_PATH", "LD_PRELOAD", "APPDIR", "APPIMAGE"] {
            command.env_remove(key);
        }
    }
    command.stdin(Stdio::null());
    Ok(command)
}

/// Starts this launcher again with the same request. The new process waits for this one to end.
pub fn restart() -> Result<(), String> {
    launcher_command()?
        .args(std::env::args_os().skip(1))
        .env(RESTART_PARENT, std::process::id().to_string())
        .spawn()
        .map(drop)
        .map_err(|e| format!("Não foi possível abrir o PeliGames: {e}"))
}

/// A deliberate restart waits for the old process to release its ownership. Ordinary open
/// requests never use this path and always reuse the existing window.
pub(super) fn wait_for_restart_parent() -> Result<(), String> {
    let Some(value) = std::env::var_os(RESTART_PARENT) else {
        return Ok(());
    };
    // SAFETY: runs at the start of `main`, before any other thread exists.
    unsafe { std::env::remove_var(RESTART_PARENT) };
    let pid: i32 = value
        .to_str()
        .and_then(|value| value.parse().ok())
        .filter(|pid| *pid > 0 && *pid as u32 != std::process::id())
        .ok_or("PID de reinício inválido.")?;
    let deadline = Instant::now() + Duration::from_secs(20);
    // SAFETY: signal 0 only checks whether the process exists.
    while unsafe { libc::kill(pid, 0) } == 0
        || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    {
        if Instant::now() >= deadline {
            return Err("O launcher anterior não encerrou para concluir o reinício.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }
    fn game(id: &str) -> OpenRequest {
        OpenRequest::ShowGame(id.into())
    }
    fn claim(root: &Path, request: OpenRequest) -> Result<Option<LauncherInstance>, String> {
        LauncherInstance::claim_within(root, &request, Duration::from_millis(300))
    }

    #[test]
    fn second_launcher_hands_its_request_to_the_first() {
        let root = profile();
        let owner = claim(root.path(), OpenRequest::Focus).unwrap().unwrap();
        let mut requests = owner.serve(game("first")).unwrap();
        assert!(claim(root.path(), game("second")).unwrap().is_none());
        assert!(claim(root.path(), OpenRequest::Focus).unwrap().is_none());
        assert_eq!(requests.0.blocking_recv(), Some(game("first")));
        assert_eq!(requests.0.blocking_recv(), Some(game("second")));
        assert_eq!(requests.0.blocking_recv(), Some(OpenRequest::Focus));
    }

    #[test]
    fn leftovers_of_a_crash_do_not_block_the_next_launcher() {
        let root = profile();
        // Lock file and dead socket exactly as a killed process leaves them.
        fs::write(root.path().join("launcher.lock"), "").unwrap();
        drop(UnixListener::bind(root.path().join("launcher.sock")).unwrap());
        assert!(root.path().join("launcher.sock").exists());
        let owner = claim(root.path(), OpenRequest::Focus).unwrap().unwrap();
        drop(owner);
        assert!(claim(root.path(), OpenRequest::Focus).unwrap().is_some());
    }

    #[test]
    fn a_launcher_without_a_window_refuses_instead_of_losing_the_request() {
        let root = profile();
        let owner = claim(root.path(), OpenRequest::Focus).unwrap().unwrap();
        drop(owner.serve(OpenRequest::Focus).unwrap());
        let refused = claim(root.path(), game("lost")).err().unwrap();
        assert!(refused.contains("indisponível"), "{refused}");
    }

    #[test]
    fn a_closing_launcher_is_replaced_by_the_waiting_one() {
        let root = profile();
        let owner = claim(root.path(), OpenRequest::Focus).unwrap().unwrap();
        let path = root.path().to_path_buf();
        let waiting = std::thread::spawn(move || {
            LauncherInstance::claim_within(&path, &OpenRequest::Focus, Duration::from_secs(10))
        });
        std::thread::sleep(Duration::from_millis(150));
        // It never served: the pending connection is dropped together with the ownership.
        drop(owner);
        assert!(waiting.join().unwrap().unwrap().is_some());
    }

    #[test]
    fn leaving_a_replaced_profile_keeps_the_socket_of_its_new_owner() {
        let home = profile();
        let (root, aside) = (home.path().join("PeliGames"), home.path().join("replaced"));
        fs::create_dir(&root).unwrap();
        let previous = claim(&root, OpenRequest::Focus).unwrap().unwrap();
        fs::rename(&root, &aside).unwrap();
        fs::create_dir(&root).unwrap();
        let owner = claim(&root, OpenRequest::Focus).unwrap().unwrap();
        drop(previous);
        let mut requests = owner.serve(OpenRequest::Focus).unwrap();
        assert!(claim(&root, game("delivered")).unwrap().is_none());
        assert_eq!(requests.0.blocking_recv(), Some(OpenRequest::Focus));
        assert_eq!(requests.0.blocking_recv(), Some(game("delivered")));
    }

    #[test]
    fn foreign_files_at_the_socket_address_are_kept() {
        let root = profile();
        fs::write(root.path().join("launcher.sock"), "keep").unwrap();
        assert!(claim(root.path(), OpenRequest::Focus).is_err());
        assert_eq!(
            fs::read_to_string(root.path().join("launcher.sock")).unwrap(),
            "keep"
        );
    }

    #[test]
    fn malformed_and_oversized_messages_are_refused() {
        let root = profile();
        let owner = claim(root.path(), OpenRequest::Focus).unwrap().unwrap();
        let _requests = owner.serve(OpenRequest::Focus).unwrap();
        for payload in [b"not json".to_vec(), vec![b' '; MESSAGE_LIMIT as usize + 1]] {
            let mut stream = UnixStream::connect(root.path().join("launcher.sock")).unwrap();
            stream.write_all(&payload).unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();
            let mut response = Vec::new();
            stream.read_to_end(&mut response).unwrap();
            let answer: Result<(), String> = serde_json::from_slice(&response).unwrap();
            assert!(answer.is_err());
        }
    }
}
