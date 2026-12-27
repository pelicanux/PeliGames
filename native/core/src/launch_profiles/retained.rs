//! Command parts that this builder cannot rebuild: the add-on chain and, in a build that does not
//! carry the overlay, its runner.
//! Refreshing a profile keeps them while the game still selects them, instead of dropping what
//! already worked.
use super::profile::{MARKER, Profile};
use crate::{advanced_settings::AdvancedSettings, game_overlay::RUNNER};
use std::{collections::BTreeMap, path::Path};

/// `<pelirun> --addon <id> <root> <host version> <context> --`
const ADDON_WORDS: usize = 7;
const OVERLAY_ROOT: &str = "PELI_OVERLAY_CONFIG_ROOT";
type Environment = BTreeMap<String, Option<String>>;

#[derive(Default)]
pub(super) struct Retained {
    addons: Vec<String>,
    overlay: Option<Overlay>,
}
struct Overlay {
    runner: String,
    /// Flatpak Steam reads a copy of the overlay beside its own PeliRun.
    root: Option<String>,
}

fn selected(settings: &AdvancedSettings, id: &str, context: &serde_json::Value) -> bool {
    if let Some(own) = settings.addon_launch.get(id) {
        return own.enabled;
    }
    if let Some(legacy) = settings.legacy_extensions.get(id) {
        return legacy["enabled"] == true;
    }
    legacy_script(context).is_some_and(|script| {
        settings
            .wrappers
            .iter()
            .any(|wrapper| wrapper.enabled && wrapper.program == script)
    })
}

/// The wrapper script that this add-on call replaced.
fn legacy_script(context: &serde_json::Value) -> Option<&str> {
    context["settings"]["legacy_profile"].as_str()
}

/// Finds the parts worth keeping and removes from `settings` what they already cover.
/// `inherited` is `game_overlay::inherited` and `rebuilt` tells that this build installs the
/// overlay itself.
pub(super) fn take(
    previous: Option<&Profile>,
    settings: &mut AdvancedSettings,
    inherited: bool,
    rebuilt: bool,
) -> Retained {
    let mut retained = Retained::default();
    let Some(previous) = previous else {
        return retained;
    };
    let mut scripts = Vec::new();
    let mut overlay = settings.overlay_enabled;
    let mut words = previous.command.as_slice();
    while words.len() > ADDON_WORDS && words[1] == "--addon" && words[ADDON_WORDS - 1] == "--" {
        let (call, rest) = words.split_at(ADDON_WORDS);
        words = rest;
        let context = serde_json::from_str(&call[5]).unwrap_or_default();
        if !selected(settings, &call[2], &context) {
            continue;
        }
        retained.addons.extend_from_slice(call);
        scripts.extend(legacy_script(&context).map(str::to_owned));
    }
    // A script that stays in the command loads the overlay by itself.
    if inherited && !scripts.is_empty() {
        overlay = Some(true);
    }
    settings
        .wrappers
        .retain(|wrapper| !scripts.contains(&wrapper.program));
    if overlay == Some(true) && rebuilt {
        settings.overlay_enabled = overlay;
    } else if overlay == Some(true) {
        retained.overlay = words
            .iter()
            .find(|word| {
                let path = Path::new(word.as_str());
                path.file_name().is_some_and(|name| name == RUNNER) && path.is_file()
            })
            .map(|runner| Overlay {
                runner: runner.clone(),
                root: previous.environment.get(OVERLAY_ROOT).cloned().flatten(),
            });
        if retained.overlay.is_some() {
            settings.overlay_enabled = overlay;
        }
    }
    retained
}

