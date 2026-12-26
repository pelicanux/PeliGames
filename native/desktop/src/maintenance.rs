//! Launcher logs and update preferences, plus recovery of interrupted legacy resets.
use crate::DesktopServices;
use peligames_core::{maintenance::journal as engine, paths};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};
struct LegacyReset {
    root: PathBuf,
    journal: PathBuf,
}
fn scope(root: &Path) -> Result<LegacyReset, String> {
    if !root.is_absolute()
        || root.file_name().is_none_or(|n| n != "PeliGames")
        || root
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("Diretório de manutenção inválido.".into());
    }
    engine::validate_ancestors(root)?;
    if fs::symlink_metadata(root).is_ok_and(|m| !m.is_dir() || m.file_type().is_symlink()) {
        return Err("A pasta do perfil não pode ser um link.".into());
    }
    let home = root
        .parent()
        .and_then(Path::parent)
        .ok_or("Perfil inválido.")?;
    let journal = home.join(".local/share/.peligames-maintenance-gpui");
    engine::validate_ancestors(&journal)?;
    Ok(LegacyReset {
        root: root.into(),
        journal,
    })
}
fn load(plan: &LegacyReset) -> Result<engine::Journal, String> {
    if scope(&plan.root)?.journal != plan.journal {
        return Err("Escopo de redefinição inválido.".into());
    }
    let path = plan.journal.join("reset.json");
    engine::validate_ancestors(&path)?;
    let metadata = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() || metadata.len() > 65536 {
        return Err("Registro de redefinição inválido.".into());
    }
    let journal: engine::Journal =
        serde_json::from_slice(&fs::read(&path).map_err(|e| e.to_string())?)
            .map_err(|_| "Registro de redefinição inválido.")?;
    if journal.id.len() != 36
        || !journal
            .id
            .chars()
            .all(|c| c.is_ascii_hexdigit() || c == '-')
    {
        return Err("Identificador de redefinição inválido.".into());
    }
    for entry in &journal.entries {
        if entry.original != plan.root
            || entry.backup != engine::sibling(&entry.original, &journal.id, "reset")
            || entry.discarded != engine::sibling(&entry.original, &journal.id, "replaced")
        {
            return Err("Caminhos de redefinição inválidos; cópia preservada.".into());
        }
    }
    if journal.entries.len() != 1 {
        return Err("Inventário de redefinição inválido.".into());
    }
    Ok(journal)
}
impl DesktopServices {
    pub fn launcher_log(&self) -> Result<String, String> {
        let _guard = LOG_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        let path = self.launcher_log_path();
        match fs::File::open(&path) {
            Ok(mut file) => {
                let start = file
                    .metadata()
                    .map_err(|e| e.to_string())?
                    .len()
                    .saturating_sub(256 * 1024);
                file.seek(SeekFrom::Start(start))
                    .map_err(|e| e.to_string())?;
                let mut bytes = Vec::new();
                file.take(256 * 1024)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                if start > 0 {
                    if let Some(pos) = bytes.iter().position(|b| *b == b'\n') {
                        bytes.drain(..=pos);
                    } else {
                        bytes.clear();
                    }
                }
                Ok(String::from_utf8_lossy(&bytes).into_owned())
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn launcher_log_path(&self) -> PathBuf {
        paths::layout::join(self.root(), "launcher.log")
    }
    pub fn log_launcher(&self, level: &str, message: &str) {
        append_launcher_log(self.root(), level, message);
    }
    pub fn log_result<T>(&self, operation: &str, result: &Result<T, String>) {
        match result {
            Ok(_) => self.log_launcher("INFO", &format!("{operation}: concluído")),
            Err(error) => self.log_launcher("ERROR", &format!("{operation}: {error}")),
        }
    }
    pub fn log_startup(&self) {
        let desktop =
            std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "não informado".into());
        let session =
            std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "não informada".into());
        let package_kind = if std::env::var_os("APPIMAGE").is_some() {
            "AppImage"
        } else {
            "nativo"
        };
        let message = format!(
            "PeliGames {} iniciado; sistema={}/{}; formato={package_kind}; interface={}; sessão={}; logs: até 2 MiB por arquivo, retenção por tamanho",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            desktop.chars().take(64).collect::<String>(),
            session.chars().take(32).collect::<String>(),
        );
        self.log_launcher("INFO", &message);
        let root = self.root().to_path_buf();
        std::thread::spawn(move || {
            for name in ["launcher.log", "launcher.previous.log"] {
                let path = paths::layout::join(&root, name);
                if path.exists() {
                    let _guard = LOG_LOCK.lock().unwrap_or_else(|error| error.into_inner());
                    let _ = peligames_core::bounded_logs::compact(&path);
                }
            }
            for directory in ["game-logs", "Logs", "MangoHUD"] {
                peligames_core::bounded_logs::sweep(&paths::layout::join(&root, directory));
            }
        });
    }
    pub fn experimental_updates(&self) -> bool {
        peligames_core::update_channel::read(self.root())
    }
    pub fn set_experimental_updates(&self, enabled: bool) -> Result<(), String> {
        let result = peligames_core::update_channel::write(self.root(), enabled);
        match &result {
            Ok(()) => self.log_launcher(
                "INFO",
                &format!(
                    "Canal de atualizações experimentais: {}",
                    if enabled { "ativado" } else { "desativado" }
                ),
            ),
            Err(error) => self.log_launcher(
                "ERROR",
                &format!("Falha ao alterar canal de atualizações experimentais: {error}"),
            ),
        }
        result
    }
}

static LOG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn launcher_log_timestamp() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    #[cfg(unix)]
    {
        let raw = now as libc::time_t;
        let mut time: libc::tm = unsafe { std::mem::zeroed() };
        if !unsafe { libc::localtime_r(&raw, &mut time) }.is_null() {
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                time.tm_year + 1900,
                time.tm_mon + 1,
                time.tm_mday,
                time.tm_hour,
                time.tm_min,
                time.tm_sec
            );
        }
    }
    now.to_string()
}

