//! Which installed integrations take part in opening a game, and what each one saved for it.
//! Everything here follows the package manifests; no integration is known by name.
mod chain;
pub use chain::{migrate, takes_part, unreadable_scripts, wrap};

use crate::{
    advanced_settings::{AdvancedSettings, LaunchWrapper, with_monitoring},
    analyzer, game_reset,
    paths::layout,
};
use peligames_addon_kit::{
    launch::{self, Settings},
    manifest::{Capability, Category, Manifest},
    native_ui::{Executable, Selection},
    registry::{Installed, State, Store},
};
use serde_json::Value;
use std::{collections::BTreeMap, io::Read, path::Path};

pub fn store(root: &Path) -> Store {
    Store {
        packages: layout::join(root, layout::ADDON_PACKAGES),
        state_file: layout::join(root, layout::ADDON_STATE),
    }
}

/// The manifest of the version the person selected.
fn manifest(addon: &Installed) -> Option<&Manifest> {
    Some(&addon.versions.get(addon.selected.as_ref()?)?.manifest)
}

/// Manifests in use, which leaves out disabled packages.
fn active(state: &State) -> impl Iterator<Item = &Manifest> {
    state.addons.values().filter(|addon| addon.enabled).filter_map(manifest)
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
pub fn exclusive(category: Option<&Category>) -> bool {
    category == Some(&Category::FrameGeneration)
}

/// Reads the choice in an add-on's answer. Nothing is assumed: a misspelled field must not turn
/// the integration off or replace its settings.
pub fn choice(answer: &Value) -> Result<Selection, String> {
    let enabled = answer["enabled"].as_bool();
    let data = answer.get("data").filter(|data| data.is_object());
    let (Some(enabled), Some(data)) = (enabled, data) else {
        return Err("O add-on enviou uma configuração de inicialização inválida.".into());
    };
    Ok(Selection { enabled, data: data.clone() })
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

fn turn_off(data: &mut Value) {
    if let Some(data) = data.as_object_mut() {
        data.insert("enabled".into(), false.into());
    }
}

/// Turns off every integration of the game, in all the formats a choice may have, and keeps what
/// each one saved.
pub fn turn_off_all(settings: &mut AdvancedSettings) {
    for own in settings.addon_launch.values_mut() {
        own.enabled = false;
        turn_off(&mut own.data);
    }
    settings.legacy_extensions.values_mut().for_each(turn_off);
    turn_off_frame_wrappers(settings);
}

fn turn_off_frame_wrappers(settings: &mut AdvancedSettings) {
    for wrapper in &mut settings.wrappers {
        wrapper.enabled &= !game_reset::frame_wrapper(&wrapper.program);
    }
}

fn turn_off_group(settings: &mut AdvancedSettings, state: &State, group: Option<&Category>) {
    turn_off_frame_wrappers(settings);
    for other in settings.addon_launch.values_mut() {
        if other.group.as_ref() == group {
            other.enabled = false;
            turn_off(&mut other.data);
        }
    }
    // Disabled packages too: enabling one again must not bring a second generator back.
    let installed = state.addons.values().filter_map(manifest);
    for other in installed.filter(|other| other.category.as_ref() == group) {
        if let Some(legacy) = settings.legacy_extensions.get_mut(&other.id) {
            turn_off(legacy);
        }
    }
}

/// Turns off what competes with `id`, which was turned on in the files of the game and has no
/// choice here. Answers their names.
pub fn turn_off_competing(
    settings: &mut AdvancedSettings,
    root: &Path,
    id: &str,
) -> Result<Vec<String>, String> {
    let state = store(root).read()?;
    let mut next = settings.clone();
    migrate(&mut next, root);
    let names = competing(&next, &state, id);
    if !names.is_empty() {
        let category = active(&state).find(|own| own.id == id).and_then(|own| own.category.as_ref());
        turn_off_group(&mut next, &state, category);
        *settings = next;
    }
    Ok(names)
}

/// Records what the integration chose for this game. Turning on a frame generator turns off the
/// others and keeps their settings. `root` is the launcher folder.
pub fn select(
    settings: &mut AdvancedSettings,
    root: &Path,
    id: &str,
    choice: Selection,
) -> Result<(), String> {
    let state = store(root).read()?;
    let chosen = active(&state)
        .find(|manifest| manifest.id == id)
        .ok_or("Ative este add-on antes de mudar a inicialização do jogo.")?;
    if !chosen.capabilities.contains(&Capability::NativeLaunch) {
        return Err("Este add-on não participa da inicialização dos jogos.".into());
    }
    let mut data = choice.data;
    data.as_object_mut()
        .ok_or("O add-on enviou uma configuração de inicialização inválida.")?
        .insert("enabled".into(), choice.enabled.into());
    let group = chosen.category.clone();
    let mut next = settings.clone();
    // An old script also carries the overlay, which must not leave together with it.
    migrate(&mut next, root);
    // Nothing tells which integration an unreadable script belongs to. It stays, turned off.
    next.wrappers.extend(
        unreadable_scripts(settings, root)
            .cloned()
            .map(|script| LaunchWrapper { enabled: false, ..script }),
    );
    if choice.enabled && exclusive(group.as_ref()) {
        turn_off_group(&mut next, &state, group.as_ref());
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

/// The frame generators a game has turned on, with the names shown to the person.
pub fn frame_generators(settings: &AdvancedSettings, state: &State) -> Vec<(String, String)> {
    active(state)
        .filter(|manifest| exclusive(manifest.category.as_ref()))
        .filter(|manifest| selection(settings, &manifest.id).is_some_and(|own| own.enabled))
        .map(|manifest| (manifest.id.clone(), manifest.name.clone()))
        .collect()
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
    let effective = with_monitoring(settings, monitoring);
    let options: Vec<String> =
        effective.options.iter().filter(|(_, on)| **on).map(|(id, _)| id.clone()).collect();
    Facts {
        gamescope: effective.gamescope.enabled(),
        monitoring: options.iter().any(|id| id == "mangohud" || id == "mangohud_env"),
        options,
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
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
