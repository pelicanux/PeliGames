//! AppImage system-installation detection shared with desktop hosts.
use serde::Serialize;
use std::path::{Path, PathBuf};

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
        .map(|data| data.join("PeliGames"))
        .ok_or_else(|| "Pasta de aplicativos indisponível.".into())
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

pub fn appimage_status_from(env_appimage: bool, installed: bool, target: &Path) -> AppImageStatus {
    AppImageStatus {
        appimage: env_appimage && !installed,
        installed,
        target: target.to_string_lossy().into_owned(),
    }
}

/// Returns whether the launcher runs from an uninstalled AppImage file.
pub fn appimage_status() -> Result<AppImageStatus, String> {
    let target = install_root()?.join("app");
    Ok(appimage_status_from(
        std::env::var_os("APPIMAGE").is_some(),
        running_installed(),
        &target,
    ))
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
}
