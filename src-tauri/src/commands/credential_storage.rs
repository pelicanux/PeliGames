//! Adapter for shared per-service credential storage.
pub use peligames_core::connections::credential_storage::{credential,temporary};
#[tauri::command]
pub async fn connection_storage_status(service:String)->Result<peligames_core::connections::credential_storage::StorageStatus,String>{peligames_core::connections::credential_storage::connection_storage_status(service).await}
#[tauri::command]
pub async fn set_connection_temporary(service:String,temporary:bool)->Result<peligames_core::connections::credential_storage::StorageStatus,String>{peligames_core::connections::credential_storage::set_connection_temporary(service,temporary).await}
