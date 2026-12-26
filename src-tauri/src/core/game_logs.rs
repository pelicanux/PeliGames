//! Transitional host adapter delegating log retention to `peligames_core::game_logs`.
pub use peligames_core::game_logs::GameLogs;

pub(crate) fn prepare(
    path: &str,
    run: &mut super::game_installation::PreparedRun,
) -> Result<(), String> {
    let base = super::paths::app_path("game-logs")?;
    let (directory, log_path) = peligames_core::game_logs::prepare_at(
        &base,
        path,
        &run.name,
        &run.executable,
        &run.prefix,
    )?;
    super::bounded_logs::capture(&mut run.command, &log_path)?;
    run.command
        .env("PROTON_LOG", "0")
        .env("PROTON_LOG_DIR", &directory);
    let old = std::mem::replace(&mut run.log, log_path);
    let _ = std::fs::remove_file(old);
    Ok(())
}

/// Resolve both readable names and the legacy identity without moving active logs.
pub fn folder(path: &str) -> Result<std::path::PathBuf, String> {
    if !super::installed_library::list(false)?
        .iter()
        .any(|entry| entry.path == path)
    {
        return Err("Jogo não registrado no PeliGames.".into());
    }
    peligames_core::game_logs::folder_at(&super::paths::app_path("game-logs")?, path)
}

pub fn read(path: &str) -> Result<GameLogs, String> {
    if !super::installed_library::list(false)?
        .iter()
        .any(|entry| entry.path == path)
    {
        return Err("Jogo não registrado no PeliGames.".into());
    }
    peligames_core::game_logs::read_at(&super::paths::app_path("game-logs")?, path)
}

/// Remove all retained sessions for one identity, including its identity folder.
/// Callers performing uninstall may already have removed the library entry.
pub(crate) fn remove(path: &str) -> Result<(), String> {
    peligames_core::game_logs::remove_at(
        &super::paths::app_path("game-logs")?,
        path,
        super::game_execution::prefix_in_use,
    )
}