/// Appends one bounded, single-line timestamped event to `logs/launcher.log`.
pub fn append_launcher_log(root: &Path, level: &str, message: &str) {
    let _guard = LOG_LOCK.lock().unwrap_or_else(|error| error.into_inner());
    let path = paths::layout::join(root, "launcher.log");
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let timestamp = launcher_log_timestamp();
    let level = match level {
        "ERROR" => "ERROR",
        "WARN" => "WARN",
        _ => "INFO",
    };
    let sanitized: String = message
        .chars()
        .take(4096)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line = format!("[{timestamp}] [{level}] {sanitized}\n");
    for attempt in 0..5 {
        match peligames_core::bounded_logs::append(&path, line.as_bytes()) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && attempt < 4 => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(_) => break,
        }
    }
}
/// Recover interrupted transactions before any service recreates the profile.
pub fn recover_pending(root: &Path) -> Result<(), String> {
    let plan = scope(root)?;
    if !plan.journal.join("reset.json").exists() {
        return Ok(());
    }
    let _lock = engine::disk_lock(&plan.journal)?;
    if !plan.journal.join("reset.json").exists() {
        return Ok(());
    }
    let mut j = load(&plan)?;
    if j.phase == engine::Phase::Committed {
        return engine::collect(&plan.journal, &j);
    }
    engine::restore(&plan.journal, &mut j)?;
    // Keep the replaced tree for manual recovery; never erase files created after interruption.
    fs::remove_file(plan.journal.join("reset.json")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod interruption_tests {
    use super::*;
    #[test]
    fn interrupted_staging_restores_original_data_and_tampered_journal_is_refused() {
        let home =
            std::env::temp_dir().join(format!("peligames-reset-recovery-{}", std::process::id()));
        let root = home.join(".config/PeliGames");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("keep.txt"), "original").unwrap();
        let plan = scope(&root).unwrap();
        fs::create_dir_all(&plan.journal).unwrap();
        let mut journal = engine::new_journal(&[root.to_string_lossy().into_owned()]);
        engine::save(&plan.journal, &journal).unwrap();
        journal.entries[0].backup = home.join("unrelated");
        engine::save(&plan.journal, &journal).unwrap();
        assert!(load(&plan).is_err());
        assert!(root.join("keep.txt").exists());
        journal.entries[0].backup = engine::sibling(&root, &journal.id, "reset");
        engine::save(&plan.journal, &journal).unwrap();
        engine::stage(&plan.journal, &mut journal).unwrap();
        assert!(!root.exists());
        recover_pending(&root).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("keep.txt")).unwrap(),
            "original"
        );
        assert!(!plan.journal.join("reset.json").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn launcher_log_records_startup_and_operational_events() {
        let root = std::env::temp_dir().join(format!(
            "peligames-launcher-log-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let host = DesktopServices::open(root.clone()).unwrap();
        assert_eq!(host.launcher_log().unwrap(), "");

        host.log_startup();
        host.log_launcher("WARN", "linha com\nquebra\tcontrolada");
        host.log_result("Varredura de jogos", &Ok(()));
        host.log_result::<()>("Ação com falha", &Err("erro simulado".into()));

        let content = host.launcher_log().unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 4);
        assert!(lines[0].contains("[INFO] PeliGames "));
        assert!(lines[1].ends_with("[WARN] linha com quebra controlada"));
        assert!(lines[2].ends_with("[INFO] Varredura de jogos: concluído"));
        assert!(lines[3].ends_with("[ERROR] Ação com falha: erro simulado"));
        assert!(host.launcher_log_path().is_file());
        // Wait briefly for the background startup cleanup thread before removing temp dir.
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = fs::remove_dir_all(root);
    }
}
