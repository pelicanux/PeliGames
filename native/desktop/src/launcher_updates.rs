use crate::DesktopServices;
pub use peligames_core::launcher_updates::UpdateInfo;
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)]
struct Cached {
    at: u64,
    version: String,
    info: UpdateInfo,
}
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").into()
}
impl DesktopServices {
    pub fn recent_launcher_update(&self) -> Option<UpdateInfo> {
        let bytes = std::fs::read(peligames_core::paths::layout::join(
            self.root(),
            "launcher-update-check.json",
        ))
        .ok()?;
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
        let current = version();
        let experimental = peligames_core::update_channel::read(self.root());
        // Raw GPUI experimental binary has no published installer of its own yet.
        // Do not select a stable Tauri package as a replacement for this executable.
        let info = match crate::proton::runtime()?.block_on(
            peligames_core::launcher_updates::check(&current, "", experimental),
        ) {
            Ok(info) => {
                self.log_launcher(
                    "INFO",
                    &format!(
                        "Atualizações: instalada={}, disponível={}, nova={}",
                        info.current,
                        info.latest.as_deref().unwrap_or("nenhuma"),
                        info.available
                    ),
                );
                info
            }
            Err(error) => {
                self.log_launcher(
                    "ERROR",
                    &format!("Falha ao verificar atualizações: {error}"),
                );
                return Err(error);
            }
        };
        let saved = Cached {
            at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_secs(),
            version: current,
            info: info.clone(),
        };
        let path = peligames_core::paths::layout::join(self.root(), "launcher-update-check.json");
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        peligames_mod_config::write_atomic(
            &path,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )?;
        Ok(info)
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
