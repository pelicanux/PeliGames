use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::fs;
use tauri::{AppHandle, Manager};
use reqwest::Client;

pub use peligames_core::library::GameInfo;

#[derive(Deserialize, Debug)]
struct SteamGridSearchResponse {
    pub success: bool,
    pub data: Vec<SteamGridGame>,
}

#[derive(Deserialize, Debug)]
struct SteamGridGame {
    pub id: u32,
    pub name: String,
}

#[derive(Deserialize, Debug)]
struct SteamGridGridResponse {
    pub success: bool,
    pub data: Vec<SteamGridGrid>,
}

#[derive(Deserialize, Debug)]
struct SteamGridGrid {
    pub url: String,
}

pub(super) use peligames_core::steam::{parse_acf_file, steam_libraries, scan_steam, scan_steam_main};
#[cfg(test)]
use peligames_core::steam::steam_support_package;

fn scan_heroic(home: &Path) -> Vec<GameInfo> {
    [home.join(".config/heroic"), home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic")]
        .iter().flat_map(|base| super::heroic_library::scan(base)).map(|game| GameInfo {
            name: game.name, path: game.path, app_id: None, cover_url: game.cover,
            launcher: "Heroic".to_string(),
        }).collect()
}

/// Store manifests already identify installation roots; do not apply DLSS executable heuristics.
pub(super) fn nexus_store_games(home: &Path) -> Vec<super::launcher_library::LauncherGame> {
    let mut games: Vec<_> = scan_steam(home).into_iter().map(|game| super::launcher_library::LauncherGame {
        native_linux: super::native_games::steam_native(Path::new(&game.path), game.app_id.as_deref().unwrap_or("")), name: game.name, path: game.path, app_id: game.app_id, cover_url: game.cover_url, launcher: game.launcher,
        prefix: None, proton: None, store: None, external_id: None, external_store: None, flatpak: false, executable: None,
    }).collect();
    // Heroic, Lutris, Faugus and Bottles report their own prefix and Proton runner.
    for game in super::launcher_library::all(home) {
        if !games.iter().any(|known| known.path == game.path) { games.push(game); }
    }
    games
}

async fn fetch_best_cover(name: &str, api_key: &str) -> Option<String> {
    let name = super::store_artwork::catalog_title(name);
    // Try Steam Store first since it might have games SteamGridDB doesn't have yet, and it's official
    if let Some(url) = super::store_artwork::fetch_steam_cover(name).await {
        return Some(url);
    }
    
    // Search official online catalogs directly; Heroic is not needed for artwork.
    if let Some(url) = super::store_artwork::fetch_cover(name).await {
        return Some(url);
    }

    // SteamGridDB is optional; the official stores do not require this key.
    let personal_key = crate::core::config_manager::load_config()
        .and_then(|config| config.steamgriddb_api_key).unwrap_or_default();
    let key = if personal_key.trim().is_empty() { api_key } else { personal_key.trim() };
    if key.is_empty() { return None; }
    fetch_steamgriddb_cover(name, key).await
}

#[tauri::command]
pub async fn fetch_steamgriddb_cover_command(name: String, api_key: String) -> Result<Option<String>, String> {
    Ok(fetch_best_cover(&name, &api_key).await)
}

async fn fetch_steamgriddb_cover(name: &str, api_key: &str) -> Option<String> {
    let client = Client::new();
    
    // 1. Search for the game
    let search_url = format!("https://www.steamgriddb.com/api/v2/search/autocomplete/{}", urlencoding::encode(name));
    let search_resp = client.get(&search_url)
        .header("Authorization", format!("Bearer {}", api_key))
        .send().await.ok()?;
        
    let search_json: SteamGridSearchResponse = search_resp.json().await.ok()?;
    let first_game = search_json.data.first()?;
    
    // 2. Get the grid
    let grid_url = format!("https://www.steamgriddb.com/api/v2/grids/game/{}?dimensions=600x900,342x482", first_game.id);
    let grid_resp = client.get(&grid_url)
        .header("Authorization", format!("Bearer {}", api_key))
        .send().await.ok()?;
        
    let grid_json: SteamGridGridResponse = grid_resp.json().await.ok()?;
    let first_grid = grid_json.data.first()?;
    
    Some(first_grid.url.clone())
}

/// Compatibility reader for previously saved folder sources. No UI adds new sources.
pub(super) fn scan_saved_folders(folders: Vec<String>) -> Vec<GameInfo> {
    let mut games = Vec::new();
    let mut seen=std::collections::BTreeSet::new();
    for folder in folders {
        let Ok(children)=fs::read_dir(&folder) else{continue};
        for root in children.flatten().filter(|entry|entry.file_type().is_ok_and(|kind|kind.is_dir())).take(512).map(|entry|entry.path()) {
            if crate::core::game_executable::best_executable_dir(&root,5).is_none(){continue;}
            let identity=root.canonicalize().unwrap_or_else(|_|root.clone());
            if !seen.insert(identity){continue;}
            if let Some(name)=root.file_name().and_then(|name|name.to_str()) {
                games.push(GameInfo{name:name.into(),path:root.to_string_lossy().into_owned(),app_id:None,cover_url:None,launcher:"Custom".into()});
            }
        }
    }
    games
}
fn resolve_executable_paths(games:&mut [GameInfo]) {
    let config=crate::core::config_manager::load_config().unwrap_or_default();
    for game in games {
        if let Some(custom_path)=config.custom_game_paths.get(&game.name){game.path=custom_path.clone();continue;}
        if let Some(best)=crate::core::game_executable::best_executable_dir(Path::new(&game.path),5){game.path=best.to_string_lossy().into_owned();}
    }
}

#[tauri::command]
pub async fn read_saved_game_folders(custom_folders: Vec<String>) -> Result<Vec<GameInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {let mut games=scan_saved_folders(custom_folders);resolve_executable_paths(&mut games);games}).await.map_err(|e|e.to_string())
}

