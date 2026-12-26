//! Read-only discovery and launch connectors for external Linux launchers
//! (Heroic, Epic Games EGLv2, Lutris, Faugus, and Bottles).

use crate::{
    advanced_settings::{AdvancedSettings, configured_launch_command, parse_custom_launch_options, wrapper_args},
    execution::find_umu_at,
    installation_validation::validate_proton,
    mangohud_config,
};
use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsStr,
    fs,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscoveredExternalGame {
    pub name: String,
    pub path: String,
    pub directory: String,
    pub launcher: String,
    pub app_id: Option<String>,
    pub cover_url: Option<String>,
    pub native_linux: bool,
    pub prefix: Option<String>,
    pub proton: Option<String>,
    pub executable: Option<String>,
    pub external_id: String,
    pub external_store: Option<String>,
    pub flatpak: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LaunchTarget<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub directory: Option<&'a str>,
    pub launcher: &'a str,
    pub app_id: Option<&'a str>,
    pub native_linux: bool,
    pub prefix: Option<&'a str>,
    pub proton: Option<&'a str>,
    pub external_id: Option<&'a str>,
    pub external_store: Option<&'a str>,
    pub flatpak: bool,
}

use crate::external_settings::SavedExternalSettings;

fn read_bounded(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    (meta.is_file() && meta.len() <= 32 * 1024 * 1024)
        .then(|| fs::read_to_string(path).ok())
        .flatten()
}

fn read_json(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&read_bounded(path)?).ok()
}

fn existing_dir(path: &str) -> Option<String> {
    let trimmed = path.trim();
    (!trimmed.is_empty() && Path::new(trimmed).is_dir()).then(|| trimmed.to_string())
}

fn proton_dir(path: &Path) -> Option<String> {
    path.join("proton")
        .is_file()
        .then(|| path.canonicalize().ok())
        .flatten()
        .map(|resolved| resolved.to_string_lossy().into_owned())
}

pub fn safe_id(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value.len() <= 200
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

pub fn launcher_identity(launcher: &str, id: &str, external_store: Option<&str>, flatpak: bool) -> String {
    let store = external_store.unwrap_or_default();
    let scope = if flatpak { "flatpak" } else { "native" };
    format!("{launcher}:{scope}:{store}:{id}")
}

/// Resolves a runner name against launcher-local roots, Steam `compatibilitytools.d`, and PeliGames runners.
fn named_proton(home: &Path, extra_roots: &[PathBuf], name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
        return None;
    }
    let mut roots = extra_roots.to_vec();
    roots.extend([
        home.join(".local/share/Steam/compatibilitytools.d"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/compatibilitytools.d"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d"),
        home.join(".steam/steam/compatibilitytools.d"),
        home.join(".local/share/compatibilitytools.d"),
        home.join(".local/share/PeliGames/protons"),
        home.join(".config/PeliGames/runners/proton"),
    ]);
    roots
        .into_iter()
        .find_map(|root| proton_dir(&root.join(name)))
}

/// Reads the Proton path recorded in a Wine/Proton prefix's `config_info` when present.
pub fn proton_from_prefix(prefix: &Path) -> Option<String> {
    let candidate = [prefix.join("config_info"), prefix.parent()?.join("config_info")]
        .into_iter()
        .find(|p| p.is_file())?;
    let text = read_bounded(&candidate)?;
    for line in text.lines().take(6) {
        let trimmed = line.trim();
        let path = Path::new(trimmed);
        if !path.is_absolute() {
            continue;
        }
        if let Some(found) = proton_dir(path) {
            return Some(found);
        }
        if let Some(parent) = path.parent()
            && let Some(found) = proton_dir(parent)
        {
            return Some(found);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Minimal pure-Rust indentation-based YAML mapping reader for Lutris & Bottles
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct YamlNode {
    scalar: Option<String>,
    map: Vec<(String, YamlNode)>,
}

impl YamlNode {
    fn get(&self, key: &str) -> Option<&YamlNode> {
        self.map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    fn text(&self, path: &[&str]) -> Option<&str> {
        let mut current = self;
        for part in path {
            current = current.get(part)?;
        }
        current.scalar.as_deref().filter(|s| !s.is_empty())
    }

    fn entries(&self) -> &[(String, YamlNode)] {
        &self.map
    }
}

fn strip_yaml_comment(line: &str) -> &str {
    let mut in_single = false;
    let mut in_double = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
        } else if in_double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
        } else {
            if b == b'\'' {
                in_single = true;
            } else if b == b'"' {
                in_double = true;
            } else if b == b'#' && (i == 0 || bytes[i - 1].is_ascii_whitespace()) {
                return &line[..i];
            }
        }
        i += 1;
    }
    line
}

fn unquote_yaml(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        return s[1..s.len() - 1].replace("''", "'");
    }
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('\\') => out.push('\\'),
                    Some('"') => out.push('"'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        return out;
    }
    if matches!(s, "null" | "~" | "Null" | "NULL") {
        return String::new();
    }
    s.to_string()
}

fn split_yaml_key_value(trimmed: &str) -> Option<(String, Option<String>)> {
    if trimmed.starts_with("- ") || trimmed == "-" || trimmed == "---" || trimmed == "..." {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if in_single {
            if b == b'\'' {
                if bytes.get(i + 1) == Some(&b'\'') {
                    i += 2;
                    continue;
                }
                in_single = false;
            }
        } else if in_double {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_double = false;
            }
        } else if b == b'\'' {
            in_single = true;
        } else if b == b'"' {
            in_double = true;
        } else if b == b':' {
            let next = bytes.get(i + 1).copied();
            if next.is_none() || next.is_some_and(|c| c.is_ascii_whitespace()) {
                let key = unquote_yaml(&trimmed[..i]);
                if key.is_empty() {
                    return None;
                }
                let rest = trimmed[i + 1..].trim();
                let val = if rest.is_empty() {
                    None
                } else {
                    Some(unquote_yaml(rest))
                };
                return Some((key, val));
            }
        }
        i += 1;
    }
    None
}

