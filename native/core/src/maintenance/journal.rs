//! Shared durable reset engine extracted from the existing maintenance implementation.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Phase {
    Prepared,
    Ready,
    Checking,
    Recovery,
    Restoring,
    Restored,
    Committed,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub original: PathBuf,
    pub backup: PathBuf,
    pub discarded: PathBuf,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Journal {
    pub id: String,
    pub phase: Phase,
    pub entries: Vec<Entry>,
    pub error: Option<String>,
    #[serde(default)]
    pub preserve_accounts: bool,
    #[serde(default)]
    pub preserve_games: bool,
    #[serde(default)]
    pub preserve_mangohud: bool,
    #[serde(default)]
    pub finish_on_close: bool,
}

pub fn validate_ancestors(path: &Path) -> Result<(), String> {
    for parent in path.parent().into_iter().flat_map(|p| p.ancestors()) {
        if fs::symlink_metadata(parent).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!(
                "A limpeza recusou um diretório intermediário que é link: {}",
                parent.display()
            ));
        }
    }
    Ok(())
}
pub fn disk_lock(dir: &Path) -> Result<Option<fs::File>, String> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::OpenOptionsExt;
    if !exists(dir) {
        return Ok(None);
    }
    validate_ancestors(&dir.join("lock"))?;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(dir.join("lock"))
        .map_err(|e| e.to_string())?;
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(Some(file))
}

pub fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

pub fn sync_parent(path: &Path) -> Result<(), String> {
    fs::File::open(path.parent().ok_or("Caminho sem diretório pai.")?)
        .and_then(|file| file.sync_all())
        .map_err(|e| e.to_string())
}

pub fn sibling(path: &Path, id: &str, kind: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".peligames-{kind}-{id}"));
    path.with_file_name(name)
}

