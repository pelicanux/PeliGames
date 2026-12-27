//! AppImage system-installation detection and shortcut launch reports shared with desktop hosts.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    time::SystemTime,
};

/// Status of whether the launcher is running as an uninstalled AppImage.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct AppImageStatus {
    pub appimage: bool,
    pub installed: bool,
    pub target: String,
}

/// `~/.local/share/PeliGames`: where the installed AppImage lives, separate from config data.
pub fn install_root() -> Result<PathBuf, String> {
    dirs::data_dir()
        .map(|data| install_root_in(&data))
        .ok_or_else(|| "Pasta de aplicativos indisponível.".into())
}

pub(crate) fn install_root_in(data: &Path) -> PathBuf {
    data.join("PeliGames")
}

/// Whether this process is executing from the extracted `~/.local/share/PeliGames/app` copy.
pub fn running_installed() -> bool {
    let (Ok(root), Ok(current)) = (install_root(), std::env::current_exe()) else {
        return false;
    };
    let (Ok(app), Ok(current)) = (root.join("app").canonicalize(), current.canonicalize()) else {
        return false;
    };
    current.starts_with(app)
}

/// Command beside the installed `app/` copy; unlike the executable, it survives updates.
pub fn installed_command() -> Option<PathBuf> {
    let command = install_root().ok()?.join("peligames");
    (running_installed() && command.is_file()).then_some(command)
}

/// AppImage file this process was mounted from. A program opened by another AppImage inherits
/// that one's variables, so its mount folder must hold this executable.
pub fn running_appimage() -> Option<PathBuf> {
    appimage_binary(
        &std::env::current_exe().ok()?,
        Path::new(&std::env::var_os("APPDIR")?),
        Path::new(&std::env::var_os("APPIMAGE")?),
    )
}

fn appimage_binary(current: &Path, appdir: &Path, image: &Path) -> Option<PathBuf> {
    if !image.is_absolute() || !image.is_file() {
        return None;
    }
    let mounted = appdir.canonicalize().ok()?;
    let current = current.canonicalize().ok()?;
    current.starts_with(mounted).then(|| image.to_path_buf())
}

fn appimage_status_from(appimage: bool, installed: bool, target: &Path) -> AppImageStatus {
    AppImageStatus {
        appimage: appimage && !installed,
        installed,
        target: target.to_string_lossy().into_owned(),
    }
}

/// Returns whether the launcher runs from an uninstalled AppImage file.
pub fn appimage_status() -> Result<AppImageStatus, String> {
    let target = install_root()?.join("app");
    Ok(appimage_status_from(
        running_appimage().is_some(),
        running_installed(),
        &target,
    ))
}

/// Why a game started from its shortcut did not run, kept until it starts correctly.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchReport {
    pub entry: String,
    pub error: String,
    pub log: Option<String>,
}

/// Same file name as earlier launchers, which share this profile.
fn report_path(root: &Path, entry: &str) -> PathBuf {
    crate::paths::layout::join(root, "launch-reports")
        .join(format!("{:x}.json", Sha256::digest(entry.as_bytes())))
}

pub fn save_report(root: &Path, report: &LaunchReport) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(report).map_err(|e| e.to_string())?;
    peligames_mod_config::write_atomic_bytes(&report_path(root, &report.entry), &bytes, 0o600)
}

pub fn report_for(root: &Path, entry: &str) -> Option<LaunchReport> {
    let bytes = fs::read(report_path(root, entry)).ok()?;
    let report: LaunchReport = serde_json::from_slice(&bytes).ok()?;
    (report.entry == entry).then_some(report)
}

pub fn clear_report(root: &Path, entry: &str) {
    let _ = fs::remove_file(report_path(root, entry));
}

