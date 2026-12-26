pub use peligames_core::gpu::{GpuInfo,valid_pci_address};
#[tauri::command]
pub async fn detect_linux_gpus() -> Result<Vec<GpuInfo>, String> {
    tauri::async_runtime::spawn_blocking(peligames_core::gpu::detect).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn get_advanced_capabilities(runner:Option<String>) -> Result<std::collections::BTreeMap<String,String>,String> {
    tauri::async_runtime::spawn_blocking(move|| {
        let mut issues=crate::core::advanced_capabilities::host();
        if let Some(root)=runner.as_deref().filter(|value|!value.is_empty()).map(std::path::Path::new).filter(|path|path.is_dir()) {
            issues.extend(crate::core::advanced_settings::AdvancedSettings::runner_issues(root));
        }
        issues
    }).await.map_err(|error|error.to_string())
}

/// Empty means automatic; otherwise a canonical Linux PCI BDF, never an ordinal.