pub fn save(dir: &Path, journal: &Journal) -> Result<(), String> {
    use std::os::unix::fs::OpenOptionsExt;
    validate_ancestors(&dir.join("reset.json"))?;
    let temporary = dir.join(format!("journal-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)
        .map_err(|e| e.to_string())?;
    file.write_all(&serde_json::to_vec(journal).map_err(|e| e.to_string())?)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    fs::rename(&temporary, dir.join("reset.json")).map_err(|e| e.to_string())?;
    sync_parent(&dir.join("reset.json"))
}

pub fn new_journal(paths: &[String]) -> Journal {
    let id = uuid::Uuid::new_v4().to_string();
    Journal {
        entries: paths
            .iter()
            .map(|p| {
                let original = PathBuf::from(p);
                Entry {
                    backup: sibling(&original, &id, "reset"),
                    discarded: sibling(&original, &id, "replaced"),
                    original,
                }
            })
            .collect(),
        id,
        preserve_accounts: false,
        preserve_games: false,
        preserve_mangohud: false,
        finish_on_close: false,
        phase: Phase::Prepared,
        error: None,
    }
}

pub fn rename(from: &Path, to: &Path) -> Result<(), String> {
    validate_ancestors(from)?;
    if exists(to) {
        return Err(format!("O destino já existe: {}", to.display()));
    }
    fs::rename(from, to)
        .map_err(|e| format!("Não foi possível renomear {}: {e}", from.display()))?;
    sync_parent(to)
}
// Copy only session stores after every owning process has exited. Backups remain
// untouched for recovery. No keyring secret is exported into the reset journal.

pub fn session_paths(root: &Path) -> Vec<PathBuf> {
    match root.file_name().and_then(|n| n.to_str()) {
        Some("PeliGames" | "peligames") => [
            "webview/nexus-browser",
            "nexus-browser",
            "webview/databases",
            "webview/IndexedDB",
            "webview/storage",
            "webview/cookies.sqlite",
            "webview/cookies.sqlite-wal",
            "webview/cookies.sqlite-shm",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect(),
        Some("com.pelicano.peligames" | "com.pelicano.dlssnr-installer") => [
            "databases",
            "IndexedDB",
            "storage",
            "cookies.sqlite",
            "cookies.sqlite-wal",
            "cookies.sqlite-shm",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect(),
        _ => Vec::new(),
    }
}

pub fn copy_session(from: &Path, to: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    validate_ancestors(from)?;
    validate_ancestors(to)?;
    let meta = fs::symlink_metadata(from).map_err(|e| e.to_string())?;
    if meta.file_type().is_symlink() || !(meta.is_file() || meta.is_dir()) {
        return Err("Sessão contém um arquivo não regular; cópia antiga preservada.".into());
    }
    if meta.is_dir() {
        fs::create_dir(to).map_err(|e| e.to_string())?;
        fs::set_permissions(to, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        for child in fs::read_dir(from).map_err(|e| e.to_string())? {
            let child = child.map_err(|e| e.to_string())?;
            copy_session(&child.path(), &to.join(child.file_name()))?;
        }
        fs::File::open(to)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
    } else {
        use std::os::unix::fs::OpenOptionsExt;
        let mut input = fs::File::open(from).map_err(|e| e.to_string())?;
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(to)
            .map_err(|e| e.to_string())?;
        std::io::copy(&mut input, &mut output)
            .and_then(|_| output.sync_all())
            .map_err(|e| e.to_string())?;
    }
    sync_parent(to)
}

pub fn preserve_sessions(journal: &Journal) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    for entry in &journal.entries {
        let mut preserved = if journal.preserve_accounts {
            session_paths(&entry.original)
        } else {
            vec![]
        };
        if journal.preserve_games
            && entry
                .original
                .file_name()
                .is_some_and(|n| n == "PeliGames" || n == "peligames")
        {
            // Prefer the organized index, accepting backups made by older versions.
            if let Some(relative) = [
                "library/installed-destinations.json",
                "installed-destinations.json",
            ]
            .into_iter()
            .find(|relative| exists(&entry.backup.join(relative)))
            {
                preserved.push(relative.into());
            }
            if exists(&entry.backup.join("library/native-library.json")) {
                preserved.push("library/native-library.json".into());
            }
            if exists(&entry.backup.join("library/installations")) {
                preserved.push("library/installations".into());
            }
        }
        if journal.preserve_mangohud
            && entry
                .original
                .file_name()
                .is_some_and(|name| name == "PeliGames" || name == "peligames")
        {
            // Keep only user profiles, never downloaded libraries or generated per-game configs.
            for filename in ["profile.json", "custom-presets.json", "MangoHud.conf"] {
                if let Some(relative) = [
                    format!("components/MangoHUD/{filename}"),
                    format!("MangoHUD/{filename}"),
                ]
                .into_iter()
                .find(|relative| exists(&entry.backup.join(relative)))
                {
                    let meta = fs::symlink_metadata(entry.backup.join(&relative))
                        .map_err(|e| e.to_string())?;
                    if !meta.is_file() || meta.file_type().is_symlink() {
                        return Err("Perfil MangoHUD inválido; a cópia anterior foi preservada para recuperação.".into());
                    }
                    preserved.push(relative.into());
                }
            }
        }
        for relative in preserved {
            let from = entry.backup.join(&relative);
            if !exists(&from) {
                continue;
            }
            validate_ancestors(&entry.original)?;
            if !exists(&entry.original) {
                fs::DirBuilder::new()
                    .mode(0o700)
                    .create(&entry.original)
                    .map_err(|e| e.to_string())?;
                sync_parent(&entry.original)?;
            }
            let to = if relative
                .file_name()
                .is_some_and(|name| name == "installed-destinations.json")
            {
                crate::paths::layout::join(&entry.original, "installed-destinations.json")
            } else if relative.starts_with("components/MangoHUD")
                || relative.starts_with("MangoHUD")
            {
                crate::paths::layout::join(&entry.original, "MangoHUD")
                    .join(relative.file_name().ok_or("Perfil MangoHUD inválido.")?)
            } else {
                entry.original.join(relative)
            };
            validate_ancestors(&to)?;
            if let Some(parent) = to.parent() {
                fs::DirBuilder::new()
                    .recursive(true)
                    .mode(0o700)
                    .create(parent)
                    .map_err(|e| e.to_string())?;
            }
            copy_session(&from, &to)?;
        }
    }
    Ok(())
}

pub fn stage(dir: &Path, journal: &mut Journal) -> Result<(), String> {
    for entry in &journal.entries {
        rename(&entry.original, &entry.backup)?;
    }
    if journal.preserve_accounts || journal.preserve_games || journal.preserve_mangohud {
        preserve_sessions(journal)?;
    }
    journal.phase = Phase::Ready;
    save(dir, journal)
}

pub fn restore(dir: &Path, journal: &mut Journal) -> Result<(), String> {
    journal.phase = Phase::Restoring;
    save(dir, journal)?;
    for entry in &journal.entries {
        if exists(&entry.backup) {
            if exists(&entry.original) {
                rename(&entry.original, &entry.discarded)?;
            }
            rename(&entry.backup, &entry.original)?;
        } else if !exists(&entry.original) {
            return Err(format!(
                "Cópia indisponível para recuperar {}",
                entry.original.display()
            ));
        }
    }
    journal.phase = Phase::Restored;
    journal.error = None;
    save(dir, journal)
}

pub fn delete(path: &Path) -> Result<(), String> {
    validate_ancestors(path)?;
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    }
    .map_err(|e| format!("Não foi possível remover {}: {e}", path.display()))?;
    if exists(path) {
        return Err(format!("A cópia ainda existe: {}", path.display()));
    }
    sync_parent(path)
}

pub fn collect(dir: &Path, journal: &Journal) -> Result<(), String> {
    if journal.phase != Phase::Committed {
        return Err("A inicialização ainda não foi validada.".into());
    }
    for entry in &journal.entries {
        delete(&entry.backup)?;
        delete(&entry.discarded)?;
    }
    fs::remove_file(dir.join("reset.json")).map_err(|e| e.to_string())?;
    sync_parent(&dir.join("reset.json"))
}

// A confirmed close operation is complete once staging and preservation succeeded.
// It does not need a GUI boot, and must not recreate a default profile.

pub fn finish_closed_reset(dir: &Path, journal: &mut Journal) -> Result<(), String> {
    if journal.phase == Phase::Ready {
        if journal.entries.iter().any(|entry| !exists(&entry.backup)) {
            return Err("A limpeza foi interrompida antes de preservar todos os arquivos.".into());
        }
        journal.phase = Phase::Committed;
        save(dir, journal)?;
    }
    collect(dir, journal)
}

pub fn validate_installation_paths(paths: &[String]) -> Result<(), String> {
    for target in paths {
        let path = Path::new(target);
        if !path.is_absolute()
            || path.parent().is_none()
            || path
                .components()
                .any(|part| matches!(part, std::path::Component::ParentDir))
        {
            return Err("Destino de desinstalação inválido.".into());
        }
        validate_ancestors(path)?;
    }
    Ok(())
}

pub fn remove_installation_paths(paths: &[String]) -> Result<(), String> {
    validate_installation_paths(paths)?;
    for target in paths {
        delete(Path::new(target))?;
    }
    Ok(())
}

pub fn complete_helper_operation(
    dir: &Path,
    journal: &mut Journal,
    mode: &str,
    uninstall_paths: &[String],
) -> Result<bool, String> {
    let closing = matches!(mode, "reset-close" | "uninstall-close");
    if (!matches!(
        mode,
        "reset" | "restore" | "reset-close" | "uninstall-close"
    )) || (mode != "uninstall-close" && !uninstall_paths.is_empty())
        || (closing && !journal.finish_on_close)
    {
        return Err("Operação de manutenção inválida.".into());
    }
    if mode == "uninstall-close" {
        validate_installation_paths(uninstall_paths)?;
    }
    let result = match (mode, &journal.phase) {
        ("reset" | "reset-close" | "uninstall-close", Phase::Prepared) => stage(dir, journal),
        ("restore", Phase::Restoring) => restore(dir, journal),
        _ => Err("Operação de recuperação inválida.".into()),
    }
    .and_then(|_| {
        if closing {
            finish_closed_reset(dir, journal)
        } else {
            Ok(())
        }
    });
    if let Err(error) = result {
        // A partially collected transaction cannot be rolled back.
        if journal.phase != Phase::Committed {
            journal.phase = Phase::Recovery;
        }
        journal.error = Some(error.clone());
        save(dir, journal)?;
        return if closing { Err(error) } else { Ok(true) };
    }
    if mode == "uninstall-close" {
        remove_installation_paths(uninstall_paths)?;
    }
    Ok(!closing)
}

pub fn mark_startup(
    dir: &Path,
    journal: &mut Journal,
    owns_launcher: bool,
) -> Result<bool, String> {
    if !owns_launcher {
        return Ok(false);
    }
    match journal.phase {
        Phase::Ready | Phase::Restored => {
            journal.phase = Phase::Checking;
            save(dir, journal)?;
            return Ok(true);
        }
        Phase::Prepared | Phase::Checking | Phase::Restoring => {
            journal.phase = Phase::Recovery;
            journal.error = Some("A redefinição ou a inicialização anterior foi interrompida. Os arquivos antigos foram preservados.".into());
            save(dir, journal)?;
        }
        _ => {}
    }
    Ok(false)
}
