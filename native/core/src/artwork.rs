//! Shared automatic artwork cache, using the original download policy.
fn artwork_host_allowed(url: &reqwest::Url) -> bool {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some_and(|port| port != 443)
    {
        return false;
    }
    let host = url.host_str().unwrap_or("");
    [
        "steamstatic.com",
        "steamcdn-a.akamaihd.net",
        "epicgames.com",
        "unrealengine.com",
        "gog-statics.com",
        "gog.com",
        "steamgriddb.com",
        "media-amazon.com",
    ]
    .iter()
    .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

fn artwork_extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else {
        None
    }
}

/// Deterministic cache identity key for a remote artwork URL.
pub fn url_identity(url: &str) -> String {
    use sha2::{Digest, Sha256};
    format!("automatic-{:x}", Sha256::digest(url.as_bytes()))
}

/// Build an offline index of already-cached artwork files in `directory`
/// keyed by their `.identity` marker without acquiring locks or downloading.
pub fn cached_index(directory: &std::path::Path) -> std::collections::HashMap<String, std::path::PathBuf> {
    let mut index = std::collections::HashMap::new();
    let Ok(entries) = std::fs::read_dir(directory) else {
        return index;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("identity") {
            continue;
        }
        let Ok(identity) = std::fs::read_to_string(&path) else {
            continue;
        };
        let identity = identity.trim();
        if identity.is_empty() {
            continue;
        }
        for extension in ["png", "jpg", "webp"] {
            let candidate = path.with_extension(extension);
            if candidate.is_file() {
                index.insert(identity.to_string(), candidate);
                break;
            }
        }
    }
    index
}

pub async fn cache(
    directory: std::path::PathBuf,
    url: String,
    game_name: Option<String>,
) -> Result<String, String> {
    let parsed = reqwest::Url::parse(&url).map_err(|_| "Invalid artwork URL")?;
    if !artwork_host_allowed(&parsed) {
        return Err("Unsupported artwork host".into());
    }

    let identity = url_identity(&url);
    let base = crate::paths::names::allocate(
        &directory,
        &format!("{}-cover", game_name.as_deref().unwrap_or("automatic")),
        &identity,
    )?;
    let key = base.file_name().unwrap().to_string_lossy().into_owned();
    for extension in ["png", "jpg", "webp"] {
        let path = directory.join(format!("{key}.{extension}"));
        if path.is_file() {
            return reqwest::Url::from_file_path(path)
                .map(|url| url.to_string())
                .map_err(|_| "Invalid artwork path".into());
        }
    }
    let client = reqwest::Client::builder()
        .user_agent(format!("PeliGames/{}", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !artwork_host_allowed(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|error| error.to_string())?;
    let mut response = client
        .get(parsed)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    const LIMIT: usize = 15 * 1024 * 1024;
    if response
        .content_length()
        .is_some_and(|length| length > LIMIT as u64)
    {
        return Err("Artwork exceeds size limit".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
        if bytes.len() + chunk.len() > LIMIT {
            return Err("Artwork exceeds size limit".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    let extension = artwork_extension(&bytes).ok_or("Unsupported artwork format")?;
    let path = directory.join(format!("{key}.{extension}"));
    let saved = path.clone();
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        let temporary = directory.join(format!(".{key}-{}.tmp", uuid::Uuid::new_v4()));
        let result =
            std::fs::write(&temporary, bytes).and_then(|_| std::fs::rename(&temporary, &saved));
        if result.is_err() {
            let _ = std::fs::remove_file(&temporary);
        }
        result.map_err(|error| error.to_string())
    })
    .await
    .map_err(|error| error.to_string())??;
    reqwest::Url::from_file_path(path)
        .map(|url| url.to_string())
        .map_err(|_| "Invalid artwork path".into())
}

pub fn local_path(url: &str) -> Option<std::path::PathBuf> {
    reqwest::Url::parse(url).ok()?.to_file_path().ok()
}

#[cfg(test)]
mod automatic_cover_tests {
    use super::*;
    #[test]
    fn restricts_artwork_downloads_and_redirects() {
        for url in [
            "https://shared.akamai.steamstatic.com/a",
            "https://images.gog-statics.com/a",
            "https://images.gog.com/a",
            "https://cdn2.steamgriddb.com/a",
            "https://cdn1.epicgames.com/a",
            "https://cdn2.unrealengine.com/a",
            "https://m.media-amazon.com/a",
        ] {
            assert!(artwork_host_allowed(&reqwest::Url::parse(url).unwrap()));
        }
        for url in [
            "http://cdn2.steamgriddb.com/a",
            "https://127.0.0.1/a",
            "https://steamstatic.com.attacker.org/a",
            "https://gog.com.attacker.org/a",
            "https://user@steamstatic.com/a",
            "https://steamstatic.com:8080/a",
        ] {
            assert!(!artwork_host_allowed(&reqwest::Url::parse(url).unwrap()));
        }
    }
    #[test]
    fn cached_index_maps_existing_identities_to_artwork_files() {
        let dir = std::env::temp_dir().join(format!("peligames-artwork-index-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let url = "https://steamcdn-a.akamaihd.net/steam/apps/480/library_600x900.jpg";
        let id = url_identity(url);
        std::fs::write(dir.join("spacewar-cover.identity"), &id).unwrap();
        std::fs::write(dir.join("spacewar-cover.jpg"), b"jpg").unwrap();
        std::fs::write(dir.join("orphan-cover.identity"), "automatic-missing").unwrap();
        let index = cached_index(&dir);
        assert_eq!(index.get(&id), Some(&dir.join("spacewar-cover.jpg")));
        assert!(!index.contains_key("automatic-missing"));
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn rejects_html_and_identifies_supported_image_bytes() {
        assert_eq!(artwork_extension(b"<html>404 Not Found</html>"), None);
        assert_eq!(artwork_extension(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(artwork_extension(b"\xff\xd8\xffrest"), Some("jpg"));
        assert_eq!(artwork_extension(b"RIFF1234WEBPrest"), Some("webp"));
    }
}

/// Copy a local cover into managed storage, leaving the user's source untouched.
pub fn import_local(
    directory: std::path::PathBuf,
    source: &std::path::Path,
    name: &str,
) -> Result<String, String> {
    let metadata = std::fs::metadata(source).map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > 15 * 1024 * 1024 {
        return Err("Unsupported cover size".into());
    }
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let extension = artwork_extension(&bytes).ok_or("Unsupported cover format")?;
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let target = crate::paths::names::allocate(
        &directory,
        &format!("{name}-cover"),
        &uuid::Uuid::new_v4().to_string(),
    )?
    .with_extension(extension);
    std::fs::write(&target, bytes).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().into_owned())
}