fn parse_yaml_block(lines: &[(usize, &str)], idx: &mut usize, min_indent: usize) -> Vec<(String, YamlNode)> {
    let mut entries: Vec<(String, YamlNode)> = Vec::new();
    let mut expected_indent: Option<usize> = None;

    while *idx < lines.len() {
        let (indent, trimmed) = lines[*idx];
        if indent < min_indent {
            break;
        }
        match expected_indent {
            None => expected_indent = Some(indent),
            Some(base) if indent < base => break,
            Some(base) if indent > base => {
                // Unexpected over-indented block (e.g. a sequence under a skipped key): skip it.
                *idx += 1;
                continue;
            }
            _ => {}
        }

        let Some((key, maybe_val)) = split_yaml_key_value(trimmed) else {
            *idx += 1;
            continue;
        };
        *idx += 1;

        let node = match maybe_val {
            Some(scalar) => YamlNode {
                scalar: Some(scalar),
                map: Vec::new(),
            },
            None => {
                let child_map = if *idx < lines.len() && lines[*idx].0 > indent {
                    parse_yaml_block(lines, idx, indent + 1)
                } else {
                    Vec::new()
                };
                YamlNode {
                    scalar: None,
                    map: child_map,
                }
            }
        };
        if let Some(existing) = entries.iter_mut().find(|(k, _)| *k == key) {
            existing.1 = node;
        } else {
            entries.push((key, node));
        }
    }
    entries
}

pub(crate) fn parse_yaml(text: &str) -> YamlNode {
    let mut lines = Vec::new();
    for raw_line in text.lines() {
        let stripped = strip_yaml_comment(raw_line);
        let indent = stripped.bytes().take_while(|b| *b == b' ').count();
        let trimmed = stripped[indent..].trim_end();
        if trimmed.is_empty() {
            continue;
        }
        lines.push((indent, trimmed));
    }
    let mut idx = 0;
    YamlNode {
        scalar: None,
        map: parse_yaml_block(&lines, &mut idx, 0),
    }
}

fn read_yaml(path: &Path) -> Option<YamlNode> {
    Some(parse_yaml(&read_bounded(path)?))
}

// ---------------------------------------------------------------------------
// Heroic (Legendary/Epic, GOG, Nile/Amazon, Sideload)
// ---------------------------------------------------------------------------

struct HeroicStoreGame {
    name: String,
    native_linux: bool,
    path: String,
    cover: Option<String>,
    executable: Option<String>,
    id: String,
    store: &'static str,
}

fn heroic_artwork(item: &serde_json::Value) -> Option<String> {
    for key in ["art_square", "art_cover"] {
        if let Some(url) = item[key].as_str().filter(|url| {
            url.starts_with("https://") || url.starts_with("http://") || url.starts_with("file://")
        }) {
            return Some(url.to_string());
        }
    }
    let images = item.pointer("/metadata/keyImages")?.as_array()?;
    ["DieselGameBoxTall", "OfferImageTall", "DieselStoreFrontTall"]
        .iter()
        .find_map(|kind| {
            images
                .iter()
                .filter(|image| image["type"].as_str() == Some(kind))
                .find_map(|image| {
                    image["url"]
                        .as_str()
                        .filter(|url| url.starts_with("https://"))
                        .map(str::to_string)
                })
        })
}

fn heroic_entries(value: &serde_json::Value) -> Vec<(String, &serde_json::Value)> {
    if let Some(items) = value.as_array() {
        return items
            .iter()
            .map(|item| {
                (
                    item["app_name"]
                        .as_str()
                        .or_else(|| item["appName"].as_str())
                        .unwrap_or("")
                        .to_string(),
                    item,
                )
            })
            .collect();
    }
    for key in ["installed", "games", "library"] {
        if let Some(items) = value.get(key)
            && (items.is_array() || items.is_object())
        {
            return heroic_entries(items);
        }
    }
    value
        .as_object()
        .map(|items| {
            items
                .iter()
                .filter(|(id, item)| !id.starts_with("__") && item.is_object())
                .map(|(id, item)| (id.clone(), item))
                .collect()
        })
        .unwrap_or_default()
}

fn heroic_installed_game(
    item: &serde_json::Value,
    metadata: Option<&serde_json::Value>,
) -> Option<HeroicStoreGame> {
    if item["is_installed"] == false
        || item["install"]["is_dlc"] == true
        || item["is_dlc"] == true
    {
        return None;
    }
    let path = item["install_path"]
        .as_str()
        .or_else(|| item["installPath"].as_str())
        .or_else(|| item.pointer("/install/install_path").and_then(serde_json::Value::as_str))
        .or_else(|| item["folder_name"].as_str())?;
    if path.is_empty() || !Path::new(path).is_dir() {
        return None;
    }
    let name = item["title"]
        .as_str()
        .or_else(|| metadata.and_then(|value| value["title"].as_str()))
        .or_else(|| metadata.and_then(|value| value["app_title"].as_str()))
        .or_else(|| item["appName"].as_str())?;
    let exe_rel = item["executable"]
        .as_str()
        .or_else(|| item.pointer("/install/executable").and_then(serde_json::Value::as_str));
    let executable = exe_rel.and_then(|rel| {
        let p = Path::new(rel);
        if p.is_absolute() && p.is_file() {
            Some(p.to_string_lossy().into_owned())
        } else if !p.is_absolute() {
            let joined = Path::new(path).join(rel);
            joined.is_file().then(|| joined.to_string_lossy().into_owned())
        } else {
            None
        }
    });
    Some(HeroicStoreGame {
        native_linux: item["platform"]
            .as_str()
            .or_else(|| item.pointer("/install/platform").and_then(serde_json::Value::as_str))
            .is_some_and(|p| p.eq_ignore_ascii_case("linux")),
        name: name.to_string(),
        path: path.to_string(),
        cover: heroic_artwork(item).or_else(|| metadata.and_then(heroic_artwork)),
        executable,
        id: String::new(),
        store: "",
    })
}

