//! Process identity and scoped signalling. Never uses pkill or process groups.
use std::{collections::HashMap, fs, os::unix::fs::MetadataExt, path::Path};

fn stat(path: &Path) -> Option<(u8, i32, u64)> {
    let text = fs::read_to_string(path.join("stat")).ok()?;
    let (_, fields) = text.rsplit_once(')')?;
    let fields: Vec<_> = fields.split_whitespace().collect();
    Some((
        fields.first()?.as_bytes().first().copied()?,
        fields.get(1)?.parse().ok()?,
        fields.get(19)?.parse().ok()?,
    ))
}

fn scope(path: &Path) -> Option<bool> {
    match fs::read_to_string(path.join("root/.flatpak-info")) {
        Ok(info) => info
            .lines()
            .any(|line| line.trim() == "name=com.valvesoftware.Steam")
            .then_some(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            match fs::read(path.join("environ")) {
                Ok(env) => Some(
                    env.split(|b| *b == 0)
                        .any(|v| v == b"FLATPAK_ID=com.valvesoftware.Steam"),
                ),
                Err(_) => None,
            }
        }
        Err(_) => match fs::read(path.join("environ")) {
            Ok(env) => Some(
                env.split(|b| *b == 0)
                    .any(|v| v == b"FLATPAK_ID=com.valvesoftware.Steam"),
            ),
            Err(_) => None,
        },
    }
}

pub(crate) fn clients(proc: &Path, flatpak: bool) -> Result<Vec<i32>, String> {
    let mut result = Vec::new();
    for entry in fs::read_dir(proc).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
            .filter(|p| *p > 0)
        else {
            continue;
        };
        if !entry
            .metadata()
            .is_ok_and(|m| m.uid() == unsafe { libc::getuid() })
        {
            continue;
        }
        let args = fs::read(path.join("cmdline")).unwrap_or_default();
        // These are IPC requesters, not the client whose config is being edited.
        if args.split(|b| *b == 0).any(|arg| arg == b"-shutdown") {
            continue;
        }
        let executable = fs::read_link(path.join("exe")).unwrap_or_default();
        if !executable.file_name().is_some_and(|v| v == "steam")
            && !args
                .split(|b| *b == 0)
                .take(2)
                .filter_map(|arg| std::str::from_utf8(arg).ok())
                .any(|arg| Path::new(arg).file_name().is_some_and(|v| v == "steam"))
        {
            continue;
        }
        let Some((state, _, _)) = stat(&path) else {
            if path.exists() {
                return Err("Não foi possível verificar a identidade do processo da Steam. As configurações foram preservadas.".into());
            }
            continue;
        };
        if matches!(state, b'Z' | b'X') {
            continue;
        }
        let scope = scope(&path);
        if scope.is_none_or(|value| value == flatpak) {
            result.push(pid);
        }
    }
    Ok(result)
}

fn game_id(env: &[u8]) -> bool {
    env.split(|b| *b == 0).any(|entry| {
        [b"SteamAppId=".as_slice(), b"SteamGameId=".as_slice()]
            .iter()
            .any(|key| {
                entry
                    .strip_prefix(*key)
                    .and_then(|v| std::str::from_utf8(v).ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .is_some_and(|v| v != 0)
            })
    })
}

pub(super) fn games_running(
    proc: &Path,
    flatpak: bool,
    client_pids: &[i32],
) -> Result<bool, String> {
    let mut unreadable = Vec::new();
    let mut parents = HashMap::new();
    for entry in fs::read_dir(proc).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        if !entry
            .metadata()
            .is_ok_and(|m| m.uid() == unsafe { libc::getuid() })
        {
            continue;
        }
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<i32>().ok())
        else {
            continue;
        };
        let Some((state, parent, _)) = stat(&path) else {
            continue;
        };
        if matches!(state, b'Z' | b'X') {
            continue;
        }
        parents.insert(pid, parent);
        if scope(&path).is_some_and(|value| value != flatpak) {
            continue;
        }
        let executable = fs::read_link(path.join("exe")).unwrap_or_default();
        let comm = fs::read_to_string(path.join("comm")).unwrap_or_default();
        // Sandboxed web helpers can deny exe/environ reads. Their kernel name
        // remains readable; they are not games and must not stall every restart.
        let internal = |name: &str| {
            matches!(
                name,
                "steam"
                    | "steamwebhelper"
                    | "gameoverlayui"
                    | "steam-runtime-launcher-service"
                    | "steam-runtime-supervisor"
                    | "steam-runtime-l"
                    | "steam-runtime-s"
            )
        };
        if executable
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(internal)
            || internal(comm.trim())
        {
            continue;
        }
        match fs::read(path.join("environ")) {
            Ok(env) if game_id(&env) => return Ok(true),
            Err(_) if path.exists() => unreadable.push(pid),
            _ => {}
        }
    }
    for mut pid in unreadable {
        for _ in 0..128 {
            if client_pids.contains(&pid) {
                return Err("Não foi possível confirmar se há um jogo da Steam em execução. Feche os jogos antes de tentar novamente.".into());
            }
            match parents.get(&pid) {
                Some(parent) if *parent != pid => pid = *parent,
                _ => break,
            }
        }
    }
    Ok(false)
}
