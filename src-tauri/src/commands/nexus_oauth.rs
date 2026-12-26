//! Tauri adapters; OAuth lives in the shared Rust connection module.
use tauri_plugin_opener::OpenerExt;
pub use peligames_core::connections::nexus_oauth::{access,clear,load_account};
#[tauri::command]pub async fn nexus_oauth_status()->peligames_core::connections::nexus_oauth::Status{peligames_core::connections::nexus_oauth::nexus_oauth_status().await}
#[tauri::command]pub async fn cancel_nexus_oauth(){peligames_core::connections::nexus_oauth::cancel_nexus_oauth().await}
#[tauri::command]pub async fn connect_nexus_oauth(app:tauri::AppHandle,language:Option<String>)->Result<peligames_core::connections::nexus_account::NexusAccount,String>{let browser=std::sync::Arc::new(move|url:String|app.opener().open_url(url,None::<&str>).map_err(|_|"Não foi possível abrir o navegador.".into()));peligames_core::connections::nexus_oauth::connect_nexus_oauth(browser,language).await}
