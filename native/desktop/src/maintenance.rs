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
const RESET_INTERRUPTED: &str = "A redefinição ou a inicialização anterior foi interrompida. Os arquivos antigos foram preservados.";

/// What an interrupted profile reset left for this startup.
#[derive(Debug, PartialEq, Eq)]
pub enum Recovery {
    None,
    /// The previous files are back in place of the folder this process had opened.
    Restored,
    /// The reset itself finished; only its old copies could not be removed yet.
    CleanupFailed(String),
    /// Only the user can choose between the previous files and the new ones.
    Undecided(String),
}

/// Recover interrupted transactions before any service recreates the profile.
pub fn recover_pending(root: &Path) -> Result<Recovery, String> {
    if !reset_pending(root)? {
        return Ok(Recovery::None);
    }
    let plan = scope(root)?;
    let _lock = engine::disk_lock(&plan.journal)?;
    if !reset_pending(root)? {
        return Ok(Recovery::None);
    }
    let mut journal = load(&plan)?;
    match journal.phase {
        engine::Phase::Committed => Ok(match engine::collect(&plan.journal, &journal) {
            Ok(()) => Recovery::None,
            Err(error) => Recovery::CleanupFailed(error),
        }),
        // A new profile was in use, or restoring already failed once: undoing either silently
        // would replace files the user has seen.
        engine::Phase::Checking | engine::Phase::Recovery => {
            let error = journal.error.take().unwrap_or_else(|| RESET_INTERRUPTED.into());
            journal.phase = engine::Phase::Recovery;
            journal.error = Some(error.clone());
            engine::save(&plan.journal, &journal)?;
            Ok(Recovery::Undecided(error))
        }
        _ => Ok(match restore(&plan, journal) {
            Ok(()) => Recovery::Restored,
            Err(error) => Recovery::Undecided(error),
        }),
    }
}

/// Puts the previous files back because the user asked for them.
pub fn restore_previous(root: &Path) -> Result<(), String> {
    let plan = scope(root)?;
    let _lock = engine::disk_lock(&plan.journal)?;
    let journal = load(&plan)?;
    if journal.phase == engine::Phase::Committed {
        return Err("Recuperação indisponível nesta etapa.".into());
    }
    restore(&plan, journal)
}

/// The replaced files stay beside the profile for manual recovery; none are erased.
fn restore(plan: &LegacyReset, mut journal: engine::Journal) -> Result<(), String> {
    let result = set_recreated_aside(&journal)
        .and_then(|()| engine::restore(&plan.journal, &mut journal));
    if let Err(error) = result {
        journal.phase = engine::Phase::Recovery;
        journal.error = Some(error.clone());
        engine::save(&plan.journal, &journal)?;
        return Err(error);
    }
    fs::remove_file(plan.journal.join("reset.json")).map_err(|e| e.to_string())
}

/// A restoration interrupted between its two renames already moved the new files to their place.
/// Opening the launcher then recreated the folder, which would keep every later attempt out.
fn set_recreated_aside(journal: &engine::Journal) -> Result<(), String> {
    for entry in &journal.entries {
        let copies = [&entry.original, &entry.backup, &entry.discarded];
        if copies.into_iter().all(|path| engine::exists(path)) {
            let folder = entry.original.parent().ok_or("Perfil inválido.")?;
            move_dated(&entry.original, folder, "peligames-replaced")?;
        }
    }
    Ok(())
}

pub fn reset_pending(root: &Path) -> Result<bool, String> {
    Ok(engine::exists(&scope(root)?.journal.join("reset.json")))
}

fn existing_copies(journal: &engine::Journal) -> Vec<PathBuf> {
    let copies = journal
        .entries
        .iter()
        .flat_map(|entry| [&entry.backup, &entry.discarded]);
    copies.filter(|path| engine::exists(path)).cloned().collect()
}

/// Files that an interrupted reset keeps beside the profile.
pub fn reset_copies(root: &Path) -> Vec<PathBuf> {
    scope(root)
        .and_then(|plan| load(&plan))
        .map(|journal| existing_copies(&journal))
        .unwrap_or_default()
}

