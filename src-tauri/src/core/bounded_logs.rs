pub use peligames_core::bounded_logs::*;
pub fn startup_cleanup() {
    let Ok(root) = super::paths::app_root() else {
        return;
    };
    for name in ["launcher.log", "launcher.previous.log"] {
        let path = super::paths::layout::join(&root,name);
        if path.exists() {
            let _ = compact(&path);
        }
    }
    for directory in ["game-logs", "Logs", "MangoHUD"] {
        sweep(&super::paths::layout::join(&root,directory));
    }
    if let Ok(entries) = super::installed_library::list(false) {
        for entry in entries {
            sweep(&std::path::Path::new(&entry.directory).join("logs"));
        }
    }
    crate::commands::nexus_storage::clean_diagnostic_logs();
}
