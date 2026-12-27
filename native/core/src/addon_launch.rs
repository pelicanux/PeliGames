//! Which installed integrations take part in opening a game, and what each one saved for it.
//! Everything here follows the package manifests; no integration is known by name.
mod chain;
pub use chain::{migrate, wrap};

use crate::{
    advanced_settings::AdvancedSettings,
    analyzer, game_reset,
    paths::layout,
};
use peligames_addon_kit::{
    launch::{self, Settings},
    manifest::{Capability, Category, Manifest},
    native_ui::{Executable, Selection},
    registry::{State, Store},
};
use std::{collections::BTreeMap, io::Read, path::Path};

pub fn store(root: &Path) -> Store {
    Store {
        packages: layout::join(root, layout::ADDON_PACKAGES),
        state_file: layout::join(root, layout::ADDON_STATE),
    }
}

/// Manifests in use: enabled packages, in the version the person selected.
fn active(state: &State) -> impl Iterator<Item = &Manifest> {
    state
        .addons
        .values()
        .filter(|addon| addon.enabled)
        .filter_map(|addon| addon.versions.get(addon.selected.as_ref()?))
        .map(|version| &version.manifest)
}

fn launchers(state: &State) -> impl Iterator<Item = &Manifest> {
    active(state).filter(|manifest| manifest.capabilities.contains(&Capability::NativeLaunch))
}

/// Integrations that can take part in a launch, with their versions. Commands saved in profiles
/// depend on this and on nothing else in the store.
pub fn integrations(state: &State) -> BTreeMap<String, String> {
    launchers(state)
        .map(|manifest| (manifest.id.clone(), manifest.version.clone()))
        .collect()
}

/// Only one frame generator can run in a game; other categories may be combined.
fn exclusive(category: Option<&Category>) -> bool {
    category == Some(&Category::FrameGeneration)
}

/// What the game has saved for an integration, including the format of older versions.
pub fn selection(settings: &AdvancedSettings, id: &str) -> Option<Selection> {
    if let Some(own) = settings.addon_launch.get(id) {
        return Some(Selection {
            enabled: own.enabled,
            data: own.data.clone(),
        });
    }
    let legacy = settings.legacy_extensions.get(id)?;
    Some(Selection {
        enabled: legacy.get("enabled")?.as_bool()?,
        data: legacy.clone(),
    })
}

fn turn_off(data: &mut serde_json::Value) {
    if let Some(data) = data.as_object_mut() {
        data.insert("enabled".into(), false.into());
    }
}

/// Records what the integration chose for this game. Turning on a frame generator turns off the
/// others and keeps their settings.
pub fn select(
    settings: &mut AdvancedSettings,
    state: &State,
    id: &str,
    choice: Selection,
) -> Result<(), String> {
    let manifest = active(state)
        .find(|manifest| manifest.id == id)
        .ok_or("Ative este add-on antes de mudar a inicialização do jogo.")?;
    if !manifest.capabilities.contains(&Capability::NativeLaunch) {
        return Err("Este add-on não participa da inicialização dos jogos.".into());
    }
    let mut data = choice.data;
    data.as_object_mut()
        .ok_or("O add-on enviou uma configuração de inicialização inválida.")?
        .insert("enabled".into(), choice.enabled.into());
    let group = manifest.category.clone();
    let mut next = settings.clone();
    if choice.enabled && exclusive(group.as_ref()) {
        for wrapper in &mut next.wrappers {
            wrapper.enabled &= !game_reset::frame_wrapper(&wrapper.program);
        }
        for other in next.addon_launch.values_mut() {
            if other.group == group {
                other.enabled = false;
                turn_off(&mut other.data);
            }
        }
        for other in active(state).filter(|other| other.category == group) {
            if let Some(legacy) = next.legacy_extensions.get_mut(&other.id) {
                turn_off(legacy);
            }
        }
    }
    next.legacy_extensions.remove(id);
    next.addon_launch.insert(
        id.into(),
        Settings {
            enabled: choice.enabled,
            group,
            data,
        },
    );
    launch::validate(&next.addon_launch)?;
    *settings = next;
    Ok(())
}

/// Names of what turning on `id` would turn off.
pub fn competing(settings: &AdvancedSettings, state: &State, id: &str) -> Vec<String> {
    let category = active(state)
        .find(|manifest| manifest.id == id)
        .and_then(|manifest| manifest.category.as_ref());
    if !exclusive(category) {
        return Vec::new();
    }
    let mut names: Vec<String> = launchers(state)
        .filter(|other| other.id != id && other.category.as_ref() == category)
        .filter(|other| selection(settings, &other.id).is_some_and(|own| own.enabled))
        .map(|other| other.name.clone())
        .collect();
    names.extend(
        settings
            .wrappers
            .iter()
            .filter(|wrapper| wrapper.enabled && game_reset::frame_wrapper(&wrapper.program))
            .filter_map(|wrapper| Path::new(&wrapper.program).file_stem())
            .map(|name| name.to_string_lossy().into_owned()),
    );
    names
}

/// The rest of the game's launch settings that an integration may need to refuse or adapt to.
pub struct Facts {
    pub gamescope: bool,
    pub monitoring: bool,
    pub options: Vec<String>,
}

/// `monitoring` is the global MangoHud switch, which each game can override.
pub fn facts(settings: &AdvancedSettings, monitoring: bool) -> Facts {
    Facts {
        gamescope: settings.gamescope.enabled(),
        monitoring: settings.mangohud_enabled.unwrap_or(monitoring)
            || settings.mangohud_fps_limit.unwrap_or(0) > 0
            || settings.background_fps.is_some()
            || (settings.mangohud_enabled != Some(false)
                && ["mangohud", "mangohud_env"]
                    .iter()
                    .any(|id| settings.options.get(*id) == Some(&true))),
        options: settings
            .options
            .iter()
            .filter(|(_, on)| **on)
            .map(|(id, _)| id.clone())
            .collect(),
    }
}

/// Reads only the header; an unreadable file gives no answer.
pub fn executable(path: &Path) -> Executable {
    let mut magic = [0; 2];
    let windows = std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut magic))
        .is_ok()
        && &magic == b"MZ";
    let bits = match analyzer::analyze_pe_header(path).as_deref() {
        Some("32-bits") => Some(32),
        Some("64-bits") => Some(64),
        _ => None,
    };
    Executable { bits, windows }
}

#[cfg(test)]
mod tests;
