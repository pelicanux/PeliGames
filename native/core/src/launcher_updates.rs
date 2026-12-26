//! Release selection extracted from app_updates; the caller owns runtime/version policy.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Package {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub browser_download_url: String,
    pub digest: Option<String>,
}
#[derive(Clone, Deserialize)]
struct Release {
    tag_name: String,
    body: Option<String>,
    assets: Vec<Package>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: Option<String>,
    pub available: bool,
    pub notes: String,
    pub packages: Vec<Package>,
    pub preferred: Option<u64>,
    pub appimage: bool,
    pub format: String,
    pub experimental: bool,
}
fn newest(releases: Vec<Release>, experimental: bool) -> Option<Release> {
    releases
        .into_iter()
        .filter(|release| !release.draft && (experimental || !release.prerelease))
        .filter_map(|release| {
            Some((
                semver::Version::parse(release.tag_name.trim_start_matches('v')).ok()?,
                release,
            ))
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, release)| release)
}
fn is_newer(tag: &str, current: &str) -> Result<bool, String> {
    let new = semver::Version::parse(tag.trim_start_matches('v'))
        .map_err(|_| "invalidRelease".to_string())?;
    let old = semver::Version::parse(current).map_err(|_| "invalidRelease".to_string())?;
    Ok(new > old)
}
fn compatible(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let format = name.ends_with(".appimage") || name.ends_with(".deb") || name.ends_with(".rpm");
    let arch = match std::env::consts::ARCH {
        "x86_64" => name.contains("amd64") || name.contains("x86_64"),
        "aarch64" => name.contains("arm64") || name.contains("aarch64"),
        _ => false,
    };
    format && arch && !name.contains('/') && !name.contains('\\') && !name.contains("..")
}

pub fn select(
    bytes: &[u8],
    current: &str,
    format: &str,
    experimental: bool,
) -> Result<UpdateInfo, String> {
    let releases: Vec<Release> = serde_json::from_slice(bytes).map_err(|_| "invalidRelease")?;
    let mut info = UpdateInfo {
        current: current.into(),
        latest: None,
        available: false,
        notes: String::new(),
        packages: vec![],
        preferred: None,
        appimage: false,
        format: format.into(),
        experimental: false,
    };
    if let Some(release) = newest(releases, experimental) {
        info.available = is_newer(&release.tag_name, current)?;
        info.experimental = release.prerelease;
        info.latest = Some(release.tag_name);
        info.notes = release.body.unwrap_or_default();
        info.packages = release
            .assets
            .into_iter()
            .filter(|p| {
                compatible(&p.name)
                    && !format.is_empty()
                    && p.name.to_ascii_lowercase().ends_with(format)
                    && p.browser_download_url
                        .starts_with("https://github.com/pelicanux/PeliGames/releases/download/")
            })
            .collect();
        info.preferred = info.packages.first().map(|p| p.id);
    }
    Ok(info)
}
pub async fn check(current: &str, format: &str, experimental: bool) -> Result<UpdateInfo, String> {
    let res = crate::store_artwork::client()
        .get("https://api.github.com/repos/pelicanux/PeliGames/releases?per_page=30")
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|_| "network")?;
    if res.status() == reqwest::StatusCode::NOT_FOUND {
        return select(b"[]", current, format, experimental);
    }
    if [
        reqwest::StatusCode::FORBIDDEN,
        reqwest::StatusCode::TOO_MANY_REQUESTS,
    ]
    .contains(&res.status())
    {
        return Err("rateLimit".into());
    }
    let bytes = res
        .error_for_status()
        .map_err(|_| "network")?
        .bytes()
        .await
        .map_err(|_| "network")?;
    select(&bytes, current, format, experimental)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_tags_channels_architecture_and_repository() {
        let bytes=br#"[{"tag_name":"addons","assets":[]},{"tag_name":"v0.5.6","body":"stable","assets":[]},{"tag_name":"v0.6.0-beta.1","prerelease":true,"assets":[]},{"tag_name":"v9.0.0","draft":true,"assets":[]}]"#;
        assert_eq!(
            select(bytes, "0.5.5", ".rpm", false)
                .unwrap()
                .latest
                .as_deref(),
            Some("v0.5.6")
        );
        assert_eq!(
            select(bytes, "0.5.5", ".rpm", true)
                .unwrap()
                .latest
                .as_deref(),
            Some("v0.6.0-beta.1")
        );
        assert!(select(b"oops", "0.5.5", "", false).is_err());
        assert!(!compatible("../PeliGames_amd64.rpm"));
    }
}
