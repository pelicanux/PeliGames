//! Discovery and Tauri adapters for the independent Proton runner manager.
pub use peligames_core::runners::InstalledProton;
#[tauri::command]
pub async fn scan_installed_protons()->Result<Vec<InstalledProton>,String>{
 tauri::async_runtime::spawn_blocking(|| {
 let home=dirs::home_dir().ok_or("Não foi possível localizar a pasta pessoal.")?;
 let data=dirs::data_dir().unwrap_or_else(||home.join(".local/share"));
 let paths=std::env::var_os("PATH").map(|p|std::env::split_paths(&p).collect()).unwrap_or_default();
 peligames_core::runners::scan(&home,&data,crate::core::proton_manager::runners_dir()?,crate::core::config_manager::load_config().and_then(|c|c.scan_steam_protons).unwrap_or(false),paths)
 }).await.map_err(|e|e.to_string())?
}


use crate::core::proton_manager::{self, Family, RunnerRelease};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::Emitter;

#[derive(Default)]
pub struct ProtonDownloadState(Mutex<Option<Arc<AtomicBool>>>);
pub(super) fn download_active(state: &ProtonDownloadState) -> bool { state.0.lock().map(|slot| slot.is_some()).unwrap_or(true) }
struct DownloadGuard<'a>(&'a ProtonDownloadState);
impl Drop for DownloadGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut state) = self.0 .0.lock() {
            *state = None;
        }
    }
}

#[tauri::command]
pub async fn check_proton_release(family: Family) -> Result<RunnerRelease, String> {
    proton_manager::check_at(family, &proton_manager::runners_dir()?).await
}
#[tauri::command]
pub async fn install_proton(
    app: tauri::AppHandle,
    state: tauri::State<'_, ProtonDownloadState>,
    family: Family,
) -> Result<String, String> {
    let flag = Arc::new(AtomicBool::new(false));
    {
        let mut current = state.inner().0.lock().map_err(|e| e.to_string())?;
        if current.is_some() {
            return Err("Um runner já está sendo instalado.".into());
        }
        *current = Some(flag.clone());
    }
    let _guard = DownloadGuard(state.inner());
    proton_manager::install_at(
        family,
        proton_manager::runners_dir()?,
        flag,
        Arc::new(move |progress| {
            let _ = app.emit("proton-download-progress", progress);
        }),
    )
    .await
}
#[tauri::command]
pub fn cancel_proton_install(state: tauri::State<'_, ProtonDownloadState>) -> Result<(), String> {
    if let Some(flag) = state.inner().0.lock().map_err(|e| e.to_string())?.as_ref() {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub async fn uninstall_proton(
    state: tauri::State<'_, ProtonDownloadState>,
    family: Family,
    version: String,
) -> Result<(), String> {
    {
        let mut current = state.inner().0.lock().map_err(|e| e.to_string())?;
        if current.is_some() { return Err("Uma operação de Proton já está em andamento.".into()); }
        *current = Some(Arc::new(AtomicBool::new(false)));
    }
    let _guard = DownloadGuard(state.inner());
    let root = proton_manager::runners_dir()?;
    tauri::async_runtime::spawn_blocking(move || proton_manager::uninstall_at(family, &root, &version))
        .await.map_err(|e| e.to_string())?
}