#[tauri::command]
pub async fn scan_installed_games(app: AppHandle, api_key: String, custom_folders: Option<Vec<String>>) -> Result<Vec<GameInfo>, String> {
    crate::core::logger::log_launcher(&app, "INFO", "Varredura de jogos iniciada (Steam, Heroic e pastas manuais)");
    let home = app.path().home_dir().map_err(|e| e.to_string())?;
    
    let mut all_games = Vec::new();
    
    // 1. Scan Steam
    all_games.extend(scan_steam(&home));
    
    // 2. Scan Heroic
    all_games.extend(scan_heroic(&home));
    all_games.extend(super::epic_library::scan(&home).into_iter().map(|game| GameInfo {
        name: game.name, path: game.path, app_id: game.external_id, cover_url: game.cover_url, launcher: game.launcher,
    }));

    // 3. Scan Custom
    if let Some(folders) = custom_folders {
        all_games.extend(scan_saved_folders(folders));
    }
    
    // Deduplicate by path and name
    let mut unique_games: Vec<GameInfo> = Vec::new();
    for game in all_games {
        if !unique_games.iter().any(|g| g.path == game.path || g.name == game.name) {
            unique_games.push(game);
        }
    }
    
    resolve_executable_paths(&mut unique_games);

    // Resolve current Steam artwork filenames in one catalog request.
    let steam_ids: Vec<u32> = unique_games.iter().filter_map(|game| game.app_id.as_ref()?.parse().ok()).collect();
    let steam_assets = super::store_artwork::fetch_steam_assets(&steam_ids).await;
    for game in &mut unique_games {
        if let Some(url) = game.app_id.as_ref().and_then(|id| id.parse::<u32>().ok()).and_then(|id| steam_assets.get(&id)) {
            game.cover_url = Some(url.clone());
        }
    }

    // Copy Heroic file artwork into our scoped asset directory before displaying it.
    for game in &mut unique_games {
        if let Some(url) = game.cover_url.as_ref().filter(|url| url.starts_with("file://")) {
            let source = reqwest::Url::parse(url).ok().and_then(|url| url.to_file_path().ok());
            game.cover_url = match source {
                Some(source) => super::covers::cache_heroic_cover(source,game.name.clone()).await.ok()
                    .and_then(|path| reqwest::Url::from_file_path(path).ok()).map(|url| url.to_string()),
                None => None,
            };
        }
    }

    // 3. Fetch missing covers using API
    for game in &mut unique_games {
        if game.cover_url.is_none() {
            if let Some(url) = fetch_best_cover(&game.name, &api_key).await {
                game.cover_url = Some(url);
            } else {
                // Fallback to a placeholder or generic Steam search
                // For demonstration, keep it None to show a generic cover
            }
        }
    }

    // Sort alphabetically
    unique_games.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    
    crate::core::logger::log_launcher(&app, "INFO", &format!("Varredura concluída: {} jogos, {} sem capa", unique_games.len(), unique_games.iter().filter(|game| game.cover_url.is_none()).count()));
    Ok(unique_games)
}

#[tauri::command]
pub async fn fetch_steam_release_date(app_id:String)->Result<String,String>{peligames_core::release_date::fetch_steam_release_date(&crate::core::paths::app_root()?,app_id).await}

// Delegate launch-mode selection to Steam instead of bypassing it with rungameid.
// No executable, graphics API, or launch arguments come from the game analysis.
fn steam_launch_uri(app_id: &str) -> Result<String, String> {
    let id = app_id.parse::<u32>().map_err(|_| "Invalid Steam AppID".to_string())?;
    if id == 0 || !app_id.bytes().all(|c| c.is_ascii_digit()) {
        return Err("Invalid Steam AppID".to_string());
    }
    Ok(format!("steam://launch/{id}/dialog"))
}

