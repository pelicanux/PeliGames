//! `<pelirun> --addon <id> <launcher folder> <launcher version> <context> -- <original command>`
use super::{exclusive, facts, launchers, selection, store};
use crate::{
    addon_store::ADDON_HOST_VERSION,
    advanced_settings::{AdvancedSettings, LaunchWrapper},
    game_reset,
};
use peligames_addon_kit::{
    launch::{self, Settings},
    manifest::Category,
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

/// Puts the integrations selected for the game in front of `command`, outside everything else.
/// `settings` are the ones used to build the command and `helper` is the PeliRun to call.
pub fn wrap(
    command: Command,
    settings: &AdvancedSettings,
    root: &Path,
    helper: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<Command, String> {
    if !may_select(settings) {
        return Ok(command);
    }
    let store = store(root);
    let state = store.read()?;
    let mut exclusives = 0;
    let mut contexts = Vec::new();
    for manifest in launchers(&state) {
        let Some(own) = selection(settings, &manifest.id).filter(|own| own.enabled) else {
            continue;
        };
        // PeliRun ignores a package that vanished; naming it here would only leave a stale call.
        if !store.has_version(&manifest.id, &manifest.version)? {
            continue;
        }
        exclusives += usize::from(exclusive(manifest.category.as_ref()));
        let facts = facts(settings, false);
        let context = LaunchContext {
            component_directory: root.to_path_buf(),
            settings: own.data,
            gamescope: facts.gamescope,
            monitoring: facts.monitoring,
            options: facts.options,
        };
        let context = serde_json::to_string(&context).map_err(|e| e.to_string())?;
        contexts.push((manifest.id.clone(), context));
    }
    if exclusives > 1 {
        return Err("Ative apenas um gerador de quadros por jogo.".into());
    }
    let wrapper = |wrapper: &LaunchWrapper| {
        wrapper.enabled && game_reset::frame_wrapper(&wrapper.program)
    };
    if exclusives > 0 && settings.wrappers.iter().any(wrapper) {
        return Err("Desative o outro gerador de quadros antes de iniciar este add-on.".into());
    }
    if contexts.is_empty() {
        return Ok(command);
    }
    let helper = helper()?;
    Ok(contexts
        .into_iter()
        .rev()
        .fold(command, |command, (id, context)| {
            prepend(command, &helper, root, &id, &context)
        }))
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

/// Turns the wrapper scripts written by old versions into selections, so that a missing or
/// disabled package is bypassed like any other.
pub fn migrate(settings: &mut AdvancedSettings, root: &Path) -> Result<(), String> {
    let mut keep = Vec::new();
    for wrapper in std::mem::take(&mut settings.wrappers) {
        let program = Path::new(&wrapper.program);
        if !wrapper.arguments.is_empty() || !launch::legacy_path(root, program) {
            keep.push(wrapper);
            continue;
        }
        let Some((id, mut data)) = launch::legacy_profile(root, program)? else {
            continue;
        };
        let enabled = wrapper.enabled && data["enabled"] == true;
        data["enabled"] = enabled.into();
        if enabled && data["overlay_enabled"] == true && settings.overlay_enabled.is_none() {
            settings.overlay_enabled = Some(true);
        }
        settings.addon_launch.entry(id).or_insert(Settings {
            enabled,
            group: Some(Category::FrameGeneration),
            data,
        });
    }
    settings.wrappers = keep;
    Ok(())
}
