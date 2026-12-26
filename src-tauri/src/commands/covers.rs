use std::path::Path;

/// Covers folder of older versions and the current one, so the interface can
/// rewrite cover addresses saved before the data moved to `~/.config/PeliGames`.
#[tauri::command]
pub fn cover_directories() -> Result<(Option<String>, String, Vec<(String, String)>), String> {
    let current = crate::core::paths::app_path("covers")?;
    let aliases = crate::core::paths::app_path("settings/path-aliases.json")
        .ok()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Vec<(String, String)>>(&b).ok())
        .unwrap_or_default();
    let aliases = aliases
        .into_iter()
        .filter(|(_, to)| Path::new(to).starts_with(&current))
        .collect();
    Ok((
        crate::core::paths::legacy_covers().map(|p| p.to_string_lossy().into_owned()),
        current.to_string_lossy().into_owned(),
        aliases,
    ))
}

// Keep a private copy: moving or deleting the user's source image must not break the cover.
#[tauri::command]
pub async fn import_game_cover(
    source: String,
    game_name: Option<String>,
) -> Result<String, String> {
    let directory = crate::core::paths::app_path("covers")?;
    tauri::async_runtime::spawn_blocking(move || {
        let input = Path::new(&source);
        let name = game_name.as_deref().unwrap_or_else(|| {
            input
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("cover")
        });
        peligames_core::artwork::import_local(directory, input, name)
    })
    .await
    .map_err(|e| e.to_string())?
}

// Stable copies keep automatic Heroic covers inside the existing asset scope.
// Repeated scans reuse the same file until its source changes.
pub(super) async fn cache_heroic_cover(
    source: std::path::PathBuf,
    game_name: String,
) -> Result<std::path::PathBuf, String> {
    let directory = crate::core::paths::app_path("covers")?;
    tauri::async_runtime::spawn_blocking(move || {
        use std::hash::{Hash, Hasher};
        let extension = source
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !["png", "jpg", "jpeg", "webp"].contains(&extension.as_str()) {
            return Err("Unsupported Heroic cover format".to_string());
        }
        let metadata = std::fs::metadata(&source).map_err(|e| e.to_string())?;
        if !metadata.is_file() {
            return Err("Heroic cover is not a file".to_string());
        }
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        source.hash(&mut hash);
        metadata.len().hash(&mut hash);
        metadata.modified().ok().hash(&mut hash);
        std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let target = crate::core::paths::names::allocate(
            &directory,
            &format!("{game_name}-cover"),
            &format!("heroic-{:x}", hash.finish()),
        )?
        .with_extension(extension);
        if !target.is_file() {
            std::fs::copy(source, &target).map_err(|e| e.to_string())?;
        }
        Ok(target)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cache_automatic_game_cover(
    url: String,
    game_name: Option<String>,
) -> Result<String, String> {
    peligames_core::artwork::cache(crate::core::paths::app_path("covers")?, url, game_name).await
}
