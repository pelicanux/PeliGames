//! Shared update-channel preference. No updater is started by reading it.
use std::path::Path;
pub fn read(root: &Path) -> bool {
    std::fs::read(crate::paths::layout::join(root, "updates.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v["experimental"].as_bool())
        .unwrap_or(false)
}
pub fn write(root: &Path, enabled: bool) -> Result<(), String> {
    let path = crate::paths::layout::join(root, "updates.json");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    peligames_mod_config::write_atomic(
        &path,
        &serde_json::json!({"experimental":enabled}).to_string(),
    )
}
