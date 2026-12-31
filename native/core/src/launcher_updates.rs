//! Updates of the launcher itself: the published releases, the package that fits this system,
//! its verified download and its installation. Errors are codes the interface translates, with
//! an optional detail after `|`.
mod download;
mod install;
mod policy;
mod storage;
#[cfg(test)]
mod test_support;

pub use download::{Downloaded, Progress, download};
pub use install::{Installation, install_system_package};
pub use policy::distro_format;
pub use storage::{clear, remove_obsolete};

use serde::{Deserialize, Serialize};
use std::time::Duration;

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
impl UpdateInfo {
    /// The package chosen for this system.
    pub fn package(&self) -> Option<&Package> {
        let suits =
            |package: &&Package| policy::package_matches_format(&package.name, &self.format);
        self.packages
            .iter()
            .filter(suits)
            .find(|package| Some(package.id) == self.preferred)
            .or_else(|| self.packages.iter().find(suits))
    }
    /// Whether the launcher can install it. A loose AppImage only replaces another AppImage.
    pub fn installs_itself(&self) -> bool {
        self.package().is_some() && (self.format != ".appimage" || self.appimage)
    }
}

/// Where releases are listed and packages are published.
pub struct Repository {
    pub releases: String,
    pub downloads: String,
}
impl Default for Repository {
    fn default() -> Self {
        Self {
            // Not /releases/latest, which skips the versions of the experimental channel.
            releases: "https://api.github.com/repos/pelicanux/PeliGames/releases?per_page=30"
                .into(),
            downloads: "https://github.com/pelicanux/PeliGames/releases/download/".into(),
        }
    }
}

/// The running launcher and what may replace it.
#[derive(Clone, Debug)]
pub struct Current {
    pub version: String,
    pub format: &'static str,
    pub appimage: bool,
    pub experimental: bool,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("PeliGames")
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|_| "network".into())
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
    let arch = match std::env::consts::ARCH {
        "x86_64" => name.contains("amd64") || name.contains("x86_64"),
        "aarch64" => name.contains("arm64") || name.contains("aarch64"),
        _ => false,
    };
    arch && !name.contains('/') && !name.contains('\\') && !name.contains("..")
}

fn select(bytes: &[u8], current: &Current, downloads: &str) -> Result<UpdateInfo, String> {
    let releases: Vec<Release> = serde_json::from_slice(bytes).map_err(|_| "invalidRelease")?;
    let mut info = UpdateInfo {
        current: current.version.clone(),
        latest: None,
        available: false,
        notes: String::new(),
        packages: vec![],
        preferred: None,
        appimage: current.appimage,
        format: current.format.into(),
        experimental: false,
    };
    if let Some(release) = newest(releases, current.experimental) {
        info.available = is_newer(&release.tag_name, &current.version)?;
        info.experimental = release.prerelease;
        info.latest = Some(release.tag_name);
        info.notes = release.body.unwrap_or_default();
        info.packages = release
            .assets
            .into_iter()
            .filter(|package| {
                compatible(&package.name)
                    && policy::package_matches_format(&package.name, current.format)
                    && package.browser_download_url.starts_with(downloads)
            })
            .collect();
        info.preferred = info.packages.first().map(|package| package.id);
    }
    Ok(info)
}

pub async fn check(repository: &Repository, current: &Current) -> Result<UpdateInfo, String> {
    let response = client()?
        .get(&repository.releases)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| "network")?;
    match response.status() {
        reqwest::StatusCode::NOT_FOUND => return select(b"[]", current, &repository.downloads),
        reqwest::StatusCode::FORBIDDEN | reqwest::StatusCode::TOO_MANY_REQUESTS => {
            return Err("rateLimit".into());
        }
        _ => {}
    }
    let bytes = response
        .error_for_status()
        .map_err(|_| "network")?
        .bytes()
        .await
        .map_err(|_| "network")?;
    select(&bytes, current, &repository.downloads)
}

#[cfg(test)]
mod tests;