fn scan_heroic_base(base: &Path) -> Vec<HeroicStoreGame> {
    let mut games: Vec<HeroicStoreGame> = Vec::new();
    for (store, installed_files, library_file) in [
        (
            "legendary",
            &[
                "legendaryConfig/legendary/installed.json",
                "legendaryConfig/installed.json",
            ][..],
            "store_cache/legendary_library.json",
        ),
        (
            "gog",
            &["gog_store/installed.json"][..],
            "store_cache/gog_library.json",
        ),
        (
            "nile",
            &["nile_config/installed.json"][..],
            "store_cache/nile_library.json",
        ),
        (
            "sideload",
            &[
                "sideload_store/installed.json",
                "sideloads.json",
                "sideload_apps/library.json",
            ][..],
            "sideload_apps/library.json",
        ),
    ] {
        let library = read_json(&base.join(library_file));
        let metadata: HashMap<_, _> = library
            .as_ref()
            .map(heroic_entries)
            .unwrap_or_default()
            .into_iter()
            .collect();
        let mut records = Vec::new();
        for relative in installed_files {
            if let Some(installed) = read_json(&base.join(relative)) {
                for (id, item) in heroic_entries(&installed) {
                    let store_metadata = metadata.get(&id).copied();
                    let epic_metadata = if library_file.contains("legendary")
                        && !id.is_empty()
                        && !id.contains(['/', '\\'])
                    {
                        read_json(
                            &base
                                .join("legendaryConfig/legendary/metadata")
                                .join(format!("{id}.json")),
                        )
                    } else {
                        None
                    };
                    if let Some(mut game) =
                        heroic_installed_game(item, store_metadata.or(epic_metadata.as_ref()))
                    {
                        game.id = id.clone();
                        game.store = store;
                        records.push(game);
                    }
                }
            }
        }
        if let Some(library) = &library {
            for (id, item) in heroic_entries(library) {
                if let Some(mut game) = heroic_installed_game(item, None) {
                    game.id = id;
                    game.store = store;
                    records.push(game);
                }
            }
        }
        for game in records {
            if let Some(existing) = games.iter_mut().find(|existing| existing.path == game.path && existing.store == game.store) {
                if existing.cover.is_none() {
                    existing.cover = game.cover;
                }
                if existing.executable.is_none() {
                    existing.executable = game.executable;
                }
                if existing.id.is_empty() {
                    existing.id = game.id;
                }
            } else {
                games.push(game);
            }
        }
    }
    games
}

pub fn heroic(home: &Path) -> Vec<DiscoveredExternalGame> {
    let mut games = Vec::new();
    for base in [
        home.join(".config/heroic"),
        home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ] {
        let flatpak = base.starts_with(home.join(".var"));
        for game in scan_heroic_base(&base) {
            if game.id.is_empty() {
                continue;
            }
            let config = (!game.id.contains(['/', '\\']))
                .then(|| read_json(&base.join("GamesConfig").join(format!("{}.json", game.id))))
                .flatten();
            let settings = config.as_ref().map(|value| &value[game.id.as_str()]);
            let prefix = settings
                .and_then(|value| value["winePrefix"].as_str())
                .and_then(existing_dir);
            let mut proton = settings
                .filter(|value| value["wineVersion"]["type"] == "proton")
                .and_then(|value| value["wineVersion"]["bin"].as_str())
                .and_then(|bin| Path::new(bin).parent().and_then(proton_dir));
            if !game.native_linux && proton.is_none() {
                proton = prefix.as_deref().and_then(|p| proton_from_prefix(Path::new(p)));
            }
            let external_id =
                launcher_identity("Heroic", &game.id, Some(game.store), flatpak);
            games.push(DiscoveredExternalGame {
                name: game.name,
                directory: game.path.clone(),
                path: game.path,
                launcher: "Heroic".into(),
                app_id: Some(game.id),
                cover_url: game.cover,
                native_linux: game.native_linux,
                prefix,
                proton,
                executable: game.executable,
                external_id,
                external_store: Some(game.store.into()),
                flatpak,
            });
        }
    }
    games
}

// ---------------------------------------------------------------------------
// Epic Games Launcher (EGLv2)
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Lutris (YAML configs + pga.db read-only installed mapping)
// ---------------------------------------------------------------------------

