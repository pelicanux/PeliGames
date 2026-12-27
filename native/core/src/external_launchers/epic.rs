//! Epic Games Launcher (EGLv2) discovery and launch.

use super::{
    DiscoveredExternalGame, desktop_handler_command, launcher_identity, proton_from_prefix,
    read_bounded, read_json, safe_id,
};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

pub fn epic_roots(home: &Path) -> Vec<PathBuf> {
    let mut roots = vec![home.join(".local/share/com.epicgames.eglv2")];
    if let Some(data) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        let path = data.join("com.epicgames.eglv2");
        if !roots.contains(&path) {
            roots.insert(0, path);
        }
    }
    roots
}

pub fn epic_parts(id: &str) -> Result<(&str, &str, &str), String> {
    let pieces: Vec<_> = id.split(':').collect();
    match pieces.as_slice() {
        [namespace, item, artifact] if pieces.iter().all(|v| safe_id(v)) => {
            Ok((namespace, item, artifact))
        }
        _ => Err("Identificação Epic inválida.".into()),
    }
}

pub fn epic_installations(text: &str) -> Vec<serde_json::Value> {
    let mut latest = BTreeMap::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let Some(id) = value["installationId"].as_str().filter(|id| safe_id(id)) else {
            continue;
        };
        latest.insert(id.to_string(), value);
    }
    latest
        .into_values()
        .filter(|v| v["complete"] == true && v["deleted"] != true)
        .collect()
}

fn epic_executable(root: &Path, entry: &serde_json::Value) -> Option<String> {
    let relative = entry["launchExecutable"].as_str()?.replace('\\', "/");
    let relative = Path::new(&relative);
    if relative
        .components()
        .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    let path = root.join(relative).canonicalize().ok()?;
    (path.is_file() && path.starts_with(root.canonicalize().ok()?))
        .then(|| path.to_string_lossy().into_owned())
}

fn scan_epic_root(base: &Path) -> Vec<DiscoveredExternalGame> {
    let Some(text) = read_bounded(&base.join("installations.jsonl")) else {
        return Vec::new();
    };
    let catalog = read_json(&base.join("cache/prod/catalog-cache.json")).unwrap_or_default();
    let mut games = Vec::new();
    for entry in epic_installations(&text) {
        let Some(directory) = entry["dir"]
            .as_str()
            .map(Path::new)
            .filter(|p| p.is_absolute() && p.is_dir())
        else {
            continue;
        };
        let (Some(namespace), Some(item), Some(artifact)) = (
            entry["namespace"].as_str(),
            entry["itemId"].as_str(),
            entry["artifactId"].as_str(),
        ) else {
            continue;
        };
        let id = format!("{namespace}:{item}:{artifact}");
        if epic_parts(&id).is_err() {
            continue;
        }
        let metadata = &catalog["items"][item]["item"];
        let name = metadata["title"]
            .as_str()
            .filter(|v| !v.trim().is_empty())
            .or_else(|| directory.file_name().and_then(|n| n.to_str()))
            .unwrap_or(artifact)
            .to_string();
        let cover = metadata["keyImages"]
            .as_array()
            .and_then(|images| {
                [
                    "DieselGameBoxTall",
                    "OfferImageTall",
                    "Thumbnail",
                    "DieselGameBox",
                ]
                .into_iter()
                .find_map(|kind| {
                    images
                        .iter()
                        .find(|v| v["type"] == kind)
                        .and_then(|v| v["url"].as_str())
                })
            })
            .filter(|url| url.starts_with("https://"))
            .map(str::to_owned);
        let native_linux = entry["platform"]
            .as_str()
            .is_some_and(|p| p.eq_ignore_ascii_case("linux"));
        let compat = base.join("compat/compatdata").join(artifact);
        let prefix = (!native_linux)
            .then(|| compat.join("pfx"))
            .filter(|p| p.is_dir())
            .map(|p| p.to_string_lossy().into_owned());
        let pinned = read_json(&base.join("compat/runtime/pin-cache.json"))
            .and_then(|v| v["version"].as_str().map(str::to_owned));
        let mut proton = (!native_linux)
            .then(|| {
                [read_bounded(&compat.join("version")), pinned]
                    .into_iter()
                    .flatten()
                    .map(|version| version.trim().to_owned())
                    .filter(|v| safe_id(v))
                    .map(|v| base.join("compat/runtime").join(v))
                    .find(|p| p.join("proton").is_file())
                    .map(|p| p.to_string_lossy().into_owned())
            })
            .flatten();
        if !native_linux && proton.is_none() {
            proton = prefix.as_deref().and_then(|p| proton_from_prefix(Path::new(p)));
        }
        let dir_str = directory.to_string_lossy().into_owned();
        let external_id = launcher_identity("Epic Games", &id, Some("epic"), false);
        games.push(DiscoveredExternalGame {
            name,
            path: dir_str.clone(),
            directory: dir_str,
            launcher: "Epic Games".into(),
            app_id: Some(id),
            cover_url: cover,
            native_linux,
            prefix,
            proton,
            executable: epic_executable(directory, &entry),
            external_id,
            external_store: Some("epic".into()),
            flatpak: false,
        });
    }
    games
}

pub(crate) fn epic_root_for(home:&Path,id:&str)->Option<PathBuf> {
    epic_roots(home).into_iter().find(|root|scan_epic_root(root).iter().any(|game|game.app_id.as_deref()==Some(id)))
}

pub fn epic(home: &Path) -> Vec<DiscoveredExternalGame> {
    let mut games: Vec<DiscoveredExternalGame> = Vec::new();
    for root in epic_roots(home) {
        for game in scan_epic_root(&root) {
            if !games.iter().any(|known| known.external_id == game.external_id) {
                games.push(game);
            }
        }
    }
    games
}

pub fn epic_launch_uri(id: &str) -> Result<String, String> {
    epic_parts(id)?;
    Ok(format!(
        "com.epicgames.launcher://apps/{}?action=launch&silent=true",
        urlencoding::encode(id)
    ))
}

pub fn epic_command(home: &Path, id: &str) -> Result<(String, Vec<String>), String> {
    let uri = epic_launch_uri(id)?;
    for name in ["EpicGamesLauncher", "epic-games-launcher"] {
        if std::env::var_os("PATH")
            .is_some_and(|value| std::env::split_paths(&value).any(|dir| dir.join(name).is_file()))
        {
            return Ok((name.into(), vec![uri]));
        }
    }
    if let Some(command) =
        desktop_handler_command(home, "x-scheme-handler/com.epicgames.launcher", &uri)
    {
        return Ok(command);
    }
    for folder in [
        home.join("Applications"),
        home.join("Desktop"),
        home.join("Downloads"),
    ] {
        let Ok(files) = fs::read_dir(folder) else {
            continue;
        };
        let mut paths: Vec<_> = files
            .flatten()
            .map(|f| f.path())
            .filter(|p| {
                p.is_file()
                    && p.file_name().is_some_and(|v| {
                        let name = v.to_string_lossy().to_ascii_lowercase();
                        name.starts_with("epicgameslauncher") && name.ends_with(".appimage")
                    })
            })
            .collect();
        paths.sort();
        if let Some(path) = paths.pop() {
            return Ok((path.to_string_lossy().into_owned(), vec![uri]));
        }
    }
    Err("Epic Games Launcher não encontrado. Integre o AppImage ao menu de aplicativos ou coloque-o em Applications, Desktop ou Downloads.".into())
}
