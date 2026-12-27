use crate::library::GameInfo;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn canonical_or_self(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Deduplicates Steam library folders by resolved filesystem target, keeping the first occurrence.
fn unique_libraries(candidates: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for path in candidates {
        if seen.insert(canonical_or_self(&path)) {
            out.push(path);
        }
    }
    out
}

/// Whether Steam is still bringing the game for the first time. It creates the game's folder as
/// the download starts. An update of an installed game keeps the build that is on disk, and a
/// state that cannot be read is no evidence of a download.
fn first_download_pending(manifest: &str) -> bool {
    let Ok(document) = crate::external_settings::vdf::vdf(manifest) else {
        return false;
    };
    let number = |key: &str| {
        let app = document.as_object()?.values().next()?.as_object()?;
        let (_, value) = app.iter().find(|(name, _)| name.eq_ignore_ascii_case(key))?;
        value.as_str()?.parse::<u64>().ok()
    };
    const FULLY_INSTALLED: u64 = 4;
    number("StateFlags").is_some_and(|flags| flags & FULLY_INSTALLED == 0)
        && number("buildid") == Some(0)
}

/// The app id, name and folder in the text of a manifest.
fn parse_acf(content: &str) -> Option<(String, String, String)> {
    let mut appid = String::new();
    let mut name = String::new();
    let mut installdir = String::new();

    for line in content.lines() {
        let l = line.trim();
        if l.starts_with("\"appid\"") {
            appid = l
                .replace("\"appid\"", "")
                .replace("\"", "")
                .trim()
                .to_string();
        } else if l.starts_with("\"name\"") {
            name = l
                .replace("\"name\"", "")
                .replace("\"", "")
                .trim()
                .to_string();
        } else if l.starts_with("\"installdir\"") {
            installdir = l
                .replace("\"installdir\"", "")
                .replace("\"", "")
                .trim()
                .to_string();
        }
    }

    if !appid.is_empty() && !name.is_empty() && !installdir.is_empty() {
        Some((appid, name, installdir))
    } else {
        None
    }
}

/// Helper to read libraryfolders.vdf and extract all library paths
fn parse_library_folders(path: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Ok(content) = fs::read_to_string(path) {
        for line in content.lines() {
            let l = line.trim();
            if l.starts_with("\"path\"") {
                let p = l
                    .replace("\"path\"", "")
                    .replace("\"", "")
                    .trim()
                    .to_string();
                // vdf often double escapes slashes in windows but on linux it's usually just strings
                let p = p.replace("\\\\", "/");
                let folder_path = PathBuf::from(p);
                if folder_path.exists() {
                    folders.push(folder_path);
                }
            }
        }
    }
    folders
}

/// Steam library roots (each containing `steamapps`), native and Flatpak.
pub fn steam_libraries(home: &Path) -> Vec<PathBuf> {
    let steam_paths = vec![
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
    ];
    let mut libraries = Vec::new();
    for steam_path in steam_paths {
        let vdf_path = steam_path.join("config/libraryfolders.vdf");
        if vdf_path.exists() {
            libraries.extend(parse_library_folders(&vdf_path));
            libraries.push(steam_path.clone());
        }
    }
    unique_libraries(libraries)
}

pub fn scan_steam(home: &Path) -> Vec<GameInfo> {
    scan_steam_inner(home, true, None)
}
pub fn scan_steam_main(home: &Path, flatpak: bool) -> Vec<GameInfo> {
    scan_steam_inner(home, false, Some(flatpak))
}
// Steam also installs support packages as app manifests. These belong to runner
// discovery, not the main game library. Match narrow families, never words like
// "legacy", "soldier" or "runtime" anywhere in a game's title.
pub fn steam_support_package(appid: &str, name: &str, installdir: &str) -> bool {
    if [
        "228980", "1070560", "1391110", "1628350", "4183110", "4690330", "1161040", "1826330",
        "3086180",
    ]
    .contains(&appid)
    {
        return true;
    }
    let name = name.trim().to_ascii_lowercase();
    let folder = installdir.trim().to_ascii_lowercase();
    let proton = name
        .strip_prefix("proton ")
        .or_else(|| name.strip_prefix("proton-"))
        .is_some_and(|suffix| {
            suffix.as_bytes().first().is_some_and(u8::is_ascii_digit)
                || [
                    "experimental",
                    "hotfix",
                    "next",
                    "battleye runtime",
                    "easyanticheat runtime",
                    "voice files",
                ]
                .contains(&suffix)
        });
    name == "proton"
        || proton
        || name.starts_with("steam linux runtime")
        || name.starts_with("legacy steam runtime")
        || name.starts_with("steamworks common redistributables")
        || folder == "steamlinuxruntime"
        || folder.starts_with("steamlinuxruntime_")
        || folder == "legacysteamruntime"
        || folder.starts_with("legacysteamruntime_")
}

fn scan_steam_inner(home: &Path, mod_library: bool, source: Option<bool>) -> Vec<GameInfo> {
    let mut games = Vec::new();

    let steam_paths = match source {
        Some(flatpak) => crate::steam_installation::roots(home, flatpak),
        None => crate::steam_installation::roots(home, false)
            .into_iter()
            .chain(crate::steam_installation::roots(home, true))
            .collect(),
    };

    let mut libraries = Vec::new();

    for steam_path in steam_paths {
        let vdf_path = steam_path.join("config/libraryfolders.vdf");
        if vdf_path.exists() || (!mod_library && steam_path.join("steamapps").is_dir()) {
            libraries.extend(parse_library_folders(&vdf_path));
            // Add the default steamapps folder as well just in case
            libraries.push(steam_path.clone());
        }
    }

    // Deduplicate symlinked/aliased library roots (e.g. ~/.steam/steam -> ~/.local/share/Steam).
    let libraries = unique_libraries(libraries);
    let mut seen_paths = BTreeSet::new();
    let mut seen_apps = BTreeSet::new();

    for lib in libraries {
        let is_flatpak = source.unwrap_or_else(|| {
            lib.to_string_lossy()
                .contains(".var/app/com.valvesoftware.Steam")
        });
        let steamapps = lib.join("steamapps");
        if !steamapps.exists() {
            continue;
        }

        if let Ok(entries) = fs::read_dir(&steamapps) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("acf") {
                    let Ok(manifest) = fs::read_to_string(&p) else {
                        continue;
                    };
                    if first_download_pending(&manifest) {
                        continue;
                    }
                    if let Some((appid, name, installdir)) = parse_acf(&manifest) {
                        let lower_name = name.to_lowercase();
                        if (mod_library
                            && (lower_name.contains("proton")
                                || lower_name.contains("steam linux runtime")
                                || lower_name.contains("steamworks common")
                                || lower_name.contains("sniper")
                                || lower_name.contains("soldier")
                                || lower_name.contains("legacy")
                                || lower_name.contains("runtime")))
                            || (!mod_library && steam_support_package(&appid, &name, &installdir))
                        {
                            continue;
                        }
                        let game_path = steamapps.join("common").join(&installdir);
                        if game_path.exists() {
                            if !seen_paths.insert(canonical_or_self(&game_path)) {
                                continue;
                            }
                            if !mod_library && !seen_apps.insert((is_flatpak, appid.clone())) {
                                continue;
                            }
                            games.push(GameInfo {
                                name,
                                path: game_path.to_string_lossy().to_string(),
                                app_id: Some(appid.clone()),
                                cover_url: Some(format!("https://steamcdn-a.akamaihd.net/steam/apps/{}/library_600x900.jpg", appid)),
                                launcher: "Steam".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn symlinked_steam_roots_do_not_produce_duplicate_games_or_libraries() {
        let root = std::env::temp_dir().join(format!(
            "peligames-steam-symlink-dedup-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let real_steam = home.join(".local/share/Steam");
        let common_game = real_steam.join("steamapps/common/Lossless Scaling");
        fs::create_dir_all(real_steam.join("config")).unwrap();
        fs::create_dir_all(&common_game).unwrap();
        fs::write(
            real_steam.join("config/libraryfolders.vdf"),
            format!(
                "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
                real_steam.display()
            ),
        )
        .unwrap();
        fs::write(
            real_steam.join("steamapps/appmanifest_993090.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"993090\"\n\t\"name\"\t\t\"Lossless Scaling\"\n\t\"installdir\"\t\t\"Lossless Scaling\"\n}\n",
        )
        .unwrap();

        fs::create_dir_all(home.join(".steam")).unwrap();
        std::os::unix::fs::symlink(&real_steam, home.join(".steam/steam")).unwrap();
        std::os::unix::fs::symlink(&real_steam, home.join(".steam/root")).unwrap();

        let libs = steam_libraries(&home);
        assert_eq!(libs.len(), 1);
        assert_eq!(libs[0], real_steam);

        let games = scan_steam_main(&home, false);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].name, "Lossless Scaling");
        assert_eq!(games[0].path, common_game.to_string_lossy());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_game_appears_only_after_its_first_download_ends() {
        let root =
            std::env::temp_dir().join(format!("peligames-steam-downloading-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let home = root.join("home");
        let steam = home.join(".local/share/Steam");
        fs::create_dir_all(steam.join("config")).unwrap();
        fs::write(
            steam.join("config/libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n", steam.display()),
        )
        .unwrap();
        // Steam creates the folder of the game as the download starts.
        let app = |id: &str, name: &str, state: &str| {
            fs::create_dir_all(steam.join("steamapps/common").join(name)).unwrap();
            let text = format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{id}\"\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\t\"{name}\"\n{state}\t\"InstalledDepots\"\n\t{{\n\t}}\n}}\n"
            );
            fs::write(steam.join(format!("steamapps/appmanifest_{id}.acf")), text).unwrap();
        };
        let state = |flags: &str, build: &str| {
            format!("\t\"StateFlags\"\t\t\"{flags}\"\n\t\"buildid\"\t\t\"{build}\"\n")
        };
        app("10", "Downloading", &state("1026", "0"));
        app("20", "Installed", &state("4", "777"));
        app("30", "Updating", &state("1026", "777"));
        app("40", "Unknown", "");
        let names = |games: Vec<GameInfo>| {
            let mut names: Vec<_> = games.into_iter().map(|game| game.name).collect();
            names.sort();
            names
        };
        assert_eq!(names(scan_steam_main(&home, false)), ["Installed", "Unknown", "Updating"]);

        app("10", "Downloading", &state("4", "777"));
        assert_eq!(names(scan_steam_main(&home, false)).len(), 4);
        let _ = fs::remove_dir_all(&root);
    }
}
