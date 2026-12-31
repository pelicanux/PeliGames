//! Games the Epic Games Launcher installed, from its install manifests (it creates no Start Menu
//! entry, and a desktop shortcut only on request). They open through the launcher's address, as
//! its own shortcuts do.
use super::{
    Shortcut, read, resolve,
    stores::{StoreGame, folder},
};
use std::{fs, path::Path};

const MANIFESTS: &str = "drive_c/ProgramData/Epic/EpicGamesLauncher/Data/Manifests";

pub(super) fn games(prefix: &Path) -> Vec<StoreGame> {
    let Ok(entries) = fs::read_dir(prefix.join(MANIFESTS)) else { return Vec::new() };
    entries.flatten().take(2000).filter_map(|entry| game(prefix, &entry.path())).collect()
}

fn game(prefix: &Path, file: &Path) -> Option<StoreGame> {
    if !file.extension()?.eq_ignore_ascii_case("item") {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&read(file, 1_048_576)?).ok()?;
    if value["bIsIncompleteInstall"].as_bool() == Some(true) {
        return None;
    }
    let text = |key: &str| value[key].as_str().map(str::trim).filter(|text| !text.is_empty());
    let encode = |text: &str| {
        let safe = text.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
        safe.then(|| text.to_string())
    };
    // Add-ons and tools without a program of their own are not games.
    let (name, app) = (text("DisplayName")?, encode(text("AppName")?)?);
    let (location, program) = (text("InstallLocation")?, text("LaunchExecutable")?);
    let ids = text("CatalogNamespace").and_then(encode).zip(text("CatalogItemId").and_then(encode));
    let id = match ids {
        Some((namespace, item)) => format!("{namespace}%3A{item}%3A{app}"),
        None => app.clone(),
    };
    let place = location.trim_end_matches(['\\', '/']);
    Some(StoreGame {
        folder: folder(prefix, location)?,
        shortcut: Shortcut {
            file: file.into(),
            label: name.chars().take(120).collect(),
            target: None,
            arguments: Vec::new(),
            url: Some(format!("com.epicgames.launcher://apps/{id}?action=launch&silent=true")),
            icon: resolve(prefix, &format!("{place}\\{}", program.replace('/', "\\"))),
        },
        mark: app,
    })
}
