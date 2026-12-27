//! Epic Games Launcher (EGLv2) discovery and launch.

use super::{
    DiscoveredExternalGame, desktop_handler_command, launcher_identity, proton_from_prefix,
    read_bounded, read_json, safe_id,
};
use crate::document_portal;
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};

const FLATPAK_APP: &str = "com.epicgames.launcher";

/// One installation of the launcher. The native package and the Flatpak share the data layout,
/// may coexist, and never see each other's games.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpicRoot {
    pub path: PathBuf,
    pub flatpak: bool,
}

pub fn epic_roots(home: &Path) -> Vec<EpicRoot> {
    let mut native = vec![home.join(".local/share/com.epicgames.eglv2")];
    if let Some(data) = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        let path = data.join("com.epicgames.eglv2");
        if !native.contains(&path) {
            native.insert(0, path);
        }
    }
    let sandbox = home.join(".var/app").join(FLATPAK_APP);
    native
        .into_iter()
        .map(|path| EpicRoot { path, flatpak: false })
        .chain(std::iter::once(EpicRoot {
            path: sandbox.join("data/com.epicgames.eglv2"),
            flatpak: true,
        }))
        .collect()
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

/// The Flatpak replaces the `proton` of the launcher's runtimes with a script that hands the game
/// to umu-run. Such a folder holds no usable Proton; the same marks are checked by that script.
fn is_umu_stand_in(runtime: &Path) -> bool {
    runtime.join(".egl-umu-stub").exists() || runtime.join("proton.ge-orig").exists()
}

fn scan_epic_root(root: &EpicRoot) -> Vec<DiscoveredExternalGame> {
    let base = root.path.as_path();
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
            // The Flatpak records the folder as its sandbox sees it.
            .map(|p| document_portal::host_path(p).unwrap_or_else(|| p.to_path_buf()))
        else {
            continue;
        };
        let directory = directory.as_path();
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
                    .find(|p| p.join("proton").is_file() && !is_umu_stand_in(p))
                    .map(|p| p.to_string_lossy().into_owned())
            })
            .flatten();
        if !native_linux && proton.is_none() {
            proton = prefix
                .as_deref()
                .and_then(|p| proton_from_prefix(Path::new(p)))
                .filter(|p| !is_umu_stand_in(Path::new(p)));
        }
        let dir_str = directory.to_string_lossy().into_owned();
        let external_id = launcher_identity("Epic Games", &id, Some("epic"), root.flatpak);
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
            flatpak: root.flatpak,
        });
    }
    games
}

/// The data folder of the native launcher that installed the game.
pub(crate) fn epic_native_root_for(home: &Path, id: &str) -> Option<PathBuf> {
    epic_roots(home)
        .into_iter()
        .filter(|root| !root.flatpak)
        .find(|root| {
            scan_epic_root(root)
                .iter()
                .any(|game| game.app_id.as_deref() == Some(id))
        })
        .map(|root| root.path)
}

/// A folder installed by both launchers is one library entry, because the library identifies a game
/// by its folder. It stays whole with the native launcher instead of mixing data of the two.
pub fn epic(home: &Path) -> Vec<DiscoveredExternalGame> {
    let mut games: Vec<DiscoveredExternalGame> = Vec::new();
    for root in epic_roots(home) {
        for game in scan_epic_root(&root) {
            if !games
                .iter()
                .any(|known| known.external_id == game.external_id || same_folder(known, &game))
            {
                games.push(game);
            }
        }
    }
    games
}

fn same_folder(left: &DiscoveredExternalGame, right: &DiscoveredExternalGame) -> bool {
    left.path == right.path
        || Path::new(&left.path)
            .canonicalize()
            .is_ok_and(|path| Path::new(&right.path).canonicalize().is_ok_and(|other| path == other))
}

pub fn epic_launch_uri(id: &str) -> Result<String, String> {
    epic_parts(id)?;
    Ok(format!(
        "com.epicgames.launcher://apps/{}?action=launch&silent=true",
        urlencoding::encode(id)
    ))
}