/// `the-elder-scrolls-v-skyrim-1712345678` -> `The Elder Scrolls V Skyrim`.
pub fn title_from_slug(file: &str) -> String {
    let parts: Vec<&str> = file.split('-').collect();
    let parts = match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() && last.chars().all(|c| c.is_ascii_digit()) => {
            rest
        }
        _ => &parts[..],
    };
    parts
        .iter()
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            let first = chars
                .next()
                .map(|c| c.to_uppercase().collect::<String>())
                .unwrap_or_default();
            let rest: String = chars.collect();
            if word.chars().all(|c| "ivx".contains(c)) {
                word.to_uppercase()
            } else {
                first + &rest
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn read_lutris_ids(db: &Path) -> rusqlite::Result<BTreeMap<String, (String, String)>> {
    use rusqlite::{Connection, OpenFlags, types::Value};
    let connection = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(std::time::Duration::from_secs(1))?;
    connection.pragma_update(None, "query_only", true)?;
    let text = |value: Value| match value {
        Value::Integer(number) => number.to_string(),
        Value::Real(number) => number.to_string(),
        Value::Text(text) => text,
        _ => String::new(),
    };
    let mut query =
        connection.prepare("SELECT id, name, configpath FROM games WHERE installed=1 LIMIT 5000")?;
    let rows = query.query_map([], |row| {
        Ok((
            text(row.get(0)?),
            text(row.get(1)?),
            text(row.get(2)?),
        ))
    })?;
    Ok(rows
        .flatten()
        .filter(|(id, _, config)| !id.is_empty() && !config.is_empty())
        .map(|(id, name, config)| (config, (id, name)))
        .collect())
}

pub(crate) fn lutris_ids(home: &Path, flatpak: bool) -> BTreeMap<String, (String, String)> {
    let db = if flatpak {
        home.join(".var/app/net.lutris.Lutris/data/lutris/pga.db")
    } else {
        home.join(".local/share/lutris/pga.db")
    };
    if !db.is_file() {
        return BTreeMap::new();
    }
    read_lutris_ids(&db).unwrap_or_default()
}

pub fn lutris_yaml(home: &Path) -> Vec<DiscoveredExternalGame> {
    let flatpak_root = home.join(".var/app/net.lutris.Lutris");
    let sets = [
        (
            home.join(".local/share/lutris"),
            vec![
                home.join(".local/share/lutris/games"),
                home.join(".config/lutris/games"),
            ],
        ),
        (
            flatpak_root.join("data/lutris"),
            vec![
                flatpak_root.join("data/lutris/games"),
                flatpak_root.join("config/lutris/games"),
            ],
        ),
    ];
    let mut games = Vec::new();
    for (data, folders) in sets {
        let flatpak = data.starts_with(&flatpak_root);
        for folder in folders {
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten().take(5000) {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("yml") {
                    continue;
                }
                let Some(config) = read_yaml(&path) else {
                    continue;
                };
                let Some(exe_raw) = config.text(&["game", "exe"]) else {
                    continue;
                };
                let exe = if Path::new(exe_raw).is_absolute() {
                    PathBuf::from(exe_raw)
                } else {
                    match config.text(&["game", "working_dir"]) {
                        Some(dir) => Path::new(dir).join(exe_raw),
                        None => continue,
                    }
                };
                let Some(directory) = exe.parent().filter(|dir| dir.is_dir()) else {
                    continue;
                };
                let prefix = config.text(&["game", "prefix"]).and_then(existing_dir);
                let native_linux = config.text(&["runner"]) == Some("linux");
                let mut proton = config.text(&["wine", "version"]).and_then(|version| {
                    let runners = [data.join("runners/wine"), data.join("runners/proton")];
                    named_proton(home, &runners, version)
                });
                if !native_linux && proton.is_none() {
                    proton = prefix.as_deref().and_then(|p| proton_from_prefix(Path::new(p)));
                }
                let stem = path
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let dir_str = directory.to_string_lossy().into_owned();
                games.push(DiscoveredExternalGame {
                    native_linux,
                    name: title_from_slug(&stem),
                    path: dir_str.clone(),
                    directory: dir_str,
                    launcher: "Lutris".into(),
                    app_id: None,
                    cover_url: None,
                    prefix,
                    proton,
                    external_id: launcher_identity("Lutris", &stem, None, flatpak),
                    external_store: None,
                    flatpak,
                    executable: Some(exe.to_string_lossy().into_owned()),
                });
            }
        }
    }
    games
}

pub fn lutris(home: &Path) -> Vec<DiscoveredExternalGame> {
    let native_ids = lutris_ids(home, false);
    let flatpak_ids = lutris_ids(home, true);
    let mut games = Vec::new();
    for mut game in lutris_yaml(home) {
        let stem = game
            .external_id
            .rsplit(':')
            .next()
            .unwrap_or_default()
            .to_string();
        let db = if game.flatpak {
            &flatpak_ids
        } else {
            &native_ids
        };
        let Some((db_id, db_name)) = db.get(&stem) else {
            continue;
        };
        if !db_name.trim().is_empty() {
            game.name = db_name.clone();
        }
        game.app_id = Some(db_id.clone());
        game.external_id = launcher_identity("Lutris", db_id, None, game.flatpak);
        games.push(game);
    }
    games
}

// ---------------------------------------------------------------------------
// Faugus Launcher (`games.json`)
// ---------------------------------------------------------------------------

pub fn faugus(home: &Path) -> Vec<DiscoveredExternalGame> {
    let mut games = Vec::new();
    for file in [
        home.join(".local/share/faugus-launcher/games.json"),
        home.join(".var/app/io.github.Faugus.faugus-launcher/data/faugus-launcher/games.json"),
    ] {
        let flatpak = file.starts_with(home.join(".var"));
        let Some(list) =
            read_bounded(&file).and_then(|text| serde_json::from_str::<Vec<serde_json::Value>>(&text).ok())
        else {
            continue;
        };
        for item in list.iter().take(5000) {
            let (Some(title), Some(exe)) = (item["title"].as_str(), item["path"].as_str()) else {
                continue;
            };
            let Some(directory) = Path::new(exe).parent().filter(|dir| dir.is_dir()) else {
                continue;
            };
            let runner = item["runner"].as_str().unwrap_or_default();
            let native_non_wine = matches!(runner, "Linux-Native" | "Steam");
            let id = item["gameid"].as_str().map(str::to_string);
            let dir_str = directory.to_string_lossy().into_owned();
            let prefix = (!native_non_wine)
                .then(|| item["prefix"].as_str().and_then(existing_dir))
                .flatten();
            let mut proton = (!native_non_wine)
                .then(|| named_proton(home, &[], runner))
                .flatten();
            if !native_non_wine && proton.is_none() {
                proton = prefix.as_deref().and_then(|p| proton_from_prefix(Path::new(p)));
            }
            let key_id = id.as_deref().unwrap_or(title);
            games.push(DiscoveredExternalGame {
                native_linux: runner == "Linux-Native",
                name: title.to_string(),
                path: dir_str.clone(),
                directory: dir_str,
                launcher: "Faugus".into(),
                app_id: id.clone(),
                cover_url: None,
                prefix,
                proton,
                external_id: launcher_identity("Faugus", key_id, None, flatpak),
                external_store: None,
                flatpak,
                executable: Some(exe.to_string()),
            });
        }
    }
    games
}

// ---------------------------------------------------------------------------
// Bottles (`bottle.yml` -> `External_Programs`)
// ---------------------------------------------------------------------------

pub(crate) fn bottle_path(bottle: &Path, program: &str) -> Option<PathBuf> {
    let bytes = program.as_bytes();
    if bytes.len() > 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        let rest = program[2..].replace('\\', "/");
        let rest = rest.trim_start_matches('/');
        if rest.split('/').any(|part| part == "..") {
            return None;
        }
        return Some(
            bottle
                .join(format!("drive_{}", (bytes[0] as char).to_ascii_lowercase()))
                .join(rest),
        );
    }
    Path::new(program).is_absolute().then(|| PathBuf::from(program))
}

