use serde::Deserialize;
#[derive(Deserialize, Debug)]
struct SteamAppDetailsResponse {
    #[serde(flatten)]
    apps: std::collections::HashMap<String, SteamAppDetails>,
}

#[derive(Deserialize, Debug)]
struct SteamAppDetails {
    success: bool,
    data: Option<SteamAppDetailsData>,
}

#[derive(Deserialize, Debug)]
struct SteamAppDetailsData {
    release_date: Option<SteamReleaseDate>,
}

#[derive(Deserialize, Debug)]
struct SteamReleaseDate {
    date: String,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct ReleaseDateCache {
    dates: std::collections::HashMap<String, String>,
}

fn load_date_cache(cache_dir: &std::path::Path) -> ReleaseDateCache {
    let cache_file = crate::paths::layout::join(&cache_dir, "release_date_cache.json");
    if let Ok(data) = std::fs::read_to_string(cache_file) {
        if let Ok(cache) = serde_json::from_str(&data) {
            return cache;
        }
    }
    ReleaseDateCache::default()
}

fn save_date_cache(cache_dir: &std::path::Path, cache: &ReleaseDateCache) {
    std::fs::create_dir_all(&cache_dir).ok();
    let cache_file = crate::paths::layout::join(&cache_dir, "release_date_cache.json");
    if let Ok(data) = serde_json::to_string(cache) {
        std::fs::create_dir_all(cache_file.parent().unwrap()).ok();
        std::fs::write(cache_file, data).ok();
    }
}

fn cache_release_date(root: &std::path::Path, app_id: &str, date: &str, generation: u64) {
    let current_generation = crate::game_info_cache::lock_generation();
    if *current_generation != generation {
        return;
    }
    let mut cache = load_date_cache(root);
    cache.dates.insert(app_id.to_string(), date.to_string());
    save_date_cache(root, &cache);
}

pub async fn fetch_steam_release_date(
    root: &std::path::Path,
    app_id: String,
) -> Result<String, String> {
    let (cache, generation) = {
        let generation = crate::game_info_cache::lock_generation();
        (load_date_cache(root), *generation)
    };
    if let Some(cached_date) = cache.dates.get(&app_id) {
        return Ok(cached_date.clone());
    }

    let url = format!(
        "https://store.steampowered.com/api/appdetails?appids={}",
        app_id
    );
    let client = crate::store_artwork::client();
    let res = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let json: SteamAppDetailsResponse = res.json().await.map_err(|e| e.to_string())?;

    if let Some(app_data) = json.apps.get(&app_id) {
        if app_data.success {
            if let Some(data) = &app_data.data {
                if let Some(release_date) = &data.release_date {
                    let date = release_date.date.clone();
                    cache_release_date(root, &app_id, &date, generation);
                    return Ok(date);
                }
            }
        }
    }

    // Se chegou aqui, não tem data. Grava como "Desconhecido" para não ficar pedindo de novo.
    let unknown = "Desconhecido".to_string();
    cache_release_date(root, &app_id, &unknown, generation);
    Ok(unknown)
}