/// Launch through Steam while sharing the launcher's preparation/stop lifecycle.
#[tauri::command]
pub async fn start_steam_game(path: String, app_id: String) -> Result<crate::core::game_execution::ExecutionStatus, String> {
    let uri = steam_launch_uri(&app_id)?;
    #[cfg(target_os = "linux")]
    { tauri::async_runtime::spawn_blocking(move || crate::core::game_execution::steam::start(path, app_id, uri)).await.map_err(|e| e.to_string())? }
    #[cfg(not(target_os = "linux"))]
    { let _ = (path, uri); Err("Monitoramento da Steam disponível no Linux.".into()) }
}

#[tauri::command]
pub async fn launch_game(app: AppHandle, path: String, app_id: Option<String>, launcher: String) -> Result<(), String> {
    if launcher == "PeliGames" { return crate::commands::game_installation::launch_peligames_entry(path).await; }
    crate::core::logger::log_launcher(&app, "INFO", &format!("Abrindo jogo: launcher={launcher}, diretório={path}"));
    
    if launcher == "Steam" {
        let id = app_id.ok_or("Steam AppID unavailable")?;
        let uri = steam_launch_uri(&id)?;
        crate::core::logger::log_launcher(&app, "INFO", &format!("Solicitando inicialização à Steam sem argumentos extras: {uri}"));
        #[cfg(target_os = "linux")]
        let res = {
            let mut cmd = std::process::Command::new("xdg-open");
            cmd.arg(&uri);
            cmd.env_remove("LD_LIBRARY_PATH");
            cmd.spawn()
        };
        #[cfg(target_os = "windows")]
        let res = std::process::Command::new("cmd").args(["/c", "start", &uri]).spawn();
        
        if let Err(e) = res {
            let message = format!("Falha ao iniciar Steam: {e}");
            crate::core::logger::log_launcher(&app, "ERROR", &message);
            return Err(message);
        }
    } else {
        crate::core::logger::log_launcher(&app, "INFO", &format!("Abrindo pasta de jogo fora da Steam: {}", path));
        #[cfg(target_os = "linux")]
        let res = {
            let mut cmd = std::process::Command::new("xdg-open");
            cmd.arg(&path);
            cmd.env_remove("LD_LIBRARY_PATH");
            cmd.spawn()
        };
        #[cfg(target_os = "windows")]
        let res = std::process::Command::new("explorer").arg(&path).spawn();
        
        if let Err(e) = res {
            crate::core::logger::log_launcher(&app, "ERROR", &format!("Falha ao abrir pasta: {}", e));
        }
    }
    Ok(())
}

#[tauri::command]
pub fn open_folder(path: String) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let mut cmd = std::process::Command::new("xdg-open");
        cmd.arg(&path);
        cmd.env_remove("LD_LIBRARY_PATH");
        cmd.spawn().map_err(|e| format!("Failed to open folder: {}", e))?;
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(&path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {}", e))?;
    }
    Ok(())
}

#[tauri::command]
pub fn collect_and_open_logs(app: tauri::AppHandle, game_name: String, game_dir: String) -> Result<(), String> {
    use std::fs;
    let mod_dir = crate::core::paths::mod_root()?;
    
    if game_name.is_empty() {
        let base_logs_dir = mod_dir.join("logs");
        let _ = fs::create_dir_all(&base_logs_dir);
        return open_folder(base_logs_dir.to_string_lossy().to_string());
    }

    let logs_dir = mod_dir.join("logs").join(&game_name);
    
    // Create logs directory if it doesn't exist
    fs::create_dir_all(&logs_dir).map_err(|e| format!("Failed to create logs directory: {}", e))?;
    
    // Common log files generated by the mod
    let log_files = ["OptiScaler.log", "dlssnr-amd.log", "ReShade.log", "dxgi.log", "nvngx.log", "dlssnr-amd-install.txt"];
    let game_path = std::path::Path::new(&game_dir);
    
    // For games, the logs are usually next to the exe. We'll search the base dir and immediate subdirs
    // But since the mod is installed where the EXE is, we should ideally use the same logic as check_game_installation
    let exe_path = crate::commands::analyzer::scan_directory_for_exe(game_path);
    let dir = if let Some(exe) = exe_path {
        exe.parent().unwrap_or(game_path).to_path_buf()
    } else {
        game_path.to_path_buf()
    };

    let mut found_any = false;
    for log_name in log_files.iter() {
        let source_log = dir.join(log_name);
        if source_log.exists() {
            let dest_log = logs_dir.join(log_name);
            let _ = fs::copy(&source_log, &dest_log);
            found_any = true;
        }
    }

    if !found_any {
        // If no logs found, we can at least write a dummy file to inform the user
        let _ = fs::write(logs_dir.join("info.txt"), format!("No logs found for {} in {}.\nThe game might not have been launched yet or the mod is not active.", game_name, dir.display()));
    }

    // Open the logs directory
    open_folder(logs_dir.to_string_lossy().to_string())
}



