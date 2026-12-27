use crate::{files, release, validate_runtime_at, versions, Failure};
use peligames_archive::unpack_tar_xz as unpack;
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
static INSTALLING: AtomicBool = AtomicBool::new(false);
pub type Progress = Arc<dyn Fn(InstallProgress) + Send + Sync>;
#[derive(Clone)]
pub struct InstallProgress {
    pub phase: &'static str,
    pub downloaded: u64,
    pub total: Option<u64>,
}
/// The project only publishes packages for this architecture.
pub fn supported_platform() -> bool {
    std::env::consts::ARCH == "x86_64"
}
pub async fn install(
    storage: PathBuf,
    backend: String,
    version: Option<String>,
    on_progress: Progress,
) -> Result<(), String> {
    if INSTALLING.swap(true, Ordering::AcqRel) {
        return Err(Failure::Busy.into());
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            INSTALLING.store(false, Ordering::Release);
        }
    }
    let _guard = Guard;
    if !supported_platform() {
        return Err(Failure::Platform.into());
    }
    let latest = versions::latest(&storage, &backend)?;
    let selected_release = if version.as_deref() == Some(release(&backend)?.0) {
        versions::builtin(&backend)?
    } else {
        latest
    };
    if version
        .as_ref()
        .is_some_and(|v| v != &selected_release.version)
    {
        return Err(Failure::CatalogChanged.into());
    }
    if !versions::compatible(&backend, &selected_release.version) {
        return Err(Failure::HostOutdated.into());
    }
    let url = selected_release.url.clone();
    let hash = selected_release.hash.clone();
    on_progress(InstallProgress {
        phase: "connecting",
        downloaded: 0,
        total: None,
    });
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|_| Failure::Network)?;
    let total = response.content_length().filter(|n| *n > 0);
    if total.is_some_and(|n| n > 32 * 1024 * 1024) {
        return Err(Failure::Package.into());
    }
    let mut last_update = std::time::Instant::now();
    on_progress(InstallProgress {
        phase: "downloading",
        downloaded: 0,
        total,
    });
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Failure::Network)? {
        if bytes.len() + chunk.len() > 32 * 1024 * 1024 {
            return Err(Failure::Package.into());
        }
        bytes.extend_from_slice(&chunk);
        if last_update.elapsed() >= std::time::Duration::from_millis(80) {
            on_progress(InstallProgress {
                phase: "downloading",
                downloaded: bytes.len() as u64,
                total,
            });
            last_update = std::time::Instant::now();
        }
    }
    let downloaded = bytes.len() as u64;
    on_progress(InstallProgress {
        phase: "verifying",
        downloaded,
        total,
    });
    let downloaded_hash = format!("{:x}", Sha256::digest(&bytes));
    if hash.as_ref().is_some_and(|h| &downloaded_hash != h) {
        return Err(Failure::Package.into());
    }
    on_progress(InstallProgress {
        phase: "extracting",
        downloaded,
        total,
    });
    let install_progress = on_progress.clone();
    let mut installed_release = selected_release.clone();
    installed_release.hash = Some(downloaded_hash);
    tokio::task::spawn_blocking(move || {
        place(&storage, &backend, &installed_release, &bytes, || {
            install_progress(InstallProgress {
                phase: "installing",
                downloaded,
                total,
            })
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    on_progress(InstallProgress {
        phase: "complete",
        downloaded,
        total,
    });
    Ok(())
}

const STAGE: &str = ".install-mako-";
const PREVIOUS: &str = ".previous-mako-";

/// Extracts a verified package beside the installed versions and publishes it when complete.
fn place(
    storage: &Path,
    backend: &str,
    release: &versions::Release,
    bytes: &[u8],
    installing: impl Fn(),
) -> Result<(), String> {
    files::safe_directory(storage)?;
    let _lock = files::lock(storage)?;
    clear_interrupted(storage)?;
    let destination = versions::location(storage, backend, &release.version)?;
    files::safe_directory(destination.parent().ok_or(Failure::ComponentFolder)?)?;
    let stage = storage.join(format!("{STAGE}{}", uuid::Uuid::new_v4()));
    fs::create_dir(&stage).map_err(|e| e.to_string())?;
    let result = (|| {
        unpack(bytes, &stage).map_err(|_| Failure::Extract)?;
        validate_runtime_at(&stage, backend).map_err(|_| Failure::Package)?;
        installing();
        if destination.exists() && validate_runtime_at(&destination, backend).is_ok() {
            return versions::publish(storage, backend, release);
        }
        for entry in walkdir::WalkDir::new(&stage).contents_first(true) {
            let entry = entry.map_err(|e| e.to_string())?;
            fs::File::open(entry.path())
                .and_then(|f| f.sync_all())
                .map_err(|e| e.to_string())?;
        }
        let previous = storage.join(format!("{PREVIOUS}{}", uuid::Uuid::new_v4()));
        let replacing = destination.exists();
        if replacing {
            files::ensure_unloaded(std::slice::from_ref(&destination))?;
            fs::rename(&destination, &previous).map_err(|e| e.to_string())?;
        }
        if let Err(error) = fs::rename(&stage, &destination) {
            if replacing {
                let _ = fs::rename(&previous, &destination);
            }
            return Err(error.to_string());
        }
        fs::File::open(storage)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
        versions::publish(storage, backend, release)?;
        if replacing {
            fs::remove_dir_all(&previous).map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&stage);
    result
}

/// Removes what an interrupted installation left. Nothing uses these folders: one is an
/// extraction that was not published, the other an incomplete version that was replaced.
/// The caller holds the lock of the storage, so no installation is working in them.
fn clear_interrupted(storage: &Path) -> Result<(), String> {
    for entry in fs::read_dir(storage).map_err(|e| e.to_string())?.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let ours = [STAGE, PREVIOUS].iter().any(|own| name.starts_with(own));
        if ours && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            // A leftover that stays does not get in the way of the new version.
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNTIME: [&str; 5] = [
        "bin/mako-launch",
        "bin/mako-cli",
        "lib/libmako-render.so",
        "lib32/libmako-render.so",
        "share/mako-render/vulkan/implicit_layer.d/VkLayer_MAKO_render.json",
    ];

    fn storage() -> PathBuf {
        let name = format!("peligames-mako-install-{}", uuid::Uuid::new_v4());
        let root = std::env::temp_dir().join(name);
        fs::create_dir(&root).unwrap();
        root
    }

    fn package(files: &[&str]) -> Vec<u8> {
        let mut archive = tar::Builder::new(xz2::write::XzEncoder::new(Vec::new(), 1));
        for file in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(7);
            header.set_mode(0o700);
            archive
                .append_data(&mut header, file, &b"fixture"[..])
                .unwrap();
        }
        archive.into_inner().unwrap().finish().unwrap()
    }

    fn names(root: &Path) -> Vec<String> {
        let entries = fs::read_dir(root).unwrap().flatten();
        let mut names: Vec<_> = entries
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn an_interrupted_installation_is_cleared_by_the_next_one() {
        let root = storage();
        for leftover in [
            ".install-mako-1/bin",
            ".previous-mako-2",
            "profiles",
            ".install-other",
        ] {
            fs::create_dir_all(root.join(leftover)).unwrap();
        }
        std::os::unix::fs::symlink(root.join("profiles"), root.join(".install-mako-link")).unwrap();
        let release = versions::builtin("mako").unwrap();
        place(&root, "mako", &release, &package(&RUNTIME), || ()).unwrap();
        assert_eq!(
            names(&root),
            [
                ".install-mako-link",
                ".install-other",
                ".peligames-config.lock",
                "mako",
                "profiles"
            ]
        );
        assert!(versions::installed(&root, "mako").unwrap()[0].current);
        fs::remove_dir_all(root).unwrap();
    }

    /// Both are refused before anything is downloaded.
    #[tokio::test]
    async fn versions_that_changed_or_need_a_newer_launcher_are_refused() {
        let root = storage();
        let ask = |version: &str| {
            let version = Some(version.to_owned());
            install(root.clone(), "mako".into(), version, Arc::new(|_| ()))
        };
        assert_eq!(
            ask("5.0.9").await.unwrap_err(),
            Failure::CatalogChanged.code()
        );
        let builtin = versions::builtin("mako").unwrap();
        let newer = serde_json::json!({
            "version": "6.0.0",
            "url": builtin.url.replace(&builtin.version, "6.0.0"),
        });
        let known = serde_json::json!({"checked": 0, "release": newer});
        fs::create_dir(root.join("mako")).unwrap();
        fs::write(root.join("mako/release.json"), known.to_string()).unwrap();
        assert_eq!(
            ask("6.0.0").await.unwrap_err(),
            Failure::HostOutdated.code()
        );
        assert_eq!(names(&root.join("mako")), ["release.json"]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_bad_package_is_refused_without_leaving_files() {
        let root = storage();
        let release = versions::builtin("mako").unwrap();
        let place = |bytes: &[u8]| place(&root, "mako", &release, bytes, || ()).unwrap_err();
        assert_eq!(place(&package(&RUNTIME[1..])), Failure::Package.code());
        assert_eq!(place(b"not an archive"), Failure::Extract.code());
        assert!(!names(&root).iter().any(|name| name.starts_with(STAGE)));
        assert!(versions::installed(&root, "mako").unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
