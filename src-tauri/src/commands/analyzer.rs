pub use peligames_core::analyzer::{GameAnalysisResult,scan_directory_for_exe,analyze_pe_header};
pub(crate) fn invalidate_game(path:&str){if let Ok(root)=crate::core::paths::app_root(){peligames_core::analyzer::invalidate_game(&root,path);}}
#[tauri::command]
pub async fn analyze_game(path:String,name:Option<String>,app_id:Option<String>)->Result<GameAnalysisResult,String>{peligames_core::analyzer::analyze_game(crate::core::paths::app_root()?,path,name,app_id,true).await}