#[tauri::command]
pub fn request_steam_uninstall(app_id: String) -> Result<(), String> {
    // Steam owns these files and provides its own uninstall confirmation.
    steam_launch_uri(&app_id)?;
    std::process::Command::new("xdg-open").arg(format!("steam://uninstall/{app_id}")).env_remove("LD_LIBRARY_PATH").spawn().map_err(|e|e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod steam_main_filter_tests {
    use super::*;
    #[test]
    fn flatpak_library_on_another_disk_keeps_its_source() {
        let root = std::env::temp_dir().join(format!("peligames-steam-source-{}", uuid::Uuid::new_v4()));
        let home = root.join("home");
        let disk = root.join("another-disk");
        let apps = disk.join("steamapps");
        fs::create_dir_all(apps.join("common/TestGame")).unwrap();
        fs::write(apps.join("appmanifest_42.acf"), "\"AppState\"\n{\n\"appid\" \"42\"\n\"name\" \"TestGame\"\n\"installdir\" \"TestGame\"\n}").unwrap();
        let flatpak = super::super::steam_installation::roots(&home, true).remove(0);
        let native = super::super::steam_installation::roots(&home, false).remove(0);
        fs::create_dir_all(flatpak.join("config")).unwrap();
        fs::create_dir_all(native.join("steamapps")).unwrap();
        fs::write(flatpak.join("config/libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\"0\"\n{{\n\"path\" \"{}\"\n}}\n}}", disk.display())).unwrap();
        assert!(scan_steam_main(&home, false).is_empty());
        let games = scan_steam_main(&home, true);
        assert_eq!(games.len(), 1);
        assert_eq!(Path::new(&games[0].path), apps.join("common/TestGame"));
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn filters_runtime_families_and_renamed_ids() {
        assert!(steam_support_package("4690330", "Legacy Steam Runtime", "LegacySteamRuntime"));
        assert!(steam_support_package("4690330", "Renamed support package", "Renamed"));
        for (id,name,folder) in [
            ("1070560","Steam Linux Runtime 1.0 (scout)","SteamLinuxRuntime"),
            ("4183110","Steam Linux Runtime 4.0","SteamLinuxRuntime_4"),
            ("4628710","Proton 11.0","Proton 11.0"),
            ("228980","Steamworks Common Redistributables","Steamworks Shared"),
            ("999999","Future runtime name","SteamLinuxRuntime_future"),
        ] { assert!(steam_support_package(id,name,folder),"{name}"); }
    }
    #[test]
    fn retains_games_with_similar_words() {
        for name in ["Hogwarts Legacy","Rogue Legacy 2","Legacy of Kain","Sniper Elite 5","Soldier of Fortune","Runtime","Proton Pulse"] {
            assert!(!steam_support_package("123456",name,name),"{name}");
        }
    }
    #[test]
    fn main_scan_omits_support_manifest_without_deleting_it() {
        let root=std::env::temp_dir().join(format!("peligames-steam-filter-{}",uuid::Uuid::new_v4()));
        let apps=root.join(".local/share/Steam/steamapps");
        fs::create_dir_all(apps.join("common/LegacySteamRuntime")).unwrap();
        fs::create_dir_all(apps.join("common/HogwartsLegacy")).unwrap();
        let runtime=apps.join("appmanifest_4690330.acf");
        fs::write(&runtime,"\"AppState\"\n{\n\"appid\" \"4690330\"\n\"name\" \"Legacy Steam Runtime\"\n\"installdir\" \"LegacySteamRuntime\"\n}").unwrap();
        fs::write(apps.join("appmanifest_990000.acf"),"\"AppState\"\n{\n\"appid\" \"990000\"\n\"name\" \"Hogwarts Legacy\"\n\"installdir\" \"HogwartsLegacy\"\n}").unwrap();
        let games=scan_steam_main(&root, false);
        assert_eq!(games.len(),1); assert_eq!(games[0].name,"Hogwarts Legacy");
        assert!(runtime.is_file());
        fs::remove_dir_all(root).unwrap();
    }
}

#[tauri::command]
pub async fn fetch_game_banners(name: String, app_id: Option<String>) -> Result<Vec<String>, String> {
    super::store_artwork::fetch_steam_banners(&name, app_id.as_deref()).await
        .ok_or_else(|| "Artwork catalog is temporarily unavailable".to_string())
}