pub fn bottles(home: &Path) -> Vec<DiscoveredExternalGame> {
    let mut games = Vec::new();
    for data in [
        home.join(".local/share/bottles"),
        home.join(".var/app/com.usebottles.bottles/data/bottles"),
    ] {
        let flatpak = data.starts_with(home.join(".var"));
        let Ok(entries) = fs::read_dir(data.join("bottles")) else {
            continue;
        };
        for entry in entries.flatten().take(1000) {
            let Some(config) = read_yaml(&entry.path().join("bottle.yml")) else {
                continue;
            };
            let bottle = config
                .text(&["Custom_Path"])
                .map(PathBuf::from)
                .unwrap_or_else(|| entry.path());
            let proton = config
                .text(&["Runner"])
                .and_then(|runner| named_proton(home, &[data.join("runners")], runner));
            let bottle_name = config.text(&["Name"]).map(str::to_string);
            let Some(programs) = config.get("External_Programs") else {
                continue;
            };
            for (program_id, program) in programs.entries().iter().take(1000) {
                let Some(exe) = program
                    .text(&["path"])
                    .and_then(|path| bottle_path(&bottle, path))
                else {
                    continue;
                };
                let Some(directory) = exe.parent().filter(|dir| dir.is_dir()) else {
                    continue;
                };
                let name = program
                    .text(&["name"])
                    .map(str::to_string)
                    .unwrap_or_else(|| {
                        exe.file_stem()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    });
                let dir_str = directory.to_string_lossy().into_owned();
                games.push(DiscoveredExternalGame {
                    native_linux: false,
                    name,
                    path: dir_str.clone(),
                    directory: dir_str,
                    launcher: "Bottles".into(),
                    app_id: Some(program_id.clone()),
                    cover_url: None,
                    prefix: existing_dir(&bottle.to_string_lossy()),
                    proton: proton.clone(),
                    external_id: launcher_identity(
                        "Bottles",
                        program_id,
                        bottle_name.as_deref(),
                        flatpak,
                    ),
                    external_store: bottle_name.clone(),
                    flatpak,
                    executable: Some(exe.to_string_lossy().into_owned()),
                });
            }
        }
    }
    games
}

/// Discovers all installed games from Heroic, Epic Games (EGLv2), Lutris, Faugus, and Bottles.
pub fn scan(home: &Path) -> Vec<DiscoveredExternalGame> {
    let mut games: Vec<DiscoveredExternalGame> = Vec::new();
    for game in heroic(home)
        .into_iter()
        .chain(epic(home))
        .chain(lutris(home))
        .chain(faugus(home))
        .chain(bottles(home))
    {
        if !games
            .iter()
            .any(|known| known.external_id == game.external_id)
        {
            games.push(game);
        }
    }
    games
}

// ---------------------------------------------------------------------------
// Desktop handler lookup and external launch command builder
// ---------------------------------------------------------------------------

fn desktop_handler_command(home: &Path, mime: &str, url: &str) -> Option<(String, Vec<String>)> {
    for folder in [
        home.join(".local/share/applications"),
        PathBuf::from("/usr/share/applications"),
        PathBuf::from("/usr/local/share/applications"),
    ] {
        let Ok(entries) = fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten().take(5000) {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("desktop") {
                continue;
            }
            if !fs::metadata(&path).ok().is_some_and(|m| m.len() < 65536) {
                continue;
            }
            let Ok(text) = fs::read_to_string(path) else {
                continue;
            };
            if !text.lines().any(|line| {
                line.strip_prefix("MimeType=")
                    .is_some_and(|v| v.split(';').any(|entry| entry == mime))
            }) {
                continue;
            }
            let Some(exec) = text.lines().find_map(|line| line.strip_prefix("Exec=")) else {
                continue;
            };
            let Ok(parsed) = wrapper_args(exec) else {
                continue;
            };
            let mut tokens = parsed.into_iter();
            let Some(program) = tokens.next() else {
                continue;
            };
            let mut args = Vec::new();
            let mut placed = false;
            for token in tokens {
                if token == "%u" || token == "%U" {
                    args.push(url.into());
                    placed = true;
                } else if !token.contains('%') {
                    args.push(token);
                }
            }
            if !placed {
                args.push(url.into());
            }
            return Some((program, args));
        }
    }
    None
}

fn read_saved_external_settings(
    root: &Path,
    config_root: &Path,
    external_id: Option<&str>,
) -> Option<SavedExternalSettings> {
    let key = external_id.filter(|s| !s.is_empty())?;
    crate::external_settings::load_from(root, config_root, key).ok().flatten()
}