impl Retained {
    pub(super) fn restore(self, command: &mut Vec<String>, environment: &mut Environment) {
        let mut result = self.addons;
        if let Some(overlay) = self.overlay {
            if let Some(marker) = command.iter().position(|word| word == MARKER) {
                command.splice(marker..marker, [overlay.runner, "--".into()]);
            }
            if overlay.root.is_some() {
                environment.insert(OVERLAY_ROOT.into(), overlay.root);
            }
        }
        result.append(command);
        *command = result;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn previous(command: Vec<String>) -> Profile {
        Profile {
            version: 2,
            app_id: 0,
            id: Some("example".into()),
            installation: Some("/games/example".into()),
            command,
            environment: Default::default(),
            extra_args: Vec::new(),
            source: json!({}),
            steam_proton: None,
        }
    }

    fn restored(
        profile: &Profile,
        settings: &mut AdvancedSettings,
        command: &[&str],
    ) -> Vec<String> {
        let mut command = command.iter().map(|word| word.to_string()).collect();
        take(Some(profile), settings, false, false).restore(&mut command, &mut Default::default());
        command
    }

    fn call(id: &str, settings: serde_json::Value) -> Vec<String> {
        let context = json!({"settings": settings}).to_string();
        ["/data/pelirun", "--addon", id, "/config", "0.5.5", &context, "--"]
            .map(String::from)
            .to_vec()
    }

    #[test]
    fn a_refresh_keeps_only_the_integrations_the_game_still_selects() {
        let base =
            std::env::temp_dir().join(format!("peligames-retained-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&base).unwrap();
        let runner = base.join(RUNNER);
        std::fs::write(&runner, b"#!/bin/sh\n").unwrap();
        let runner = runner.to_string_lossy().into_owned();
        let command = [
            call("first", json!({"multiplier": 2})),
            call("second", json!({})),
            vec![runner.clone(), "--".into(), MARKER.into()],
        ]
        .concat();
        let profile = previous(command);
        let mut settings: AdvancedSettings = serde_json::from_value(json!({
            "schema_version": 2,
            "overlay_enabled": true,
            "addon_launch": {
                "first": {"enabled": true, "group": null, "data": {}},
                "second": {"enabled": false, "group": null, "data": {}},
            },
        }))
        .unwrap();
        let next = restored(&profile, &mut settings, &["tool", MARKER]);
        let expected = [
            call("first", json!({"multiplier": 2})),
            vec!["tool".into(), runner.clone(), "--".into(), MARKER.into()],
        ]
        .concat();
        assert_eq!(next, expected);

        // A runner removed from disk would stop the game from opening.
        std::fs::remove_dir_all(&base).unwrap();
        settings.addon_launch.clear();
        let next = restored(&profile, &mut settings, &[MARKER]);
        assert_eq!(next, [MARKER]);
    }

    #[test]
    fn a_build_with_the_overlay_replaces_the_runner_and_keeps_the_old_choice() {
        let script = "/config/components/FrameGeneration/profiles/example.sh";
        let command = [
            call("first", json!({"legacy_profile": script})),
            vec!["/old/peligames-overlay-run".into(), "--".into(), MARKER.into()],
        ]
        .concat();
        let mut settings: AdvancedSettings = serde_json::from_value(json!({
            "schema_version": 2,
            "wrappers": [{"program": script, "arguments": "", "enabled": true}],
        }))
        .unwrap();
        let retained = take(Some(&previous(command)), &mut settings, true, true);
        assert_eq!(settings.overlay_enabled, Some(true));
        assert!(retained.overlay.is_none());
        assert_eq!(retained.addons.len(), ADDON_WORDS);
    }

    #[test]
    fn an_old_wrapper_script_is_not_applied_twice() {
        let script = "/config/components/FrameGeneration/profiles/example.sh";
        let command = [
            call("first", json!({"legacy_profile": script})),
            vec![MARKER.into()],
        ]
        .concat();
        let profile = previous(command.clone());
        let mut settings: AdvancedSettings = serde_json::from_value(json!({
            "schema_version": 2,
            "wrappers": [
                {"program": script, "arguments": "", "enabled": true},
                {"program": "/usr/bin/other", "arguments": "", "enabled": true},
            ],
        }))
        .unwrap();
        let next = restored(&profile, &mut settings, &[MARKER]);
        assert_eq!(next, command);
        assert_eq!(settings.wrappers.len(), 1);
        assert_eq!(settings.wrappers[0].program, "/usr/bin/other");

        // Turning the script off drops the call it became.
        settings.wrappers.clear();
        let next = restored(&profile, &mut settings, &[MARKER]);
        assert_eq!(next, [MARKER]);
    }
}
