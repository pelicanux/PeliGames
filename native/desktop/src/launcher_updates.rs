//! Update of the launcher itself: daily check, verified download and installation.
use crate::{DesktopServices, startup};
pub use peligames_core::launcher_updates::{Downloaded, Package, Progress, UpdateInfo};
use peligames_core::{
    launcher_updates::{self as updates, Current, Installation, Repository},
    paths::layout,
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::atomic::AtomicBool};

#[derive(Serialize, Deserialize)]
struct Cached {
    at: u64,
    version: String,
    info: UpdateInfo,
}
/// Declared once, as the version of the workspace in `native/Cargo.toml`.
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}
impl DesktopServices {
    pub fn recent_launcher_update(&self) -> Option<UpdateInfo> {
        let bytes = std::fs::read(self.launcher_update_check()).ok()?;
        let saved: Cached = serde_json::from_slice(&bytes).ok()?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs();
        (saved.version == version() && saved.at <= now && now - saved.at < 86400)
            .then_some(saved.info)
    }
    pub fn check_launcher_update(&self) -> Result<UpdateInfo, String> {
        self.log_launcher("INFO", "Verificando atualizações do launcher");
        let checked = self.current_launcher().and_then(|current| {
            crate::proton::runtime()?.block_on(updates::check(&Repository::default(), &current))
        });
        let info = match checked {
            Ok(info) => info,
            Err(error) => {
                self.log_launcher(
                    "ERROR",
                    &format!("Falha ao verificar atualizações: {error}"),
                );
                return Err(error);
            }
        };
        self.log_launcher(
            "INFO",
            &format!(
                "Atualizações: instalada={}, disponível={}, nova={}, formato={}, pacotes compatíveis={}",
                info.current,
                info.latest.as_deref().unwrap_or("nenhuma"),
                info.available,
                info.format,
                info.packages.len()
            ),
        );
        // Without the saved answer the next opening only checks again.
        if let Err(error) = self.remember_launcher_update(&info) {
            self.log_launcher(
                "WARN",
                &format!("Verificação de atualizações não salva: {error}"),
            );
        }
        Ok(info)
    }
    /// Blocks until the package is saved and verified, `cancel` is set or the download fails.
    pub fn download_launcher_update(
        &self,
        id: u64,
        cancel: &AtomicBool,
        emit: &(dyn Fn(Progress) + Sync),
    ) -> Result<Downloaded, String> {
        self.log_launcher("INFO", "Download de atualização: iniciado");
        let result = self.current_launcher().and_then(|current| {
            crate::proton::runtime()?.block_on(updates::download(
                &Repository::default(),
                &current,
                id,
                &self.launcher_packages(),
                cancel,
                emit,
            ))
        });
        self.log_result("Download de atualização", &result);
        result
    }
    /// Installs the package and starts the new version, which waits for this process to end.
    pub fn install_launcher_update(&self, package: &Downloaded) -> Result<(), String> {
        self.log_launcher("INFO", "Instalação e reinício da atualização: iniciado");
        let result = Installation::detect()
            .and_then(|current| current.update(package, &startup::start_updated));
        self.log_result("Instalação e reinício da atualização", &result);
        result?;
        match updates::clear(&self.launcher_packages()) {
            Ok(()) => self.log_launcher(
                "INFO",
                "Pacotes temporários removidos após instalação da atualização",
            ),
            Err(error) => self.log_launcher(
                "WARN",
                &format!("Atualização instalada, mas não foi possível limpar o cache de downloads: {error}"),
            ),
        }
        Ok(())
    }
    /// The launcher opened: removes what the previous version left behind.
    pub fn finish_launcher_update(&self) {
        match updates::remove_obsolete(&self.launcher_packages(), &version()) {
            Ok(0) => {}
            Ok(count) => self.log_launcher(
                "INFO",
                &format!(
                    "Cache de atualizações: {count} pacotes já instalados ou antigos removidos"
                ),
            ),
            Err(error) => self.log_launcher(
                "WARN",
                &format!("Não foi possível limpar pacotes antigos de atualização: {error}"),
            ),
        }
        let previous = Installation::detect().and_then(|current| {
            current
                .discard_previous()
                .map_err(|error| error.to_string())
        });
        if let Err(error) = previous {
            self.log_launcher("WARN", &format!("Versão anterior não removida: {error}"));
        }
    }