fn base_invocation(home: &Path, target: &LaunchTarget<'_>, extra: &[String]) -> Result<(String, Vec<String>), String> {
    let id = target
        .app_id
        .filter(|id| !id.is_empty())
        .ok_or_else(|| format!("Identificação do jogo no {} ausente.", target.launcher))?;
    if target.launcher == "Epic Games" {
        return epic_command(home, id);
    }
    if !extra.is_empty() && !matches!(target.launcher, "Heroic" | "Bottles") {
        return Err(format!(
            "{} não aceita argumentos de jogo por esta integração.",
            target.launcher
        ));
    }
    let (program, args) = match target.launcher {
        "Heroic" => {
            let store = target
                .external_store
                .filter(|s| ["legendary", "gog", "nile", "sideload"].contains(s))
                .ok_or("Loja Heroic não reconhecida ou ausente.")?;
            let mut url =
                reqwest::Url::parse("heroic://launch").map_err(|_| "Endereço Heroic inválido.")?;
            url.query_pairs_mut()
                .append_pair("appName", id)
                .append_pair("runner", store);
            for argument in extra {
                url.query_pairs_mut()
                    .append_pair("arg", &urlencoding::encode(argument));
            }
            ("heroic", vec!["--no-gui".into(), url.to_string()])
        }
        "Lutris" => {
            if !id.bytes().all(|b| b.is_ascii_digit()) {
                return Err("ID Lutris inválido.".into());
            }
            ("lutris", vec![format!("lutris:rungameid/{id}")])
        }
        "Faugus" => ("faugus-launcher", vec!["--game".into(), id.into()]),
        "Bottles" => {
            let bottle = target
                .external_store
                .filter(|s| !s.is_empty())
                .ok_or("Nome da bottle ausente.")?;
            let mut args = vec![
                "run".into(),
                "-b".into(),
                bottle.into(),
                "-p".into(),
                target.name.into(),
            ];
            if !extra.is_empty() {
                args.extend([
                    "-a".into(),
                    extra
                        .iter()
                        .map(|a| format!("\"{}\"", a.replace('\\', "\\\\").replace('"', "\\\"")))
                        .collect::<Vec<_>>()
                        .join(" "),
                ]);
            }
            ("bottles-cli", args)
        }
        other => return Err(format!("Launcher externo não suportado: {other}")),
    };

    if !target.flatpak {
        if program == "heroic"
            && !std::env::var_os("PATH").is_some_and(|path| {
                std::env::split_paths(&path).any(|folder| folder.join("heroic").is_file())
            })
            && let Some(command) = desktop_handler_command(
                home,
                "x-scheme-handler/heroic",
                args.last().map(String::as_str).unwrap_or_default(),
            )
        {
            return Ok(command);
        }
        return Ok((program.into(), args));
    }

    let app = match target.launcher {
        "Heroic" => "com.heroicgameslauncher.hgl",
        "Lutris" => "net.lutris.Lutris",
        "Faugus" => "io.github.Faugus.faugus-launcher",
        "Bottles" => "com.usebottles.bottles",
        _ => return Err("Launcher Flatpak não suportado.".into()),
    };
    let mut flatpak = vec!["run".into()];
    if target.launcher == "Bottles" {
        flatpak.push("--command=bottles-cli".into());
    }
    flatpak.push(app.into());
    flatpak.extend(args);
    Ok(("flatpak".into(), flatpak))
}

fn has_command_wrapper(advanced: &AdvancedSettings) -> bool {
    (advanced.launch_backend == "gamescope" && advanced.gamescope.enabled())
        || advanced
            .wrappers
            .iter()
            .any(|w| w.enabled && !w.program.trim().is_empty())
}

/// Builds a ready-to-spawn command for launching an external launcher game cleanly.
pub fn build_launch_command(
    home: &Path,
    root: &Path,
    config_root: &Path,
    umu_dir: &Path,
    target: &LaunchTarget<'_>,
) -> Result<Command, String> {
    let saved = read_saved_external_settings(root, config_root, target.external_id);
    let advanced = saved
        .as_ref()
        .map(|s| s.advanced.clone())
        .unwrap_or_default();
    let parsed_custom = advanced
        .launch_options
        .as_deref()
        .map(parse_custom_launch_options)
        .transpose()?
        .unwrap_or_default();
    let extra = if target.launcher == "Epic Games" {
        Vec::new()
    } else {
        parsed_custom.args.clone()
    };

    let (program, args) = base_invocation(home, target, &extra)?;

    if !target.flatpak {
        let mut command = if target.launcher == "Epic Games" {
            Command::new(&program)
        } else {
            configured_launch_command(Path::new(&program), Some(&advanced))?
        };
        command
            .args(args)
            .env_remove("LD_LIBRARY_PATH")
            .env_remove("LD_PRELOAD")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if target.launcher != "Epic Games" {
            for (key, value) in &parsed_custom.env {
                command.env(key, value);
            }
            if target.launcher == "Faugus" && !target.native_linux {
                if let Some(prefix) = target.prefix.filter(|p| !p.trim().is_empty())
                    && Path::new(prefix).is_dir()
                {
                    command.env("WINEPREFIX", prefix);
                }
                if has_command_wrapper(&advanced) {
                    command.env_remove("STEAM_COMPAT_DATA_PATH");
                }
            }
        }
        return Ok(command);
    }

    // Flatpak does not inherit arbitrary host environment variables unless passed via `--env=`.
    let mut flatpak_args = Vec::new();
    let mut env_pairs: Vec<(String, String)> = parsed_custom
        .env
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    if target.launcher == "Lutris"
        && !target.native_linux
        && let Some(proton) = saved
            .as_ref()
            .and_then(|s| s.proton.as_deref())
            .or(target.proton)
        && let Ok(valid_proton) = validate_proton(proton)
    {
        flatpak_args.push(format!("--filesystem={}:ro", valid_proton.display()));
        if let Ok(umu) = find_umu_at(umu_dir, home)
            && let Some(parent) = umu.parent()
        {
            flatpak_args.push(format!("--filesystem={}:ro", parent.display()));
        }
    }

    if let Ok(probe) = configured_launch_command(Path::new("true"), Some(&advanced)) {
        for (key, value) in probe.get_envs() {
            if let Some(val) = value {
                let key = key.to_string_lossy().into_owned();
                if !env_pairs.iter().any(|(existing, _)| *existing == key) {
                    env_pairs.push((key, val.to_string_lossy().into_owned()));
                }
            }
        }
    }

    let global_mango = mangohud_config::global_enabled().unwrap_or(false);
    if advanced.mangohud_fps_limit.unwrap_or(0) > 0
        || (global_mango && advanced.mangohud_enabled != Some(false))
        || advanced.mangohud_enabled == Some(true)
        || advanced.on("mangohud")
        || advanced.on("mangohud_env")
    {
        if !env_pairs.iter().any(|(k, _)| k == "MANGOHUD") {
            env_pairs.push(("MANGOHUD".into(), "1".into()));
        }
        if let Ok(dir) = mangohud_config::directory() {
            flatpak_args.push(format!("--filesystem={}", dir.display()));
        }
    }

    let mut command = Command::new(&program);
    // Insert Flatpak flags (`--env=...`, `--filesystem=...`) right after `run` and before the app ID.
    let mut iter = args.into_iter();
    if let Some(first) = iter.next() {
        command.arg(first);
    }
    for flag in flatpak_args {
        command.arg(flag);
    }
    for (k, v) in env_pairs {
        command.arg(format!("--env={k}={v}"));
    }
    for arg in iter {
        command.arg(arg);
    }
    command
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("LD_PRELOAD")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _ = OsStr::new("");
    Ok(command)
}