/// Hint added to a failed session when its logs, including Proton's own, show a crash.
pub fn fatal_session_logs(log: &str, since: SystemTime) -> Option<String> {
    if let Some(hint) = fatal_log(Path::new(log)) {
        return Some(hint);
    }
    // Proton also writes steam-*.log separately from UMU's stdout/stderr.
    fs::read_dir(Path::new(log).parent()?)
        .ok()?
        .flatten()
        .take(128)
        .filter(|file| file.file_type().is_ok_and(|kind| kind.is_file()))
        .filter(|file| {
            let name = file.file_name().to_string_lossy().into_owned();
            name.ends_with(".log") && !name.starts_with("installer-") && name != "installer.log"
        })
        .filter(|file| {
            file.metadata()
                .and_then(|metadata| metadata.modified())
                .is_ok_and(|modified| modified >= since)
        })
        .find_map(|file| fatal_log(&file.path()))
}

fn fatal_log(log: &Path) -> Option<String> {
    let mut file = fs::File::open(log).ok()?;
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(65536))).ok()?;
    let mut bytes = Vec::new();
    file.take(65536).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
    [
        "wine: could not load kernel32.dll",
        "wine: failed to load",
        "unhandled exception",
        "fatal error:",
    ]
    .into_iter()
    .any(|needle| text.contains(needle))
    .then(|| {
        "O log registrou uma possível falha durante a execução. Verifique os detalhes no PeliGames."
            .into()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appimage_flag_only_requires_install_when_not_already_running_installed_copy() {
        let target = Path::new("/home/u/.local/share/PeliGames/app");
        assert!(appimage_status_from(true, false, target).appimage);
        assert!(!appimage_status_from(true, true, target).appimage);
        assert!(!appimage_status_from(false, false, target).appimage);
    }

    #[test]
    fn an_inherited_appimage_is_not_the_launcher() {
        let root = std::env::temp_dir().join(format!("peligames-image-{}", uuid::Uuid::new_v4()));
        let (own, other) = (root.join("own"), root.join("other"));
        for directory in [&own, &other] {
            fs::create_dir_all(directory).unwrap();
        }
        let (image, current) = (root.join("PeliGames.AppImage"), own.join("peligames"));
        fs::write(&image, "").unwrap();
        fs::write(&current, "").unwrap();
        assert_eq!(appimage_binary(&current, &own, &image), Some(image.clone()));
        assert_eq!(appimage_binary(&current, &other, &image), None);
        assert_eq!(appimage_binary(&current, &root.join("gone"), &image), None);
        assert_eq!(appimage_binary(&current, &own, &root.join("gone")), None);
        assert_eq!(appimage_binary(&current, &own, Path::new("PeliGames.AppImage")), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn launch_reports_belong_to_one_entry_until_it_starts() {
        let root = std::env::temp_dir().join(format!("peligames-report-{}", uuid::Uuid::new_v4()));
        let report = LaunchReport {
            entry: "/games/a.exe".into(),
            error: "falhou".into(),
            log: Some("/logs/a.log".into()),
        };
        assert_eq!(report_for(&root, &report.entry), None);
        save_report(&root, &report).unwrap();
        assert_eq!(report_for(&root, &report.entry), Some(report.clone()));
        assert_eq!(report_for(&root, "/games/b.exe"), None);
        clear_report(&root, &report.entry);
        assert_eq!(report_for(&root, &report.entry), None);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn crash_hint_reads_the_session_logs_but_not_older_or_installer_ones() {
        let root = std::env::temp_dir().join(format!("peligames-hint-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let log = root.join("game.log");
        fs::write(&log, "started").unwrap();
        let hint = |since| fatal_session_logs(log.to_str().unwrap(), since).is_some();
        let past = SystemTime::now() - std::time::Duration::from_secs(60);
        fs::write(root.join("installer.log"), "Unhandled Exception").unwrap();
        assert!(!hint(past));
        fs::write(root.join("steam-1.log"), "Unhandled Exception").unwrap();
        assert!(hint(past));
        assert!(!hint(SystemTime::now() + std::time::Duration::from_secs(60)));
        fs::remove_dir_all(root).unwrap();
    }
}
