//! Discord account adapters for the shared Rust connection service.
use tauri_plugin_opener::OpenerExt;
pub use peligames_core::connections::discord_account::{Account,Status,matrix_premium_request};
#[tauri::command]pub async fn load_discord_account()->Result<Status,String>{peligames_core::connections::discord_account::load_discord_account().await}
#[tauri::command]pub async fn cached_discord_account()->Result<Status,String>{peligames_core::connections::discord_account::cached_discord_account().await}
#[tauri::command]pub async fn disconnect_discord_account()->Result<(),String>{peligames_core::connections::discord_account::disconnect_discord_account().await}
#[tauri::command]pub async fn connect_discord_account(app:tauri::AppHandle)->Result<(),String>{let browser=std::sync::Arc::new(move|url:String|app.opener().open_url(url,None::<&str>).map_err(|_|"Não foi possível abrir o navegador.".into()));peligames_core::connections::discord_account::connect_discord_account(browser).await}
