//! The command that opens a game, from the inside out: the runner, the overlay, the tools of
//! `advanced_settings` and, around everything, the add-ons selected for that game.
use crate::{
    addon_launch,
    advanced_settings::{AdvancedSettings, configured_launch_command_at, executable_on_path},
    game_overlay, launch_profiles, mangohud_config, paths,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// Folders that a command depends on.
pub struct Places<'a> {
    /// Launcher folder, with the add-ons and the overlay.
    pub launcher: &'a Path,
    pub mangohud: &'a Path,
    /// Where Flatpak Steam finds its own copy of the overlay.
    pub sandbox: Option<&'a Path>,
}

/// `resolve` locates each tool placed before the runner. `pelirun` gives the helper that starts
/// the add-ons, and is only called when one takes part.
pub fn build(
    places: &Places<'_>,
    runner: &Path,
    settings: &AdvancedSettings,
    resolve: impl Fn(&str) -> Result<PathBuf, String>,
    pelirun: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<Command, String> {
    let mut settings = settings.clone();
    // Before the overlay, which old wrapper scripts used to load by themselves.
    addon_launch::migrate(&mut settings, places.launcher)?;
    let overlay = match places.sandbox {
        Some(sandbox) => game_overlay::prepare_sandboxed(&settings, places.launcher, sandbox)?,
        None => game_overlay::prepare(&settings, places.launcher)?,
    };
    let command = configured_launch_command_at(
        places.mangohud,
        runner,
        &settings,
        overlay.as_ref(),
        resolve,
    )?;
    let monitoring = mangohud_config::global_enabled_at(places.mangohud).unwrap_or(false);
    addon_launch::wrap(command, &settings, monitoring, places.launcher, pelirun)
}

/// The same for the launcher folder in use.
pub fn current(runner: &Path, settings: &AdvancedSettings) -> Result<Command, String> {
    let places = Places {
        launcher: &paths::app_root()?,
        mangohud: &mangohud_config::directory()?,
        sandbox: None,
    };
    build(&places, runner, settings, executable_on_path, || {
        launch_profiles::helper_at(&launch_profiles::default_root()?, None)
    })
}

#[cfg(test)]
mod tests;