/// Resolves whether a library entry has everything needed to be launched directly.
pub fn is_launchable(
    launcher: &str,
    app_id: Option<&str>,
    external_store: Option<&str>,
    name: &str,
) -> bool {
    match launcher {
        "PeliGames" => true,
        "Steam" => app_id
            .is_some_and(|id| id.parse::<u32>().ok().filter(|n| *n > 0).is_some()),
        "Heroic" => {
            app_id.is_some_and(|id| !id.is_empty())
                && external_store
                    .is_some_and(|s| ["legendary", "gog", "nile", "sideload"].contains(&s))
        }
        "Lutris" => {
            app_id.is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        }
        "Faugus" => app_id.is_some_and(|id| !id.is_empty()),
        "Bottles" => external_store.is_some_and(|s| !s.is_empty()) && !name.trim().is_empty(),
        "Epic Games" => app_id.is_some_and(|id| epic_parts(id).is_ok()),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    fn temp_home(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{tag}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn create_lutris_db(db: &Path, id: i64, name: &str, configpath: &str) {
        fs::create_dir_all(db.parent().unwrap()).unwrap();
        let conn = rusqlite::Connection::open(db).unwrap();
        conn.execute(
            "CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, configpath TEXT, installed INTEGER)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO games (id, name, configpath, installed) VALUES (?1, ?2, ?3, 1)",
            rusqlite::params![id, name, configpath],
        )
        .unwrap();
    }

    #[test]
    fn scans_all_external_launchers_with_prefixes_and_runners() {
        let home = temp_home("peligames-ext-scan");
        write(
            &home.join(".local/share/Steam/compatibilitytools.d/GE-Proton10-1/proton"),
            "#!/bin/sh\n",
        );

        // Heroic Flatpak (GOG)
        let heroic_dir = home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic");
        fs::create_dir_all(home.join("Games/Skyrim")).unwrap();
        fs::create_dir_all(home.join("Prefixes/Skyrim/pfx")).unwrap();
        write(
            &heroic_dir.join("gog_store/installed.json"),
            &format!(
                r#"{{"installed":[{{"appName":"1711230643","install_path":"{}","platform":"windows"}}]}}"#,
                home.join("Games/Skyrim").display()
            ),
        );
        write(
            &heroic_dir.join("store_cache/gog_library.json"),
            r#"{"games":[{"app_name":"1711230643","title":"Skyrim Special Edition"}]}"#,
        );
        write(
            &heroic_dir.join("GamesConfig/1711230643.json"),
            &format!(
                r#"{{"1711230643":{{"winePrefix":"{}","wineVersion":{{"type":"proton","bin":"{}"}}}}}}"#,
                home.join("Prefixes/Skyrim").display(),
                home.join(".local/share/Steam/compatibilitytools.d/GE-Proton10-1/proton")
                    .display()
            ),
        );

        // Epic Games native EGLv2
        let epic_base = home.join(".local/share/com.epicgames.eglv2");
        let epic_game = home.join("Games/Fez");
        write(&epic_game.join("Fez.exe"), "");
        write(
            &epic_base.join("installations.jsonl"),
            &serde_json::json!({
                "installationId": "inst1",
                "complete": true,
                "namespace": "ns",
                "itemId": "item",
                "artifactId": "fez",
                "platform": "Windows",
                "dir": epic_game,
                "launchExecutable": "Fez.exe"
            })
            .to_string(),
        );
        write(
            &epic_base.join("cache/prod/catalog-cache.json"),
            r#"{"items":{"item":{"item":{"title":"Fez","keyImages":[{"type":"DieselGameBoxTall","url":"https://cdn.epicgames.com/fez.jpg"}]}}}}"#,
        );
        fs::create_dir_all(epic_base.join("compat/compatdata/fez/pfx")).unwrap();
        write(&epic_base.join("compat/compatdata/fez/version"), "GE-Proton10-1\n");
        write(&epic_base.join("compat/runtime/GE-Proton10-1/proton"), "#!/bin/sh\n");

        // Lutris native + pga.db
        fs::create_dir_all(home.join("Games/fallout-4")).unwrap();
        fs::create_dir_all(home.join("Games/fallout-4-prefix")).unwrap();
        write(
            &home.join(".local/share/lutris/games/fallout-4-1712345678.yml"),
            &format!(
                "game:\n  exe: Fallout4.exe\n  working_dir: {}\n  prefix: {}\nwine:\n  version: wine-ge-8-26\n",
                home.join("Games/fallout-4").display(),
                home.join("Games/fallout-4-prefix").display()
            ),
        );
        create_lutris_db(
            &home.join(".local/share/lutris/pga.db"),
            42,
            "Fallout 4",
            "fallout-4-1712345678",
        );

        // Faugus Flatpak
        fs::create_dir_all(home.join("Games/Oblivion")).unwrap();
        fs::create_dir_all(home.join("Faugus/oblivion")).unwrap();
        write(
            &home.join(".var/app/io.github.Faugus.faugus-launcher/data/faugus-launcher/games.json"),
            &format!(
                r#"[{{"title":"Oblivion","gameid":"obliv-1","path":"{}","prefix":"{}","runner":"GE-Proton10-1"}}]"#,
                home.join("Games/Oblivion/Oblivion.exe").display(),
                home.join("Faugus/oblivion").display()
            ),
        );

        // Bottles
        let bottle = home.join(".local/share/bottles/bottles/Gaming");
        fs::create_dir_all(bottle.join("drive_c/Games/Starfield")).unwrap();
        write(
            &home.join(".local/share/bottles/runners/proton-ge-9/proton"),
            "#!/bin/sh\n",
        );
        write(
            &bottle.join("bottle.yml"),
            "Name: Gaming\nPath: Gaming\nRunner: proton-ge-9\nExternal_Programs:\n  abc-123:\n    executable: Starfield.exe\n    name: Starfield\n    path: 'C:\\Games\\Starfield\\Starfield.exe'\n",
        );

        let discovered = scan(&home);
        let by_launcher = |l: &str| {
            discovered
                .iter()
                .find(|g| g.launcher == l)
                .unwrap_or_else(|| panic!("missing {l} in {discovered:?}"))
        };

        let heroic_g = by_launcher("Heroic");
        assert_eq!(heroic_g.name, "Skyrim Special Edition");
        assert_eq!(heroic_g.app_id.as_deref(), Some("1711230643"));
        assert_eq!(heroic_g.external_store.as_deref(), Some("gog"));
        assert!(heroic_g.flatpak);
        assert!(heroic_g.prefix.is_some());
        assert!(heroic_g.proton.is_some());

        let epic_g = by_launcher("Epic Games");
        assert_eq!(epic_g.name, "Fez");
        assert_eq!(epic_g.app_id.as_deref(), Some("ns:item:fez"));
        assert!(epic_g.executable.as_deref().unwrap().ends_with("Fez.exe"));
        assert!(epic_g.cover_url.as_deref() == Some("https://cdn.epicgames.com/fez.jpg"));

        let lutris_g = by_launcher("Lutris");
        assert_eq!(lutris_g.name, "Fallout 4");
        assert_eq!(lutris_g.app_id.as_deref(), Some("42"));
        assert!(lutris_g.prefix.is_some());

        let faugus_g = by_launcher("Faugus");
        assert_eq!(faugus_g.app_id.as_deref(), Some("obliv-1"));
        assert!(faugus_g.flatpak);
        assert!(faugus_g.proton.is_some());

        let bottles_g = by_launcher("Bottles");
        assert_eq!(bottles_g.name, "Starfield");
        assert_eq!(bottles_g.app_id.as_deref(), Some("abc-123"));
        assert_eq!(bottles_g.external_store.as_deref(), Some("Gaming"));
        assert!(bottles_g.proton.is_some());

        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn invocation_builds_safe_per_launcher_and_flatpak_commands() {
        let home = temp_home("peligames-ext-inv");
        let root = home.join("root");
        fs::create_dir_all(&root).unwrap();

        let heroic_cmd = base_invocation(
            &home,
            &LaunchTarget {
                name: "Game",
                launcher: "Heroic",
                app_id: Some("app/id & spaces"),
                external_store: Some("legendary"),
                flatpak: true,
                ..Default::default()
            },
            &["-arg".into()],
        )
        .unwrap();
        assert_eq!(heroic_cmd.0, "flatpak");
        assert!(heroic_cmd.1.contains(&"com.heroicgameslauncher.hgl".into()));
        let uri = heroic_cmd.1.last().unwrap();
        assert!(uri.starts_with("heroic://launch?"));

        let lutris_cmd = base_invocation(
            &home,
            &LaunchTarget {
                name: "Fallout 4",
                launcher: "Lutris",
                app_id: Some("42"),
                ..Default::default()
            },
            &[],
        )
        .unwrap();
        assert_eq!(lutris_cmd, ("lutris".into(), vec!["lutris:rungameid/42".into()]));

        assert!(base_invocation(
            &home,
            &LaunchTarget {
                name: "Bad",
                launcher: "Lutris",
                app_id: Some("42;rm"),
                ..Default::default()
            },
            &[],
        )
        .is_err());

        let bottles_cmd = base_invocation(
            &home,
            &LaunchTarget {
                name: "Starfield",
                launcher: "Bottles",
                app_id: Some("abc"),
                external_store: Some("Gaming bottle"),
                flatpak: true,
                ..Default::default()
            },
            &[],
        )
        .unwrap();
        assert_eq!(bottles_cmd.0, "flatpak");
        assert!(bottles_cmd.1.contains(&"--command=bottles-cli".into()));
        assert!(bottles_cmd.1.contains(&"com.usebottles.bottles".into()));

        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn yaml_handles_windows_paths_comments_and_quotes() {
        let doc = parse_yaml(
            "# top comment\nName: \"My Bottle\"\nRunner: proton-ge-9 # inline\nExternal_Programs:\n  id-1:\n    name: 'Test: Game'\n    path: C:\\Games\\Test\\game.exe\n",
        );
        assert_eq!(doc.text(&["Name"]), Some("My Bottle"));
        assert_eq!(doc.text(&["Runner"]), Some("proton-ge-9"));
        let progs = doc.get("External_Programs").unwrap();
        assert_eq!(progs.entries()[0].1.text(&["name"]), Some("Test: Game"));
        assert_eq!(
            progs.entries()[0].1.text(&["path"]),
            Some("C:\\Games\\Test\\game.exe")
        );
    }
}
