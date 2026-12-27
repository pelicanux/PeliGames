//! `<pelirun> --addon <id> <launcher folder> <launcher version> <context> -- <original command>`
use super::{exclusive, facts, launchers, selection, store};
use crate::{
    addon_store::ADDON_HOST_VERSION,
    advanced_settings::{AdvancedSettings, LaunchWrapper},
    game_overlay, game_reset,
};
use peligames_addon_kit::{
    launch::{self, Settings},
    manifest::{Category, Manifest},
    protocol::LaunchContext,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// Whether the settings may hold a selection. Games without one never read the add-on store.
fn may_select(settings: &AdvancedSettings) -> bool {
    settings.addon_launch.values().any(|own| own.enabled)
        || settings
            .legacy_extensions
            .values()
            .any(|value| value["enabled"] == true)
}

/// The integrations that open with this game and what it saved for each one.
fn selected(
    settings: &AdvancedSettings,
    root: &Path,
) -> Result<Vec<(Manifest, serde_json::Value)>, String> {
    if !may_select(settings) {
        return Ok(Vec::new());
    }
    let store = store(root);
    let state = store.read()?;
    let mut found = Vec::new();
    for manifest in launchers(&state) {
        let Some(own) = selection(settings, &manifest.id).filter(|own| own.enabled) else {
            continue;
        };
        // PeliRun ignores a package that vanished; naming it here would only leave a stale call.
        if store.has_version(&manifest.id, &manifest.version)? {
            found.push((manifest.clone(), own.data));
        }
    }
    Ok(found)
}

/// Whether any integration opens with this game now.
pub fn takes_part(settings: &AdvancedSettings, root: &Path) -> Result<bool, String> {
    Ok(!selected(settings, root)?.is_empty())
}

/// Puts the integrations selected for the game in front of `command`, outside everything else.
/// `monitoring` is the global MangoHud switch and `helper` is the PeliRun to call.
pub fn wrap(
    command: Command,
    settings: &AdvancedSettings,
    monitoring: bool,
    root: &Path,
    helper: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<Command, String> {
    let selected = selected(settings, root)?;
    if selected.is_empty() {
        return Ok(command);
    }
    let exclusives = selected
        .iter()
        .filter(|(manifest, _)| exclusive(manifest.category.as_ref()))
        .count();
    if exclusives > 1 {
        return Err("Ative apenas um gerador de quadros por jogo.".into());
    }
    let wrapper = |wrapper: &LaunchWrapper| {
        wrapper.enabled && game_reset::frame_wrapper(&wrapper.program)
    };
    if exclusives > 0 && settings.wrappers.iter().any(wrapper) {
        return Err("Desative o outro gerador de quadros antes de iniciar este add-on.".into());
    }
    let helper = helper()?;
    let facts = facts(settings, monitoring);
    selected.into_iter().rev().try_fold(command, |command, (manifest, data)| {
        let context = LaunchContext {
            component_directory: root.to_path_buf(),
            settings: data,
            gamescope: facts.gamescope,
            monitoring: facts.monitoring,
            options: facts.options.clone(),
        };
        let context = serde_json::to_string(&context).map_err(|e| e.to_string())?;
        Ok(prepend(command, &helper, root, &manifest.id, &context))
    })
}

/// Keeps arguments, environment and working directory literal; no shell is involved.
fn prepend(command: Command, helper: &Path, root: &Path, id: &str, context: &str) -> Command {
    let mut wrapped = Command::new(helper);
    wrapped
        .arg("--addon")
        .arg(id)
        .arg(root)
        .arg(ADDON_HOST_VERSION)
        .arg(context)
        .arg("--")
        .arg(command.get_program())
        .args(command.get_args());
    for (key, value) in command.get_envs() {
        match value {
            Some(value) => wrapped.env(key, value),
            None => wrapped.env_remove(key),
        };
    }
    if let Some(directory) = command.get_current_dir() {
        wrapped.current_dir(directory);
    }
    wrapped
}

fn old_script(wrapper: &LaunchWrapper, root: &Path) -> bool {
    wrapper.arguments.is_empty() && launch::legacy_path(root, Path::new(&wrapper.program))
}

/// Old wrapper scripts whose saved settings exist but cannot be read. Games open without them.
pub fn unreadable_scripts<'a>(
    settings: &'a AdvancedSettings,
    root: &'a Path,
) -> impl Iterator<Item = &'a LaunchWrapper> {
    settings.wrappers.iter().filter(move |wrapper| {
        old_script(wrapper, root)
            && launch::legacy_profile(root, Path::new(&wrapper.program)).is_err()
    })
}

/// Turns the wrapper scripts written by old versions into selections, so that a missing or
/// disabled package is bypassed like any other. A script whose saved settings are gone or cannot
/// be read belongs to no integration, and the game opens without it.
pub fn migrate(settings: &mut AdvancedSettings, root: &Path) {
    if game_overlay::inherited(settings, root) {
        settings.overlay_enabled = Some(true);
    }
    let mut keep = Vec::new();
    for wrapper in std::mem::take(&mut settings.wrappers) {
        if !old_script(&wrapper, root) {
            keep.push(wrapper);
            continue;
        }
        let program = Path::new(&wrapper.program);
        let Some((id, mut data)) = launch::legacy_profile(root, program).ok().flatten() else {
            continue;
        };
        let enabled = wrapper.enabled && data["enabled"] == true;
        data["enabled"] = enabled.into();
        settings.addon_launch.entry(id).or_insert(Settings {
            enabled,
            group: Some(Category::FrameGeneration),
            data,
        });
    }
    settings.wrappers = keep;
}
