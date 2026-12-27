//! Stable release discovery and immutable runtime history. Updating never rewrites
//! a runtime referenced by a game's launch profile.
use super::{release, removal::ensure_unloaded, validate_runtime_at, Failure, Settings};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{fs, path::PathBuf};

#[derive(Clone, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub hash: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Cached {
    checked: u64,
    release: Release,
}
pub struct Installed {
    pub version: String,
    pub current: bool,
    pub in_use: bool,
    pub directory: String,
}
/// For how long the last consultation of the project counts, in seconds.
const RECENT: u64 = 6 * 60 * 60;
fn semver(s: &str) -> Option<[u32; 3]> {
    let parts = s
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<u32>, _>>()
        .ok()?;
    (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
}
pub fn builtin(backend: &str) -> Result<Release, String> {
    let (version, url, hash) = release(backend)?;
    Ok(Release {
        version: version.into(),
        url: url.into(),
        hash: Some(hash.into()),
    })
}
fn base(storage: &Path, backend: &str) -> Result<PathBuf, String> {
    release(backend)?;
    let path = storage.join(backend);
    peligames_addon_kit::files::check_directory(&path)?;
    Ok(path)
}
fn valid(backend: &str, r: &Release) -> bool {
    if semver(&r.version).is_none() {
        return false;
    }
    let expected = match backend {
        "mako" => format!("https://github.com/eugeniosegala/MAKO/releases/download/render-v{0}/MAKO-Renderer-v{0}-linux.tar.xz", r.version),
        _ => return false,
    };
    r.url == expected
        && r.hash
            .as_ref()
            .is_none_or(|h| h.len() == 64 && h.bytes().all(|c| c.is_ascii_hexdigit()))
}
pub fn newer(a: &str, b: &str) -> bool {
    semver(a).zip(semver(b)).is_some_and(|(a, b)| a > b)
}
pub fn compatible(backend: &str, version: &str) -> bool {
    semver(version)
        .zip(release(backend).ok().and_then(|r| semver(r.0)))
        .is_some_and(|(v, min)| (v[0] == 4 && v >= [4,5,0]) || (v[0] == min[0] && v >= min))
}
pub fn location(storage: &Path, backend: &str, version: &str) -> Result<PathBuf, String> {
    location_at(storage, backend, version)
}
fn location_at(storage: &std::path::Path, backend: &str, version: &str) -> Result<PathBuf, String> {
    release(backend)?;
    if semver(version).is_none() {
        return Err(Failure::Version.into());
    }
    let legacy = storage.join(format!("{backend}-{version}"));
    if legacy.is_dir() && !legacy.is_symlink() {
        return Ok(legacy);
    }
    Ok(storage.join(backend).join("versions").join(version))
}
pub fn current(storage: &Path, backend: &str) -> Result<String, String> {
    if let Ok(bytes) = fs::read(base(storage, backend)?.join("current.json")) {
        if let Ok(version) = serde_json::from_slice::<String>(&bytes) {
            if compatible(backend, &version)
                && validate_runtime_at(&location(storage, backend, &version)?, backend).is_ok()
            {
                return Ok(version);
            }
        }
    }
    Ok(release(backend)?.0.into())
}
pub fn latest(storage: &Path, backend: &str) -> Result<Release, String> {
    if let Ok(bytes) = fs::read(base(storage, backend)?.join("release.json")) {
        if let Ok(cache) = serde_json::from_slice::<Cached>(&bytes) {
            if valid(backend, &cache.release)
                && semver(&cache.release.version) >= semver(release(backend)?.0)
            {
                return Ok(cache.release);
            }
        }
    }
    builtin(backend)
}
/// What is known about newer versions without going online.
pub struct Known {
    pub version: String,
    /// Newer than the version in use.
    pub newer: bool,
    pub compatible: bool,
    /// The project was consulted recently, so "nothing newer" can be trusted.
    pub recent: bool,
}
pub fn known(storage: &Path, backend: &str) -> Result<Known, String> {
    let version = latest(storage, backend)?.version;
    let recent = fs::read(base(storage, backend)?.join("release.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Cached>(&bytes).ok())
        .is_some_and(|cache| now().saturating_sub(cache.checked) < RECENT);
    Ok(Known {
        newer: newer(&version, &current(storage, backend)?),
        compatible: compatible(backend, &version),
        recent,
        version,
    })
}
pub fn publish(storage: &Path, backend: &str, r: &Release) -> Result<(), String> {
    let path = base(storage, backend)?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    super::write(
        &path.join("current.json"),
        &serde_json::to_vec(&r.version).map_err(|e| e.to_string())?,
        0o600,
    )?;
    super::write(
        &path.join(format!("{}.release.json", r.version)),
        &serde_json::to_vec(r).map_err(|e| e.to_string())?,
        0o600,
    )
}
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
/// Each backend's official catalog and how its stable packages are named.
fn catalog(backend: &str) -> Option<(&'static str, &'static str, fn(&str) -> String)> {
    match backend {
        "mako" => Some((
            "https://api.github.com/repos/eugeniosegala/MAKO/releases?per_page=50",
            "render-v",
            |v| format!("MAKO-Renderer-v{v}-linux.tar.xz"),
        )),
        _ => None,
    }
}
fn parse_release(backend: &str, json: &serde_json::Value) -> Option<Release> {
    let (_, prefix, package) = catalog(backend)?;
    json.as_array()?
        .iter()
        .filter(|r| r["prerelease"] == false && r["draft"] == false)
        .filter_map(|r| {
            let version = r["tag_name"].as_str()?.strip_prefix(prefix)?;
            let v = semver(version)?;
            let name = package(version);
            let a = r["assets"]
                .as_array()?
                .iter()
                .find(|a| a["name"].as_str() == Some(name.as_str()))?;
            Some((
                v,
                Release {
                    version: version.into(),
                    url: a["browser_download_url"].as_str()?.into(),
                    hash: a["digest"]
                        .as_str()
                        .and_then(|s| s.strip_prefix("sha256:"))
                        .map(str::to_owned),
                },
            ))
        })
        .max_by_key(|(v, _)| *v)
        .map(|(_, r)| r)
}
/// Asks the project for its newest stable version and remembers the answer for `known`.
pub async fn check_updates(storage: &Path, backend: &str) -> Result<(), String> {
    let builtin = builtin(backend)?;
    let (url, _, _) = catalog(backend).ok_or("Unknown frame generation component")?;
    let mut response = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("PeliGames-frame-generation")
        .build()
        .map_err(|e| e.to_string())?
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|_| Failure::Network)?;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Network)? {
        if data.len() + chunk.len() > 2 * 1024 * 1024 {
            return Err(Failure::Catalog.into());
        }
        data.extend_from_slice(&chunk);
    }
    let found = serde_json::from_slice(&data)
        .ok()
        .and_then(|j| parse_release(backend, &j))
        .filter(|found| valid(backend, found))
        .ok_or(Failure::Catalog)?;
    let release = if newer(&found.version, &builtin.version) {
        found
    } else {
        builtin
    };
    let cache = base(storage, backend)?;
    fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
    let checked = Cached {
        checked: now(),
        release,
    };
    super::write(
        &cache.join("release.json"),
        &serde_json::to_vec(&checked).map_err(|e| e.to_string())?,
        0o600,
    )
}
/// Only profiles in this application's private directory are considered. Old
/// snapshot files count too: pending Steam changes may still reference them,
/// until MAKO is turned off in their game.
fn referenced(storage: &Path, backend: &str, version: &str) -> Result<bool, String> {
    referenced_at(&storage.join("profiles"), backend, version)
}
fn referenced_at(profiles: &std::path::Path, backend: &str, version: &str) -> Result<bool, String> {
    if !profiles.exists() {
        return Ok(false);
    }
    for entry in fs::read_dir(profiles).map_err(|e| e.to_string())? {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|e| e == "json") {
            let bytes = fs::read(p).map_err(|e| e.to_string())?;
            let settings: Settings = serde_json::from_slice(&bytes)
                .map_err(|_| Failure::ProfileUnreadable)?;
            let used = if settings.runtime_version.is_empty() {
                "4.5.0"
            } else {
                &settings.runtime_version
            };
            if settings.backend == backend && used == version && settings.enabled {
                return Ok(true);
            }
        }
    }
    Ok(false)
}
pub fn installed(storage: &Path, backend: &str) -> Result<Vec<Installed>, String> {
    let mut names = std::collections::BTreeSet::new();
    let path = base(storage, backend)?.join("versions");
    if path.is_dir() {
        for e in fs::read_dir(path).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            let n = e.file_name().to_string_lossy().into_owned();
            if semver(&n).is_some() && e.file_type().map_err(|e| e.to_string())?.is_dir() {
                names.insert(n);
            }
        }
    }
    if location(storage, backend, release(backend)?.0)?.is_dir() {
        names.insert(release(backend)?.0.into());
    }
    let current = current(storage, backend)?;
    let mut all = Vec::new();
    for version in names {
        if validate_runtime_at(&location(storage, backend, &version)?, backend).is_ok() {
            all.push(Installed {
                current: version == current,
                // An unreadable profile may need any of them.
                in_use: referenced(storage, backend, &version).unwrap_or(true),
                directory: location(storage, backend, &version)?
                    .to_string_lossy()
                    .into(),
                version,
            });
        }
    }
    all.sort_by_key(|r| std::cmp::Reverse(semver(&r.version)));
    Ok(all)
}
pub fn remove_backup(storage: &Path, backend: String, version: String) -> Result<(), String> {
    let _lock = peligames_mod_config::DirectoryLock::acquire(storage)?;
    if current(storage, &backend)? == version {
        return Err(Failure::CurrentVersion.into());
    }
    if referenced(storage, &backend, &version)? {
        return Err(Failure::InUse.into());
    }
    let path = location(storage, &backend, &version)?;
    peligames_addon_kit::files::check_directory(&path)?;
    ensure_unloaded(std::slice::from_ref(&path))?;
    fs::remove_dir_all(path).map_err(|e| e.to_string())
}
pub fn uninstall(storage: &Path, backend: String) -> Result<(), String> {
    release(&backend)?;
    let _lock = peligames_mod_config::DirectoryLock::acquire(storage)?;
    for runtime in installed(storage, &backend)? {
        if referenced(storage, &backend, &runtime.version)? {
            return Err(Failure::InUse.into());
        }
    }
    crate::removal::remove_runtime(storage, &backend)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_runtime_paths_are_preserved_and_new_versions_are_separate() {
        let path =
            std::env::temp_dir().join(format!("peligames-fg-history-{}", uuid::Uuid::new_v4()));
        let legacy = path.join("mako-4.5.0");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("original"), b"unchanged").unwrap();
        assert_eq!(location_at(&path, "mako", "4.5.0").unwrap(), legacy);
        assert_eq!(
            location_at(&path, "mako", "4.6.0").unwrap(),
            path.join("mako/versions/4.6.0")
        );
        assert_eq!(fs::read(legacy.join("original")).unwrap(), b"unchanged");
        assert!(location_at(&path, "mako", "../../other").is_err());
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn backups_linked_to_profiles_and_unreadable_profiles_are_preserved() {
        let path =
            std::env::temp_dir().join(format!("peligames-fg-references-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("old.json"),
            br#"{"backend":"mako","enabled":true}"#,
        )
        .unwrap();
        assert!(referenced_at(&path, "mako", "4.5.0").unwrap());
        assert!(!referenced_at(&path, "mako", "4.6.0").unwrap());
        fs::write(
            path.join("old.json"),
            br#"{"backend":"mako","runtime_version":"4.6.0","enabled":true}"#,
        )
        .unwrap();
        assert!(!referenced_at(&path, "mako", "4.5.0").unwrap());
        assert!(referenced_at(&path, "mako", "4.6.0").unwrap());
        fs::write(path.join("old.json"), b"broken").unwrap();
        assert!(referenced_at(&path, "mako", "4.5.0").is_err());
        fs::remove_dir_all(path).unwrap();
    }
    #[test]
    fn profile_version_is_persisted_and_legacy_profiles_remain_readable() {
        let old: Settings = serde_json::from_str(r#"{"backend":"mako","enabled":true}"#).unwrap();
        assert!(old.runtime_version.is_empty());
        let mut current = old.clone();
        current.runtime_version = "4.5.0".into();
        let old_snapshot = super::super::profile_key(&serde_json::to_string(&current).unwrap());
        current.runtime_version = "4.6.0".into();
        assert_ne!(
            old_snapshot,
            super::super::profile_key(&serde_json::to_string(&current).unwrap())
        );
        assert_eq!(
            serde_json::from_slice::<Settings>(&serde_json::to_vec(&current).unwrap())
                .unwrap()
                .runtime_version,
            "4.6.0"
        );
    }
    #[tokio::test]
    #[ignore = "Reads official release feeds; run only with isolated XDG directories"]
    async fn official_stable_feeds_are_recognized() {
        assert!(std::env::var("XDG_CONFIG_HOME")
            .unwrap_or_default()
            .starts_with("/tmp/peligames-fg-"));
        for backend in ["mako"] {
            let storage = std::env::var("XDG_CONFIG_HOME").unwrap();
            check_updates(Path::new(&storage), backend).await.unwrap();
            let known = known(Path::new(&storage), backend).unwrap();
            assert!(known.recent);
            assert!(semver(&known.version) >= semver(release(backend).unwrap().0));
        }
    }
    #[test]
    fn only_stable_and_known_sources() {
        assert!(semver("4.5.0-rc1").is_none());
        assert!(semver("../../4.5.0").is_none());
        assert!(compatible("mako", "4.6.0"));
        assert!(compatible("mako", "5.0.0"));
        assert!(!compatible("mako", "6.0.0"));
        assert!(!compatible("mako", "4.4.0"));
        let mut r = builtin("mako").unwrap();
        r.url = "https://example.com/a".into();
        assert!(!valid("mako", &r));
    }
    #[test]
    fn mako_releases_filter_prereleases_and_assets() {
        let j = serde_json::json!([{"tag_name":"render-v4.6.0","prerelease":true,"draft":false,"assets":[]},{"tag_name":"v9.0.0","prerelease":false,"draft":false,"assets":[]},{"tag_name":"render-v4.5.0","prerelease":false,"draft":false,"assets":[{"name":"MAKO-Renderer-v4.5.0-linux.tar.xz","browser_download_url":builtin("mako").unwrap().url}]}]);
        assert_eq!(parse_release("mako", &j).unwrap().version, "4.5.0");
    }
}
