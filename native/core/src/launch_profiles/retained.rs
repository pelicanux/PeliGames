//! The part of a command that this builder cannot rebuild: the overlay runner, in a build that
//! does not carry the overlay, such as an add-on service.
use super::profile::{MARKER, Profile};
use crate::game_overlay::RUNNER;
use std::{collections::BTreeMap, path::Path};

const OVERLAY_ROOT: &str = "PELI_OVERLAY_CONFIG_ROOT";

/// Refreshing a profile keeps the overlay that already worked, unless its files are gone.
pub(super) fn keep_overlay(
    previous: &Profile,
    command: &mut Vec<String>,
    environment: &mut BTreeMap<String, Option<String>>,
) {
    let runner = previous.command.iter().find(|word| {
        let path = Path::new(word.as_str());
        path.file_name().is_some_and(|name| name == RUNNER) && path.is_file()
    });
    let Some(runner) = runner else {
        return;
    };
    if let Some(marker) = command.iter().position(|word| word == MARKER) {
        command.splice(marker..marker, [runner.clone(), "--".into()]);
    }
    // Flatpak Steam reads a copy of the overlay beside its own PeliRun.
    if let Some(root) = previous.environment.get(OVERLAY_ROOT).filter(|root| root.is_some()) {
        environment.insert(OVERLAY_ROOT.into(), root.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runner_stays_next_to_the_game_until_its_files_are_gone() {
        let base =
            std::env::temp_dir().join(format!("peligames-retained-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&base).unwrap();
        let runner = base.join(RUNNER);
        std::fs::write(&runner, b"#!/bin/sh\n").unwrap();
        let runner = runner.to_string_lossy().into_owned();
        let previous = Profile {
            version: 2,
            app_id: 0,
            id: Some("example".into()),
            installation: Some("/games/example".into()),
            command: vec!["old-tool".into(), runner.clone(), "--".into(), MARKER.into()],
            environment: BTreeMap::from([(OVERLAY_ROOT.into(), Some("/sandbox".into()))]),
            extra_args: Vec::new(),
            source: serde_json::json!({}),
            steam_proton: None,
        };
        let refresh = || {
            let mut command = vec!["tool".to_string(), MARKER.into()];
            let mut environment = BTreeMap::new();
            keep_overlay(&previous, &mut command, &mut environment);
            (command, environment)
        };
        let (command, environment) = refresh();
        assert_eq!(command, ["tool", &runner, "--", MARKER]);
        assert_eq!(environment[OVERLAY_ROOT].as_deref(), Some("/sandbox"));

        // A runner removed from disk would stop the game from opening.
        std::fs::remove_dir_all(&base).unwrap();
        let (command, environment) = refresh();
        assert_eq!(command, ["tool", MARKER]);
        assert!(environment.is_empty());
    }
}
