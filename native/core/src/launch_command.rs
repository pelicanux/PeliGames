//! The command that opens a game, from the inside out: the runner, the overlay, the tools of
//! `advanced_settings` and, around everything, the add-ons selected for that game.
use crate::{
    addon_launch,
    advanced_settings::{AdvancedSettings, configured_launch_command_at, executable_on_path},
    game_overlay, launch_profiles, mangohud_config,
};
use std::{
    ffi::OsStr,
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
    let settings = migrated(places, settings);
    let command = with_tools(places, runner, &settings, resolve)?;
    let monitoring = mangohud_config::global_enabled_at(places.mangohud).unwrap_or(false);
    addon_launch::wrap(command, &settings, monitoring, places.launcher, pelirun)
}

/// Comes before the overlay, which old wrapper scripts used to load by themselves.
fn migrated(places: &Places<'_>, settings: &AdvancedSettings) -> AdvancedSettings {
    let mut settings = settings.clone();
    addon_launch::migrate(&mut settings, places.launcher);
    settings
}

/// Everything except the add-ons.
fn with_tools(
    places: &Places<'_>,
    runner: &Path,
    settings: &AdvancedSettings,
    resolve: impl Fn(&str) -> Result<PathBuf, String>,
) -> Result<Command, String> {
    let overlay = match places.sandbox {
        Some(sandbox) => game_overlay::prepare_sandboxed(settings, places.launcher, sandbox)?,
        None => game_overlay::prepare(settings, places.launcher)?,
    };
    configured_launch_command_at(places.mangohud, runner, settings, overlay.as_ref(), resolve)
}

/// The same for games that open from the launcher folder `launcher`, with the tools and the
/// PeliRun of this computer.
pub fn installed_at(
    launcher: &Path,
    runner: &Path,
    settings: &AdvancedSettings,
) -> Result<Command, String> {
    let places = Places { launcher, mangohud: &mangohud_config::directory()?, sandbox: None };
    build(&places, runner, settings, executable_on_path, || {
        launch_profiles::helper_at(&launch_profiles::root_for(launcher)?, None)
    })
}

/// The variables of the same command. A launcher in a sandbox receives nothing else: the add-ons
/// never open there, so they neither prepare anything nor get in the way.
pub fn environment_at(
    launcher: &Path,
    settings: &AdvancedSettings,
) -> Result<Vec<(String, String)>, String> {
    let places = Places { launcher, mangohud: &mangohud_config::directory()?, sandbox: None };
    let settings = migrated(&places, settings);
    let command = with_tools(&places, Path::new("true"), &settings, executable_on_path)?;
    let text = |value: &OsStr| value.to_string_lossy().into_owned();
    Ok(command.get_envs().filter_map(|(key, value)| Some((text(key), text(value?)))).collect())
}

#[cfg(test)]
mod tests;
