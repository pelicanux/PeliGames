use serde::Serialize;
use std::time::Duration;
#[derive(Clone, Serialize)]
pub struct Progress {
    pub id: String,
    pub phase: &'static str,
    pub downloaded: u64,
    pub total: u64,
}
pub async fn download(
    artifact: &peligames_addon_kit::catalog::Artifact,
    id: &str,
    progress: &(dyn Fn(Progress) + Send + Sync),
) -> Result<Vec<u8>, String> {
    artifact.validate()?;
    let client = reqwest::Client::builder()
        .user_agent("PeliGames")
        .timeout(Duration::from_secs(180))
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
                attempt.error("Invalid add-on download redirect")
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let attempt = client
        .get(&artifact.url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status);
    let mut response = match attempt {
        Ok(response) => response,
        Err(err) => {
            #[cfg(debug_assertions)]
            if let Some(rel) = artifact
                .url
                .strip_prefix("https://raw.githubusercontent.com/pelicanux/pg-addons/main/")
            {
                let local_file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../../pg-addons")
                    .join(rel);
                if let Ok(bytes) =
                    peligames_addon_kit::package::bounded_read(&local_file, artifact.bytes)
                    && bytes.len() as u64 == artifact.bytes
                {
                    progress(Progress {
                        id: id.into(),
                        phase: "downloading",
                        downloaded: artifact.bytes,
                        total: artifact.bytes,
                    });
                    return Ok(bytes);
                }
            }
            return Err(err.to_string());
        }
    };
    if response
        .content_length()
        .is_some_and(|n| n != artifact.bytes)
    {
        return Err("Incorrect add-on download size".into());
    }
    let mut bytes = Vec::new();
    let mut report_at = std::time::Instant::now();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() as u64 + chunk.len() as u64 > artifact.bytes {
            return Err("Add-on download exceeds declared size".into());
        }
        bytes.extend_from_slice(&chunk);
        if report_at.elapsed() >= Duration::from_millis(200) {
            progress(Progress {
                id: id.into(),
                phase: "downloading",
                downloaded: bytes.len() as u64,
                total: artifact.bytes,
            });
            report_at = std::time::Instant::now();
        }
    }
    Ok(bytes)
}
