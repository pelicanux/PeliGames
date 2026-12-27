//! Verified download of one package of the offered release.
use super::{Current, Repository, client, policy, storage};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const SAMPLE: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub percent: u64,
    pub bytes_per_second: f64,
    pub received: u64,
    pub total: u64,
}

/// A package that matched the SHA-256 published with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Downloaded {
    pub path: PathBuf,
    pub sha256: String,
}

impl Downloaded {
    /// Detects changes to the file between downloading and installing it.
    pub(super) fn verify(&self) -> Result<(), String> {
        let mut file = fs::File::open(&self.path)
            .map_err(|error| storage::io_error("open package", &self.path, error))?;
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 65536];
        loop {
            let count = file
                .read(&mut buffer)
                .map_err(|error| storage::io_error("read package", &self.path, error))?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        if format!("{:x}", hash.finalize()) == self.sha256 {
            Ok(())
        } else {
            Err("checksum".into())
        }
    }
}

/// Saves the package `id` in `folder`. The release is read again: the caller only names a
/// package, never an address.
pub async fn download(
    repository: &Repository,
    current: &Current,
    id: u64,
    folder: &Path,
    cancel: &AtomicBool,
    emit: &(dyn Fn(Progress) + Sync),
) -> Result<Downloaded, String> {
    tokio::select! {
        result = fetch(repository, current, id, folder, emit) => result,
        () = cancelled(cancel) => Err("cancelled".into()),
    }
}

async fn cancelled(flag: &AtomicBool) {
    while !flag.load(Ordering::Relaxed) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Deletes an unfinished file, including when the download is cancelled.
struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

async fn fetch(
    repository: &Repository,
    current: &Current,
    id: u64,
    folder: &Path,
    emit: &(dyn Fn(Progress) + Sync),
) -> Result<Downloaded, String> {
    let info = super::check(repository, current).await?;
    if info.latest.is_none() {
        return Err("noRelease".into());
    }
    if !info.available {
        return Err("upToDate".into());
    }
    let package = info
        .packages
        .into_iter()
        .find(|package| package.id == id)
        .ok_or("noPackage")?;
    let expected = package
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .filter(|digest| digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("checksumMissing")?
        .to_ascii_lowercase();
    storage::prepare(folder)?;
    let target = folder.join(&package.name);
    let partial = Partial(folder.join(format!("{}{}", package.name, storage::PARTIAL)));
    let mut file = storage::create_partial(&partial.0)?;
    let mut response = client()?
        .get(&package.browser_download_url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|_| "network")?;
    let total = package.size;
    let mut progress = Progress {
        total,
        ..Progress::default()
    };
    emit(progress);
    let mut hash = Sha256::new();
    let mut sampled = (Instant::now(), 0);
    while let Some(chunk) = response.chunk().await.map_err(|_| "network")? {
        progress.received += chunk.len() as u64;
        if progress.received > total {
            return Err("checksum".into());
        }
        file.write_all(&chunk)
            .map_err(|error| storage::io_error("write file", &partial.0, error))?;
        hash.update(&chunk);
        // Sampled by time: the speed changes even while the percentage does not.
        let elapsed = sampled.0.elapsed();
        if elapsed >= SAMPLE || progress.received == total {
            progress.percent = progress.received.saturating_mul(100) / total.max(1);
            progress.bytes_per_second =
                (progress.received - sampled.1) as f64 / elapsed.as_secs_f64().max(0.001);
            emit(progress);
            sampled = (Instant::now(), progress.received);
        }
    }
    file.sync_all()
        .map_err(|error| storage::io_error("sync file", &partial.0, error))?;
    drop(file);
    if progress.received != total || format!("{:x}", hash.finalize()) != expected {
        return Err("checksum".into());
    }
    if policy::package_matches_format(&package.name, ".appimage") {
        fs::set_permissions(&partial.0, fs::Permissions::from_mode(0o755))
            .map_err(|error| storage::io_error("make executable", &partial.0, error))?;
    }
    fs::rename(&partial.0, &target)
        .map_err(|error| storage::io_error("save package", &target, error))?;
    Ok(Downloaded {
        path: target,
        sha256: expected,
    })
}