pub fn epic_command(
    home: &Path,
    id: &str,
    flatpak: bool,
) -> Result<(String, Vec<String>), String> {
    let uri = epic_launch_uri(id)?;
    if flatpak {
        return Ok(("flatpak".into(), vec!["run".into(), FLATPAK_APP.into(), uri]));
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document_portal::Shared;

    const DATA: &str = ".var/app/com.epicgames.launcher/data/com.epicgames.eglv2";
    const NATIVE: &str = ".local/share/com.epicgames.eglv2";

    struct Home(PathBuf);
    impl Home {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("peligames-epic-{}", uuid::Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn game_folder(home: &Path, name: &str) -> PathBuf {
        let folder = home.join("Games").join(name);
        write(&folder.join("Binaries/Win64/Game.exe"), "MZ");
        folder
    }

    /// The journal opens with a header and appends the state of each installation.
    fn record(root: &Path, installations: &[(&str, &Path)]) {
        let mut lines = vec![r#"{"version":1,"entries":1,"writtenAt":"2026-11-16T00:00:00Z"}"#.into()];
        for (artifact, folder) in installations {
            for complete in [false, true] {
                lines.push(
                    serde_json::json!({
                        "installationId": format!("install-{artifact}"),
                        "namespace": "space",
                        "itemId": format!("item-{artifact}"),
                        "artifactId": artifact,
                        "platform": "Windows",
                        "complete": complete,
                        "dir": folder,
                        "launchExecutable": "Binaries/Win64/Game.exe",
                    })
                    .to_string(),
                );
            }
        }
        lines.push(r#"{"installationId":"install-removed","deleted":true}"#.into());
        write(&root.join("installations.jsonl"), &lines.join("\n"));
    }

    #[test]
    fn flatpak_games_use_the_real_folder_and_the_proton_umu_ran() {
        let home = Home::new();
        let root = home.path().join(DATA);
        let folder = game_folder(home.path(), "Fixture");
        let shared = Shared::new(&folder);
        record(&root, &[("fixture", shared.path())]);
        write(
            &root.join("cache/prod/catalog-cache.json"),
            r#"{"items":{"item-fixture":{"item":{"title":"Fixture Game"}}}}"#,
        );
        let stub = root.join("compat/runtime/GE-Proton10-1");
        write(&stub.join("proton"), "#!/bin/bash\n# egl-umu-shim\n");
        write(&stub.join(".egl-umu-stub"), "");
        write(&root.join("compat/runtime/pin-cache.json"), r#"{"version":"GE-Proton10-1"}"#);

        let games = epic(home.path());
        assert_eq!(games.len(), 1, "{games:?}");
        let game = &games[0];
        assert_eq!(game.name, "Fixture Game");
        assert_eq!(Path::new(&game.path), folder);
        assert_eq!(Path::new(&game.directory), folder);
        assert_eq!(
            game.executable.as_deref().map(Path::new),
            Some(folder.join("Binaries/Win64/Game.exe").canonicalize().unwrap().as_path())
        );
        assert!(game.flatpak);
        assert_eq!(
            game.external_id,
            "Epic Games:flatpak:epic:space:item-fixture:fixture"
        );
        // Never started: no prefix yet, and the stand-in is not offered as a Proton.
        assert_eq!((&game.prefix, &game.proton), (&None, &None));

        let compat = root.join("compat/compatdata/fixture");
        let proton = root.join("compat/umu/Steam/compatibilitytools.d/UMU-Proton-1");
        fs::create_dir_all(compat.join("pfx")).unwrap();
        fs::create_dir_all(proton.join("files/share/fonts")).unwrap();
        write(&proton.join("proton"), "#!/usr/bin/env python3\n");
        write(
            &compat.join("config_info"),
            &format!("UMU-1\n{0}/files/share/fonts/\n{0}/files/lib/\n", proton.display()),
        );
        let game = epic(home.path()).remove(0);
        assert_eq!(game.prefix.map(PathBuf::from), Some(compat.join("pfx")));
        assert_eq!(
            game.proton.map(PathBuf::from),
            Some(proton.canonicalize().unwrap())
        );
    }

    #[test]
    fn both_installations_coexist_and_a_shared_folder_stays_with_the_native_one() {
        let home = Home::new();
        let (one, two, both) = (
            game_folder(home.path(), "One"),
            game_folder(home.path(), "Two"),
            game_folder(home.path(), "Both"),
        );
        let shared = Shared::new(&both);
        record(&home.path().join(NATIVE), &[("game", &one), ("both", &both)]);
        record(&home.path().join(DATA), &[("game", &two), ("both", shared.path())]);

        let mut found: Vec<_> = epic(home.path())
            .into_iter()
            .map(|game| (game.external_id, PathBuf::from(game.path)))
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                ("Epic Games:flatpak:epic:space:item-game:game".into(), two),
                ("Epic Games:native:epic:space:item-both:both".into(), both),
                ("Epic Games:native:epic:space:item-game:game".into(), one),
            ]
        );
        assert_eq!(
            epic_native_root_for(home.path(), "space:item-game:game"),
            Some(home.path().join(NATIVE))
        );
    }
}
