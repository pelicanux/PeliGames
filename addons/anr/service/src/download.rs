//! Official packages: finds the newest release, downloads it and replaces the stored one.
use crate::{
    component::Package,
    failure::{Failure, Result},
};
use peligames_addon_kit::protocol::TransferProgress;
use serde::Deserialize;
use std::{
    fs,
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

const RELEASES: &str = "https://api.github.com/repos/apex-compute/ANR/releases";
const MIB: u64 = 1024 * 1024;

pub type Progress = Arc<dyn Fn(TransferProgress) + Send + Sync>;

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct Release {
    #[serde(default)]
    draft: bool,
    tag_name: String,
    assets: Vec<Asset>,
}

impl Release {
    fn asset(&self, matches: impl Fn(&str) -> bool) -> Option<&Asset> {
        self.assets.iter().find(|asset| matches(&asset.name))
    }
}

struct Archive {
    url: String,
    limit: u64,
    /// Folder of a ZIP inside the package; the recorder is a single tar.gz.
    folder: Option<&'static str>,
}

struct Offer {
    version: String,
    archives: Vec<Archive>,
}

/// The newest release that has everything the package needs.
fn offer(package: Package, releases: &[Release]) -> Option<Offer> {
    let archive = |asset: &Asset, limit, folder| Archive {
        url: asset.browser_download_url.clone(),
        limit,
        folder,
    };
    releases
        .iter()
        .filter(|release| !release.draft)
        .find_map(|release| match package {
            Package::Anr => {
                let full = release.asset(|name| name.ends_with("-full.zip"))?;
                let addon = release.asset(|name| name.ends_with("-addon.zip"))?;
                Some(Offer {
                    version: release.tag_name.clone(),
                    archives: vec![
                        archive(full, 64 * MIB, Some("full")),
                        archive(addon, 32 * MIB, Some("addon")),
                    ],
                })
            }
            Package::Recorder => {
                let version = |name: &str| {
                    let version = name.strip_prefix("nr-record-")?;
                    version.strip_suffix("-linux.tar.gz").map(str::to_owned)
                };
                let asset = release.asset(|name| version(name).is_some())?;
                Some(Offer {
                    version: version(&asset.name)?,
                    archives: vec![archive(asset, 64 * MIB, None)],
                })
            }
        })
}

pub async fn fetch(root: PathBuf, package: Package, progress: Progress) -> Result<()> {
    let network = |error: reqwest::Error| Failure::Network(error.to_string());
    let client = reqwest::Client::builder()
        .user_agent("PeliGames")
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(network)?;
    notify(&progress, "connecting", 0, None);
    let list = bytes(&client, RELEASES, 4 * MIB, &progress).await?;
    let releases: Vec<Release> =
        serde_json::from_slice(&list).map_err(|e| Failure::Network(e.to_string()))?;
    let offer = offer(package, &releases).ok_or(Failure::NoRelease)?;
    let mut archives = Vec::new();
    for archive in offer.archives {
        let content = bytes(&client, &archive.url, archive.limit, &progress).await?;
        archives.push((archive.folder, content));
    }
    notify(&progress, "extracting", 0, None);
    store(&root, package, &offer.version, &archives)
}

/// The stored package is replaced only by a complete one.
fn store(
    root: &Path,
    package: Package,
    version: &str,
    archives: &[(Option<&str>, Vec<u8>)],
) -> Result<()> {
    let target = package.folder(root);
    let stage = target.with_extension("staging");
    let clear = || match fs::remove_dir_all(&stage) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    };
    clear()?;
    fs::create_dir_all(&stage)?;
    let prepared = archives
        .iter()
        .try_for_each(|(folder, bytes)| match folder {
            Some(folder) => unzip(bytes, &stage.join(folder)),
            None => peligames_archive::unpack_tar_gz(bytes, &stage).map_err(Failure::Package),
        })
        .and_then(|()| {
            if package.complete(&stage) {
                Ok(fs::write(stage.join("version.txt"), version)?)
            } else {
                Err(Failure::Package("incomplete package".into()))
            }
        })
        .and_then(|()| package.remove(root))
        .and_then(|()| Ok(fs::rename(&stage, &target)?));
    if prepared.is_err() {
        let _ = clear();
    }
    prepared
}

