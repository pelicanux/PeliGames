//! Default library destination adapter for the Tauri host.
use std::path::Path;
pub(crate) use peligames_core::installation_paths::track_created_directory;
#[tauri::command]
pub fn prepare_default_installation_directory(folder:Option<String>)->Result<String,String>{
 let root=dirs::home_dir().ok_or("Não foi possível localizar a pasta pessoal.")?.join("Games/PeliGames");
 let path=if let Some(folder)=folder {
 let original=root.join(&folder);
 let reusable=original.join("installation.json").is_file() && crate::core::installed_library::removed_destination(&original)?.is_some();
 peligames_core::installation_paths::reserve_directory(&root,&folder,reusable)?
 }else{std::fs::create_dir_all(&root).map_err(|e|e.to_string())?;root};Ok(path.to_string_lossy().into_owned())
}
#[tauri::command]
pub fn release_default_installation_directory(path:String)->Result<bool,String>{peligames_core::installation_paths::release_directory(Path::new(&path))}
