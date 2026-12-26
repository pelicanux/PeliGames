pub use peligames_core::mangohud_install::{Ready,Progress};
use tauri::Emitter;
fn reporter(app:tauri::AppHandle)->peligames_core::mangohud_install::Reporter{ std::sync::Arc::new(move|p|{let _=app.emit("mangohud-download-progress",p);}) }
#[tauri::command]pub fn mangohud_downloaded()->Result<Option<Ready>,String>{peligames_core::mangohud_install::mangohud_downloaded()}
#[tauri::command]pub fn cancel_mangohud_download()->Result<(),String>{peligames_core::mangohud_install::cancel_mangohud_download()}
#[tauri::command]pub async fn download_mangohud(app:tauri::AppHandle,version:String)->Result<Ready,String>{peligames_core::mangohud_install::download_mangohud(reporter(app),version).await}
#[tauri::command]pub async fn install_mangohud(app:tauri::AppHandle)->Result<(),String>{let appimage=crate::core::pelinstall::appimage_status().is_ok_and(|s|s.appimage);peligames_core::mangohud_install::install_mangohud(reporter(app),appimage).await}
