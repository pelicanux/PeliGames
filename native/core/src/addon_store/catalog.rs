//! Official catalog updates are independent of launcher releases.

use peligames_addon_kit::{catalog::Catalog, package, storefront::Presentation};
use std::{path::Path, sync::LazyLock, time::Duration};
const LIMIT: u64 = 2 * 1024 * 1024;
const URL: &str = "https://github.com/pelicanux/pg-addons/releases/latest/download/catalog.json";
static FETCH: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(super) fn bundled_presentation(addon_id: &str) -> Option<Presentation> {
    static MANGOHUD: LazyLock<Option<Presentation>> = LazyLock::new(|| {
        let page: Presentation =
            serde_json::from_str(include_str!("../../../../addons/mangohud/store.json")).ok()?;
        page.validate().ok()?;
        Some(page)
    });

    static MOCHIZUKI: LazyLock<Option<Presentation>> = LazyLock::new(|| {
        let page: Presentation =
            serde_json::from_str(include_str!("../../../../addons/dlssnr-mochizuki/store.json")).ok()?;
        page.validate().ok()?;
        Some(page)
    });

    match addon_id {
        "mangohud" => MANGOHUD.as_ref().cloned(),
        "dlssnr-mochizuki" => MOCHIZUKI.as_ref().cloned(),
        _ => None,
    }
}

/// The store page that a package brings in its own files, at its root.
pub const PACKAGE_PAGE: &str = "store.json";

/// The pages of the installed packages, by add-on: an imported one is in no catalog.
pub(super) fn package_pages(
    packages: &Path,
    state: &peligames_addon_kit::registry::State,
) -> std::collections::BTreeMap<String, Presentation> {
    state
        .addons
        .iter()
        .filter_map(|(id, addon)| {
            let version = addon.selected.as_ref().or_else(|| addon.versions.keys().next())?;
            let file = packages.join("installed").join(id).join(version).join(PACKAGE_PAGE);
            let bytes = package::bounded_read(&file, 256 * 1024).ok()?;
            let mut page: Presentation = serde_json::from_slice(&bytes).ok()?;
            page.validate().ok()?;
            // Nobody reviewed this page: it shows only pictures the launcher already has.
            let local = |source: &str| source.starts_with("asset:") || source.starts_with("glyph:");
            page.icon = page.icon.filter(|icon| local(icon));
            page.screenshots.retain(|screenshot| local(&screenshot.image));
            Some((id.clone(), page))
        })
        .collect()
}

fn decode(bytes: &[u8]) -> Result<Catalog, String> {
    if bytes.len() as u64 > LIMIT {
        return Err("Add-on catalog exceeds its size limit".into());
    }
    let catalog: Catalog = serde_json::from_slice(bytes).map_err(|_| "Invalid add-on catalog")?;
    catalog.validate()?;
    Ok(catalog)
}
pub fn load_at(path: &Path) -> Result<(Catalog, bool), String> {
    if path.exists() {
        if let Ok(catalog) = package::bounded_read(&path, LIMIT).and_then(|bytes| decode(&bytes)) {
            return Ok((catalog, false));
        }
        return Ok((
            decode(include_bytes!(
                "../../../../addons/_infra/config/catalog.json"
            ))?,
            true,
        ));
    }
    Ok((
        decode(include_bytes!(
            "../../../../addons/_infra/config/catalog.json"
        ))?,
        false,
    ))
}
pub fn publish_at(path: &Path, bytes: &[u8]) -> Result<Catalog, String> {
    let catalog = decode(bytes)?;
    std::fs::create_dir_all(path.parent().ok_or("Invalid add-on catalog path")?)
        .map_err(|e| e.to_string())?;
    peligames_mod_config::write_atomic(
        path,
        &serde_json::to_string_pretty(&catalog).map_err(|e| e.to_string())?,
    )?;
    Ok(catalog)
}

pub async fn fetch() -> Result<Vec<u8>, String> {
    let _guard = FETCH.lock().await;
    let client = reqwest::Client::builder()
        .user_agent("PeliGames")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() >= 5
                || url.scheme() != "https"
                || !matches!(
                    url.host_str(),
                    Some(
                        "github.com"
                            | "raw.githubusercontent.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.error("Invalid add-on catalog redirect")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let mut attempt = client.get(URL).send().await;
    if attempt
        .as_ref()
        .is_err_and(|e| e.is_connect() || e.is_timeout())
    {
        tokio::time::sleep(Duration::from_millis(500)).await;
        attempt = client.get(URL).send().await;
    }
    let mut response = match attempt.and_then(reqwest::Response::error_for_status) {
        Ok(response) => response,
        Err(error) => {
            #[cfg(debug_assertions)]
            {
                let local_branch =
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pg-addons/catalog.json");
                if let Ok(bytes) = package::bounded_read(&local_branch, LIMIT)
                    && decode(&bytes).is_ok()
                {
                    return Ok(bytes);
                }
            }
            use std::error::Error;
            let mut details = error.to_string();
            let mut cause = error.source();
            while let Some(source) = cause {
                details.push_str(": ");
                details.push_str(&source.to_string());
                cause = source.source();
            }
            return Err(format!(
                "Could not update the add-on catalog. The local catalog has been preserved. Try again using Refresh. {details}"
            ));
        }
    };
    if response.content_length().is_some_and(|n| n > LIMIT) {
        return Err("Add-on catalog exceeds its size limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() as u64 + chunk.len() as u64 > LIMIT {
            return Err("Add-on catalog exceeds its size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    decode(&bytes)?;
    Ok(bytes)
}

pub async fn fetch_media(url: &str) -> Result<Vec<u8>, String> {
    const MEDIA_LIMIT: u64 = 4 * 1024 * 1024;
    peligames_addon_kit::storefront::url(url)?;
    let client = reqwest::Client::builder()
        .user_agent("PeliGames")
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| e.to_string())?;
    if response.content_length().is_some_and(|n| n > MEDIA_LIMIT) {
        return Err("Storefront image exceeds size limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() as u64 + chunk.len() as u64 > MEDIA_LIMIT {
            return Err("Storefront image exceeds size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn media_cache_path(cache_dir: &Path, url: &str) -> std::path::PathBuf {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(url.as_bytes());
    let mut key = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut key, "{b:02x}");
    }
    cache_dir.join(format!("{key}.bin"))
}

pub fn read_media_cache(cache_dir: &Path, url: &str) -> Option<Vec<u8>> {
    const MEDIA_LIMIT: u64 = 4 * 1024 * 1024;
    peligames_addon_kit::storefront::url(url).ok()?;
    let path = media_cache_path(cache_dir, url);
    if !path.exists() {
        return None;
    }
    let bytes = package::bounded_read(&path, MEDIA_LIMIT).ok()?;
    (!bytes.is_empty()).then_some(bytes)
}

pub async fn fetch_media_cached(cache_dir: &Path, url: &str) -> Result<Vec<u8>, String> {
    if let Some(bytes) = read_media_cache(cache_dir, url) {
        return Ok(bytes);
    }
    let bytes = fetch_media(url).await?;
    let path = media_cache_path(cache_dir, url);
    if std::fs::create_dir_all(cache_dir).is_ok() {
        let tmp = cache_dir.join(format!(
            ".tmp-{}",
            path.file_name().and_then(|s| s.to_str()).unwrap_or("media")
        ));
        if std::fs::write(&tmp, &bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
    Ok(bytes)
}