fn refuse_new_profile(journal: &engine::Journal) -> Result<(), String> {
    if !matches!(
        journal.phase,
        engine::Phase::Recovery | engine::Phase::Checking
    ) {
        return Err("Recuperação indisponível nesta etapa.".into());
    }
    if (journal.preserve_accounts || journal.preserve_games || journal.preserve_mangohud)
        && journal.phase == engine::Phase::Recovery
    {
        return Err("A preservação de contas, jogos ou perfis pode ter sido interrompida. Restaure os arquivos anteriores e tente redefinir novamente para manter os dados com segurança.".into());
    }
    // A partially completed rename must be recovered, not treated as a clean profile.
    if journal.entries.iter().any(|entry| !engine::exists(&entry.backup)) {
        return Err("A renomeação foi interrompida. Restaure os arquivos anteriores antes de tentar novamente.".into());
    }
    if journal.entries.iter().any(|entry| engine::exists(&entry.discarded)) {
        return Err("Uma restauração foi interrompida e a configuração nova já saiu do lugar; a pasta atual está vazia. Restaure os arquivos anteriores: as duas cópias continuam no disco.".into());
    }
    Ok(())
}

/// Why the new profile cannot be opened, or `None` when `keep_new_profile` accepts it.
pub fn new_profile_refusal(root: &Path) -> Option<String> {
    scope(root)
        .and_then(|plan| load(&plan))
        .and_then(|journal| refuse_new_profile(&journal))
        .err()
}

/// Opens with the new profile. The decision stays open until `confirm_new_profile`.
pub fn keep_new_profile(root: &Path) -> Result<(), String> {
    let plan = scope(root)?;
    let _lock = engine::disk_lock(&plan.journal)?;
    let mut journal = load(&plan)?;
    refuse_new_profile(&journal)?;
    journal.phase = engine::Phase::Checking;
    journal.error = None;
    engine::save(&plan.journal, &journal)
}

/// Ends the reset with a new profile that opened correctly. The previous files are the last copy
/// of the user's data, so they move into the profile instead of being erased. Returns their place.
pub fn confirm_new_profile(root: &Path) -> Result<Vec<PathBuf>, String> {
    let plan = scope(root)?;
    let _lock = engine::disk_lock(&plan.journal)?;
    let journal = load(&plan)?;
    if journal.phase != engine::Phase::Checking {
        return Err("Aguarde a validação da nova inicialização.".into());
    }
    // Prove the recreated profile is a real, writable directory on disk.
    if !fs::symlink_metadata(root).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink()) {
        return Err("A nova pasta de configuração não foi criada; cópia antiga preservada.".into());
    }
    let probe = root.join(format!(".reset-health-{}", journal.id));
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .and_then(|file| file.sync_all())
        .and_then(|()| fs::remove_file(&probe))
        .map_err(|e| e.to_string())?;
    // Without the journal, a copy left beside the profile by a crash here is still complete.
    let copies = existing_copies(&journal);
    fs::remove_file(plan.journal.join("reset.json")).map_err(|e| e.to_string())?;
    engine::sync_parent(&plan.journal.join("reset.json"))?;
    Ok(copies.into_iter().map(|copy| keep_inside(root, copy)).collect())
}

/// Moves an old copy into the profile, or leaves it where it is when that fails.
fn keep_inside(root: &Path, copy: PathBuf) -> PathBuf {
    move_dated(&copy, &root.join("migration-backup"), "reset-previous").unwrap_or(copy)
}

fn move_dated(from: &Path, folder: &Path, label: &str) -> Result<PathBuf, String> {
    engine::validate_ancestors(from)?;
    let target = paths::names::dated(folder, label, None)?;
    // Renaming onto the empty folder just reserved replaces it in one step.
    if let Err(error) = fs::rename(from, &target) {
        let _ = fs::remove_dir(&target);
        return Err(format!("Não foi possível renomear {}: {error}", from.display()));
    }
    let _ = engine::sync_parent(&target);
    Ok(target)
}