    fn current_launcher(&self) -> Result<Current, String> {
        let installation = Installation::detect()?;
        Ok(Current {
            version: version(),
            format: installation.format(),
            appimage: installation.is_appimage(),
            experimental: peligames_core::update_channel::read(self.root()),
        })
    }
    fn launcher_update_check(&self) -> PathBuf {
        layout::join(self.root(), "launcher-update-check.json")
    }
    fn launcher_packages(&self) -> PathBuf {
        layout::join(self.root(), "updates")
    }
    fn remember_launcher_update(&self, info: &UpdateInfo) -> Result<(), String> {
        let saved = Cached {
            at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_secs(),
            version: version(),
            info: info.clone(),
        };
        let path = self.launcher_update_check();
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        peligames_mod_config::write_atomic(
            &path,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )
    }
    pub fn open_project_url(&self, url: &str) -> Result<(), String> {
        if !url.starts_with("https://") {
            return Err("URL inválida.".into());
        }
        std::process::Command::new("xdg-open")
            .arg(url)
            .env_remove("LD_LIBRARY_PATH")
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn services() -> (tempfile::TempDir, DesktopServices) {
        let root = tempfile::tempdir().unwrap();
        let services = DesktopServices::open(root.path().join("config")).unwrap();
        (root, services)
    }

    fn answer() -> UpdateInfo {
        UpdateInfo {
            current: version(),
            latest: Some("v99.0.0".into()),
            available: true,
            notes: String::new(),
            packages: vec![],
            preferred: None,
            appimage: false,
            format: ".rpm".into(),
            experimental: false,
        }
    }

    #[test]
    fn the_answer_of_the_day_belongs_to_the_version_that_asked() {
        let (_root, services) = services();
        assert!(services.recent_launcher_update().is_none());
        services.remember_launcher_update(&answer()).unwrap();
        assert!(services.recent_launcher_update().unwrap().available);
        let path = services.launcher_update_check();
        let saved: Cached = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for stale in [
            Cached {
                version: "0.0.1".into(),
                info: answer(),
                ..saved
            },
            Cached {
                at: saved.at - 86401,
                version: version(),
                info: answer(),
            },
            Cached {
                at: saved.at + 3600,
                version: version(),
                info: answer(),
            },
        ] {
            std::fs::write(&path, serde_json::to_vec(&stale).unwrap()).unwrap();
            assert!(services.recent_launcher_update().is_none());
        }
    }

    #[test]
    fn opening_removes_the_packages_of_this_version_and_keeps_newer_ones() {
        let (_root, services) = services();
        let folder = services.launcher_packages();
        assert!(folder.ends_with("cache/updates"));
        std::fs::create_dir_all(&folder).unwrap();
        let installed = folder.join(format!("PeliGames_{}_amd64.deb", version()));
        let newer = folder.join("PeliGames_99.0.0_amd64.deb");
        for path in [&installed, &newer] {
            std::fs::write(path, "").unwrap();
        }
        services.finish_launcher_update();
        assert!(!installed.exists() && newer.exists());
    }

    #[test]
    fn a_package_changed_after_the_download_is_refused_and_kept() {
        let (_root, services) = services();
        let folder = services.launcher_packages();
        std::fs::create_dir_all(&folder).unwrap();
        // In every format, the digest is checked before anything is run.
        for name in ["a.rpm", "a.deb", "a.AppImage"] {
            let path = folder.join(name);
            std::fs::write(&path, "changed").unwrap();
            let package = Downloaded {
                path: path.clone(),
                sha256: "0".repeat(64),
            };
            let error = services.install_launcher_update(&package).unwrap_err();
            assert!(
                ["checksum", "manualInstall"].contains(&error.as_str()),
                "{error}"
            );
            assert!(path.exists());
        }
    }
}