fn unzip(bytes: &[u8], folder: &Path) -> Result<()> {
    let package = |error: zip::result::ZipError| Failure::Package(error.to_string());
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(package)?;
    fs::create_dir_all(folder)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(package)?;
        let path = entry
            .enclosed_name()
            .map(|name| folder.join(name))
            .ok_or_else(|| Failure::Package("unsafe path in the archive".into()))?;
        if entry.is_dir() {
            fs::create_dir_all(&path)?;
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut entry, &mut fs::File::create(&path)?)?;
    }
    Ok(())
}

async fn bytes(
    client: &reqwest::Client,
    url: &str,
    limit: u64,
    progress: &Progress,
) -> Result<Vec<u8>> {
    let network = |error: reqwest::Error| Failure::Network(error.to_string());
    let too_large = || Failure::Package("larger than the size limit".into());
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(network)?;
    let total = response.content_length();
    if total.is_some_and(|total| total > limit) {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    let mut last = Instant::now();
    notify(progress, "downloading", 0, total);
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        if bytes.len() as u64 + chunk.len() as u64 > limit {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
        if last.elapsed() >= Duration::from_millis(200) {
            notify(progress, "downloading", bytes.len() as u64, total);
            last = Instant::now();
        }
    }
    notify(progress, "downloading", bytes.len() as u64, total);
    Ok(bytes)
}

fn notify(progress: &Progress, phase: &'static str, downloaded: u64, total: Option<u64>) {
    progress(TransferProgress {
        phase,
        downloaded,
        total,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;
    use std::io::Write;

    fn releases(json: serde_json::Value) -> Vec<Release> {
        serde_json::from_value(json).unwrap()
    }

    fn release(tag: &str, draft: bool, names: &[&str]) -> serde_json::Value {
        let assets: Vec<_> = names
            .iter()
            .map(|name| serde_json::json!({"name": name, "browser_download_url": format!("https://example.com/{name}")}))
            .collect();
        serde_json::json!({"tag_name": tag, "draft": draft, "assets": assets})
    }

    #[test]
    fn the_newest_release_with_every_file_is_offered() {
        let list = releases(serde_json::json!([
            release(
                "draft",
                true,
                &["d-full.zip", "d-addon.zip", "nr-record-9-linux.tar.gz"]
            ),
            release("partial", false, &["p-full.zip"]),
            release("good", false, &["g-full.zip", "g-addon.zip"]),
            release(
                "tools",
                false,
                &["nr-record-1.2-windows.zip", "nr-record-1.2-linux.tar.gz"]
            ),
        ]));
        let anr = offer(Package::Anr, &list).unwrap();
        assert_eq!((anr.version.as_str(), anr.archives.len()), ("good", 2));
        assert_eq!(offer(Package::Recorder, &list).unwrap().version, "1.2");
        assert!(offer(Package::Anr, &list[..2]).is_none());
    }

    fn zip(files: &[&str]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in files {
            writer
                .start_file(*name, zip::write::FileOptions::default())
                .unwrap();
            writer.write_all(b"new").unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn an_incomplete_package_does_not_replace_the_stored_one() {
        let files = Fixture::new();
        files.anr();
        let full = zip(&["game/dxgi.dll"]);
        let refused = store(
            &files.root,
            Package::Anr,
            "2",
            &[(Some("full"), full.clone())],
        );
        assert!(matches!(refused, Err(Failure::Package(_))));
        assert_eq!(Package::Anr.version(&files.root).as_deref(), Some("FG-V.1"));
        assert!(Package::Anr.ready(&files.root));

        let addon = zip(&["Apex Neural Rendering FG/dlssg/nvngx_dlssg.dll"]);
        let archives = [(Some("full"), full), (Some("addon"), addon)];
        store(&files.root, Package::Anr, "2", &archives).unwrap();
        assert_eq!(Package::Anr.version(&files.root).as_deref(), Some("2"));
        assert!(!files.root.join("anr-fg.staging").exists());
    }
}