#[cfg(test)]
pub(crate) mod interruption_tests {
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
        assert_eq!(recover_pending(&root).unwrap(), Recovery::Restored);
        assert_eq!(recover_pending(&root).unwrap(), Recovery::None);
        assert_eq!(
            fs::read_to_string(root.join("keep.txt")).unwrap(),
            "original"
        );
        assert!(!plan.journal.join("reset.json").exists());
        fs::remove_dir_all(home).unwrap();
    }

    /// A temporary home whose profile was moved aside by a reset that never finished.
    pub(crate) fn interrupted_reset(name: &str) -> (PathBuf, PathBuf, engine::Journal) {
        let home = std::env::temp_dir().join(format!("peligames-{name}-{}", std::process::id()));
        let root = home.join(".config/PeliGames");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("keep.txt"), "original").unwrap();
        let plan = scope(&root).unwrap();
        fs::create_dir_all(&plan.journal).unwrap();
        let mut journal = engine::new_journal(&[root.to_string_lossy().into_owned()]);
        engine::stage(&plan.journal, &mut journal).unwrap();
        fs::create_dir_all(&root).unwrap();
        (home, root, journal)
    }

    fn save_phase(root: &Path, journal: &engine::Journal, phase: engine::Phase) {
        let mut journal = journal.clone();
        journal.phase = phase;
        engine::save(&scope(root).unwrap().journal, &journal).unwrap();
    }

    fn undecided(root: &Path) -> bool {
        matches!(recover_pending(root), Ok(Recovery::Undecided(_)))
    }

    #[test]
    fn failed_recovery_keeps_the_copy_and_waits_for_the_user() {
        let (home, root, journal) = interrupted_reset("reset-retry");
        let backup = &journal.entries[0].backup;
        let elsewhere = home.join("elsewhere");
        fs::rename(backup, &elsewhere).unwrap();
        fs::remove_dir(&root).unwrap();
        assert!(undecided(&root));
        assert!(new_profile_refusal(&root).is_some());
        fs::rename(&elsewhere, backup).unwrap();
        // The next openings ask again instead of trying by themselves.
        assert!(undecided(&root));
        assert_eq!(reset_copies(&root), [backup.clone()]);
        restore_previous(&root).unwrap();
        assert_eq!(recover_pending(&root).unwrap(), Recovery::None);
        assert!(root.join("keep.txt").exists());
        assert!(reset_copies(&root).is_empty());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn restoration_interrupted_between_its_renames_loses_neither_copy() {
        let (home, root, journal) = interrupted_reset("reset-between");
        let entry = &journal.entries[0];
        fs::write(root.join("new.txt"), "new").unwrap();
        fs::rename(&root, &entry.discarded).unwrap();
        save_phase(&root, &journal, engine::Phase::Recovery);
        // Opening the launcher recreates the folder before looking at the journal.
        fs::create_dir(&root).unwrap();
        assert!(undecided(&root));
        assert_eq!(
            reset_copies(&root),
            [entry.backup.clone(), entry.discarded.clone()]
        );
        // The open folder is empty: keeping it would leave no usable copy in place.
        assert_eq!(new_profile_refusal(&root), keep_new_profile(&root).err());
        assert!(new_profile_refusal(&root).is_some());
        assert!(confirm_new_profile(&root).is_err());
        assert!(entry.backup.join("keep.txt").exists());
        restore_previous(&root).unwrap();
        assert!(root.join("keep.txt").exists());
        assert!(entry.discarded.join("new.txt").exists());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn closing_before_the_confirmation_asks_again() {
        let (home, root, journal) = interrupted_reset("reset-ask-again");
        save_phase(&root, &journal, engine::Phase::Recovery);
        keep_new_profile(&root).unwrap();
        fs::write(root.join("new.txt"), "new").unwrap();
        assert!(undecided(&root));
        assert!(undecided(&root));
        assert!(root.join("new.txt").exists());
        assert!(journal.entries[0].backup.join("keep.txt").exists());
        assert_eq!(new_profile_refusal(&root), None);
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn confirming_the_new_profile_keeps_the_previous_files_inside_it() {
        let (home, root, journal) = interrupted_reset("reset-keep-new");
        save_phase(&root, &journal, engine::Phase::Recovery);
        assert!(confirm_new_profile(&root).is_err());
        keep_new_profile(&root).unwrap();
        let kept = confirm_new_profile(&root).unwrap();
        assert_eq!(kept.len(), 1);
        assert!(kept[0].starts_with(root.join("migration-backup")));
        assert_eq!(
            fs::read_to_string(kept[0].join("keep.txt")).unwrap(),
            "original"
        );
        assert!(!journal.entries[0].backup.exists());
        assert!(!reset_pending(&root).unwrap());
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
