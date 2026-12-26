//! Launcher-independent mod destinations, adapted to the Tauri command boundary.
pub use peligames_core::game_mod_paths::Destination as Paths;
use std::path::Path;
#[tauri::command]
pub async fn resolve_game_mod_paths(directory:String,executable:Option<String>,game_key:Option<String>,legacy_override:Option<String>)->Result<Paths,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let root=Path::new(&directory).canonicalize().map_err(|_|"Pasta indisponível. Verifique o disco e a montagem.")?;
  let root=super::nexus_discovery::resolve(&root).ok().filter(|(_,module)|module.is_some()).map(|(root,_)|root).unwrap_or(root);
  peligames_core::game_mod_paths::resolve(&crate::core::paths::launcher_root()?,game_key.as_deref().unwrap_or(&directory),&root,executable.as_deref(),legacy_override.as_deref())
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn set_game_mod_destination(game_key:String,directory:String,destination:String)->Result<Paths,String>{
 tauri::async_runtime::spawn_blocking(move||peligames_core::game_mod_paths::save(&crate::core::paths::launcher_root()?,&game_key,Path::new(&directory),Path::new(&destination))).await.map_err(|e|e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn resolves_supported_game_root_separately_from_shipping_destination() {
        let root =
            std::env::temp_dir().join(format!("peligames-framegen-paths-{}", uuid::Uuid::new_v4()));
        let binary = root.join("Pal/Binaries/Win64");
        fs::create_dir_all(&binary).unwrap();
        fs::write(root.join("Palworld.exe"), b"MZ").unwrap();
        fs::write(binary.join("Palworld-Win64-Shipping.exe"), b"MZ").unwrap();
        let paths = resolve_game_mod_paths(
            binary.to_string_lossy().into(),
            Some(
                binary
                    .join("Palworld-Win64-Shipping.exe")
                    .to_string_lossy()
                    .into(),
            ),
            None,
            None,
        )
        .await
        .unwrap();
        assert_eq!(paths.root, root.to_string_lossy());
        assert_eq!(
            paths.dlss_destination.as_deref(),
            Some(binary.to_str().unwrap())
        );
        fs::remove_dir_all(root).unwrap();
    }
}
