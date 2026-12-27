//! Locates umu-run and installs the official portable release when the system has none.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[cfg(unix)]
use std::os::unix::{fs::PermissionsExt, io::AsRawFd};
use std::{
    ffi::OsStr,
    fs,
    future::Future,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

const REPO: &str = "Open-Wine-Components/umu-launcher";
const MAX_PACKAGE: u64 = 16 * 1024 * 1024;
/// Release metadata; the real answer has a few tens of KiB.
const MAX_RELEASE: u64 = 4 * 1024 * 1024;
const STAGING: &str = ".download-";
const MANIFEST: &str = ".current-";
const CANCELLED: &str = "Preparação do UMU cancelada.";

/// Polled while waiting for the network or for another installation.
pub type Cancelled<'a> = &'a (dyn Fn() -> bool + Sync);

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}
#[derive(Serialize, Deserialize)]
struct Installed {
    version: String,
    source: String,
    sha256: String,
}
/// A release package whose size and published checksum were already verified.
struct Package {
    version: String,
    source: String,
    bytes: Vec<u8>,
}

fn safe_version(value: &str) -> bool {
    !value.is_empty()
        && value.len() < 80
        && ![".", ".."].contains(&value)
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn cached(base: &Path) -> Option<PathBuf> {
    let installed: Installed =
        serde_json::from_slice(&fs::read(base.join("current.json")).ok()?).ok()?;
    if !safe_version(&installed.version) {
        return None;
    }
    let path = base.join(&installed.version).join("umu/umu-run");
    let bytes = fs::read(&path).ok()?;
    if format!("{:x}", Sha256::digest(&bytes)) != installed.sha256 {
        return None;
    }
    crate::installation_validation::executable_file(&path).then_some(path)
}

fn system(search: Option<&OsStr>, home: &Path) -> Result<Option<PathBuf>, String> {
    if let Some(paths) = search {
        for directory in std::env::split_paths(paths) {
            let candidate = directory.join("umu-run");
            if crate::installation_validation::executable_file(&candidate) {
                return candidate.canonicalize().map(Some).map_err(|e| e.to_string());
            }
        }
    }
    let local = home.join(".local/bin/umu-run");
    Ok(crate::installation_validation::executable_file(&local).then_some(local))
}

/// The umu-run available right now, without touching the network.
pub fn installed(base: &Path, home: &Path) -> Result<Option<PathBuf>, String> {
    installed_on(std::env::var_os("PATH").as_deref(), base, home)
}

/// `search` is the PATH to look in, so tests do not depend on the machine's own UMU.
pub(crate) fn installed_on(
    search: Option<&OsStr>,
    base: &Path,
    home: &Path,
) -> Result<Option<PathBuf>, String> {
    Ok(system(search, home)?.or_else(|| cached(base)))
}

/// The system's umu-run, or the portable release in `base`, downloaded on first use.
/// Blocks on the network: never call it from the UI thread.
pub fn resolve(base: &Path, home: &Path, cancelled: Cancelled) -> Result<PathBuf, String> {
    if let Some(path) = system(std::env::var_os("PATH").as_deref(), home)? {
        return Ok(path);
    }
    ensure_at(base, cancelled).map_err(|error| {
        if cancelled() {
            CANCELLED.into()
        } else {
            format!("Não foi possível preparar o UMU automaticamente: {error}")
        }
    })
}

struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// Preserve the zipapp unchanged (including its bundled license notices). The upstream
// umu_run.py symlink is only an alias and is not needed by our direct invocation.
fn extract(bytes: &[u8], dest: &Path) -> Result<(), String> {
    let mut archive = tar::Archive::new(Cursor::new(bytes));
    let mut total = 0;
    for entry in archive.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.into_owned();
        if path == Path::new("umu/umu_run.py")
            && entry.header().entry_type().is_symlink()
            && entry.link_name().map_err(|e| e.to_string())?.as_deref()
                == Some(Path::new("umu-run"))
        {
            continue;
        }
        if path != Path::new("umu") && path != Path::new("umu/umu-run") {
            return Err("Caminho inesperado no pacote UMU.".into());
        }
        if !(entry.header().entry_type().is_file() || entry.header().entry_type().is_dir()) {
            return Err("Tipo de arquivo inválido no pacote UMU.".into());
        }
        total += entry.size();
        if total > MAX_PACKAGE {
            return Err("Pacote UMU excede o limite de tamanho.".into());
        }
        if !entry.unpack_in(dest).map_err(|e| e.to_string())? {
            return Err("Caminho inválido no pacote UMU.".into());
        }
    }
    let run = dest.join("umu/umu-run");
    let mut signature = [0; 26];
    let count = fs::File::open(&run)
        .map_err(|_| "Pacote UMU não contém umu-run.")?
        .read(&mut signature)
        .map_err(|e| e.to_string())?;
    if !signature[..count].starts_with(b"#!/usr/bin/env python3\nPK") {
        return Err("Executável portátil UMU inválido.".into());
    }
    #[cfg(unix)]
    fs::set_permissions(&run, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    Ok(())
}

/// The portable package of an official release and its published SHA-256.
fn portable_asset(release: &Release) -> Result<(&Asset, &str), String> {
    if !safe_version(&release.tag_name) {
        return Err("Versão UMU inválida.".into());
    }
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == format!("umu-launcher-{}-zipapp.tar", release.tag_name))
        .ok_or("A versão oficial não oferece o pacote portátil UMU esperado.")?;
    if asset.size == 0
        || asset.size > MAX_PACKAGE
        || !asset
            .browser_download_url
            .starts_with(&format!("https://github.com/{REPO}/releases/download/"))
    {
        return Err("Download UMU inválido.".into());
    }
    let expected = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|d| d.len() == 64 && d.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or("O pacote UMU não fornece checksum SHA-256.")?;
    Ok((asset, expected))
}

fn verify(bytes: &[u8], size: u64, sha256: &str) -> Result<(), String> {
    if bytes.len() as u64 != size
        || format!("{:x}", Sha256::digest(bytes)) != sha256.to_lowercase()
    {
        return Err("Verificação do download UMU falhou.".into());
    }
    Ok(())
}

async fn read_limited(mut response: reqwest::Response, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if (bytes.len() + chunk.len()) as u64 > limit {
            return Err("Download UMU excede o limite.".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn download() -> Result<Package, String> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .user_agent("PeliGames/0.0.1")
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .send()
        .await
        .map_err(|e| format!("Não foi possível consultar o UMU: {e}"))?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let release: Release = serde_json::from_slice(&read_limited(response, MAX_RELEASE).await?)
        .map_err(|e| format!("Resposta inválida ao consultar o UMU: {e}"))?;
    let (asset, expected) = portable_asset(&release)?;
    let response = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(|e| format!("Falha ao baixar UMU: {e}"))?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let bytes = read_limited(response, MAX_PACKAGE).await?;
    verify(&bytes, asset.size, expected)?;
    Ok(Package {
        source: asset.browser_download_url.clone(),
        version: release.tag_name,
        bytes,
    })
}

/// Staging files of an installation cut short by a crash or power loss. Only with the
/// lock held: nobody else is installing.
fn remove_leftovers(base: &Path) {
    for entry in fs::read_dir(base).into_iter().flatten().flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(STAGING) {
            let _ = fs::remove_dir_all(entry.path());
        } else if name.starts_with(MANIFEST) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn install(base: &Path, package: Package) -> Result<PathBuf, String> {
    let staging = Staging(base.join(format!("{STAGING}{}", uuid::Uuid::new_v4())));
    fs::create_dir(&staging.0).map_err(|e| e.to_string())?;
    extract(&package.bytes, &staging.0)?;
    let executable_hash = format!(
        "{:x}",
        Sha256::digest(fs::read(staging.0.join("umu/umu-run")).map_err(|e| e.to_string())?)
    );
    let dest = base.join(&package.version);
    if dest.exists() {
        fs::remove_dir_all(&dest).map_err(|e| e.to_string())?;
    }
    fs::rename(&staging.0, &dest).map_err(|e| e.to_string())?;
    let manifest = base.join(format!("{MANIFEST}{}.json", uuid::Uuid::new_v4()));
    fs::write(
        &manifest,
        serde_json::to_vec_pretty(&Installed {
            version: package.version,
            source: package.source,
            sha256: executable_hash,
        })
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(&manifest, base.join("current.json")).map_err(|e| e.to_string())?;
    cached(base).ok_or("Instalação UMU não pôde ser validada.".into())
}

fn ensure_at(base: &Path, cancelled: Cancelled) -> Result<PathBuf, String> {
    let mut python = std::process::Command::new("python3");
    peligames_mod_config::process::host_environment(&mut python);
    let supported = python
        .args([
            "-c",
            "import sys; sys.exit(0 if sys.version_info >= (3, 10) else 1)",
        ])
        .status()
        .is_ok_and(|status| status.success());
    if !supported {
        return Err(
            "O UMU portátil precisa do Python 3.10 ou mais recente instalado no sistema.".into(),
        );
    }
    ensure_with(base, cancelled, download())
}

fn ensure_with(
    base: &Path,
    cancelled: Cancelled,
    download: impl Future<Output = Result<Package, String>> + Send,
) -> Result<PathBuf, String> {
    if let Some(path) = cached(base) {
        return Ok(path);
    }
    fs::create_dir_all(base).map_err(|e| e.to_string())?;
    let _lock = lock(base, cancelled)?;
    // Another process may have finished the same installation while this one waited.
    if let Some(path) = cached(base) {
        return Ok(path);
    }
    remove_leftovers(base);
    if cancelled() {
        return Err(CANCELLED.into());
    }
    // A separate thread lets synchronous callers and callers already inside an
    // async runtime share this resolver.
    let package = std::thread::scope(|scope| {
        scope
            .spawn(|| {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())?
                    .block_on(async {
                        tokio::select! {
                            result = download => result,
                            _ = async {
                                while !cancelled() {
                                    tokio::time::sleep(Duration::from_millis(100)).await;
                                }
                            } => Err(CANCELLED.into()),
                        }
                    })
            })
            .join()
            .map_err(|_| "Falha ao preparar download do UMU.".to_string())?
    })?;
    install(base, package)
}

/// Serializes installations across processes; released when the file is dropped.
fn lock(base: &Path, cancelled: Cancelled) -> Result<fs::File, String> {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.join(".install.lock"))
        .map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        let start = Instant::now();
        while unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() != std::io::ErrorKind::WouldBlock {
                return Err(format!(
                    "Não foi possível bloquear a instalação UMU: {error}"
                ));
            }
            if cancelled() {
                return Err(CANCELLED.into());
            }
            if start.elapsed() > Duration::from_secs(180) {
                return Err("Outra instalação do UMU ainda está em andamento.".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    Ok(lock)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    const ZIPAPP: &[u8] = b"#!/usr/bin/env python3\nPK fixture";

    struct Base(PathBuf);
    impl Base {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!("peligames-umu-{}", uuid::Uuid::new_v4())))
        }
        fn leftovers(&self) -> Vec<String> {
            fs::read_dir(&self.0)
                .into_iter()
                .flatten()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name != ".install.lock")
                .collect()
        }
    }
    impl Drop for Base {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        for (path, content) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(content.len() as u64);
            header.set_mode(0o644);
            builder.append_data(&mut header, path, *content).unwrap();
        }
        let mut alias = tar::Header::new_gnu();
        alias.set_entry_type(tar::EntryType::Symlink);
        alias.set_size(0);
        builder
            .append_link(&mut alias, "umu/umu_run.py", "umu-run")
            .unwrap();
        builder.into_inner().unwrap()
    }
    fn package(version: &str, bytes: Vec<u8>) -> Package {
        Package {
            version: version.into(),
            source: format!("https://github.com/{REPO}/releases/download/{version}/fixture"),
            bytes,
        }
    }
    fn release(url: &str, digest: Option<&str>) -> Release {
        Release {
            tag_name: "1.4.0".into(),
            assets: vec![Asset {
                name: "umu-launcher-1.4.0-zipapp.tar".into(),
                browser_download_url: url.into(),
                size: 10,
                digest: digest.map(Into::into),
            }],
        }
    }

    #[test]
    fn downloads_once_then_reuses_only_an_intact_cache() {
        let base = Base::new();
        let bytes = archive(&[("umu/umu-run", ZIPAPP)]);
        let run = ensure_with(&base.0, &|| false, async {
            Ok(package("1.4.0", bytes.clone()))
        })
        .unwrap();
        assert_eq!(run, base.0.join("1.4.0/umu/umu-run"));
        assert_eq!(fs::read(&run).unwrap(), ZIPAPP);
        assert!(!base.0.join("1.4.0/umu/umu_run.py").exists());
        assert!(!base.leftovers().iter().any(|name| name.starts_with('.')));

        let offline = || async { Err::<Package, String>("offline".into()) };
        assert_eq!(ensure_with(&base.0, &|| false, offline()).unwrap(), run);

        // A tampered executable is never launched: it is fetched again.
        fs::write(&run, b"#!/usr/bin/env python3\nPK tampered").unwrap();
        assert_eq!(cached(&base.0), None);
        assert_eq!(
            ensure_with(&base.0, &|| false, offline()).unwrap_err(),
            "offline"
        );
        ensure_with(&base.0, &|| false, async { Ok(package("1.4.0", bytes)) }).unwrap();
        assert_eq!(fs::read(&run).unwrap(), ZIPAPP);
    }

    #[test]
    fn the_given_search_path_wins_over_the_home_and_the_downloaded_copy() {
        let base = Base::new();
        let place = |directory: &str| {
            let file = base.0.join(directory).join("umu-run");
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, "#!/bin/sh\n").unwrap();
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            file.canonicalize().unwrap()
        };
        let (umu, home) = (base.0.join("runners/umu"), base.0.join("home"));
        let found = |search: Option<&OsStr>| installed_on(search, &umu, &home).unwrap();
        fs::create_dir_all(&umu).unwrap();
        assert_eq!(found(None), None);
        let bytes = archive(&[("umu/umu-run", ZIPAPP)]);
        let downloaded = install(&umu, package("1.4.0", bytes)).unwrap();
        assert_eq!(found(None), Some(downloaded));
        let local = place("home/.local/bin");
        assert_eq!(found(None), Some(local));
        let system = place("bin");
        assert_eq!(found(Some(base.0.join("bin").as_os_str())), Some(system));
    }

    #[test]
    fn cancelling_a_stalled_download_leaves_nothing_behind_and_frees_the_lock() {
        let base = Base::new();
        let cancel = AtomicBool::new(false);
        let error = std::thread::scope(|scope| {
            scope.spawn(|| {
                std::thread::sleep(Duration::from_millis(150));
                cancel.store(true, Ordering::Release);
            });
            ensure_with(
                &base.0,
                &|| cancel.load(Ordering::Acquire),
                std::future::pending(),
            )
            .unwrap_err()
        });
        assert_eq!(error, CANCELLED);
        assert!(base.leftovers().is_empty());
        let bytes = archive(&[("umu/umu-run", ZIPAPP)]);
        ensure_with(&base.0, &|| false, async { Ok(package("1.4.0", bytes)) }).unwrap();
    }

    #[test]
    fn an_interrupted_installation_is_cleaned_up_by_the_next_one() {
        let base = Base::new();
        fs::create_dir_all(base.0.join(".download-crashed/umu")).unwrap();
        fs::write(base.0.join(".current-crashed.json"), "{").unwrap();
        fs::create_dir_all(base.0.join("1.3.0")).unwrap();
        let bytes = archive(&[("umu/umu-run", ZIPAPP)]);
        ensure_with(&base.0, &|| false, async { Ok(package("1.4.0", bytes)) }).unwrap();
        let mut left = base.leftovers();
        left.sort();
        assert_eq!(left, ["1.3.0", "1.4.0", "current.json"]);
    }

    #[test]
    fn unexpected_packages_are_rejected_without_replacing_the_installed_version() {
        let base = Base::new();
        fs::create_dir_all(&base.0).unwrap();
        let good = archive(&[("umu/umu-run", ZIPAPP)]);
        let run = install(&base.0, package("1.4.0", good)).unwrap();
        for bytes in [
            archive(&[("umu/umu-run", ZIPAPP), ("umu/extra", b"x")]),
            archive(&[("umu/umu-run", b"#!/bin/sh\n")]),
            archive(&[]),
        ] {
            assert!(install(&base.0, package("1.5.0", bytes)).is_err());
            assert_eq!(cached(&base.0), Some(run.clone()));
            assert!(!base.leftovers().iter().any(|name| name.starts_with('.')));
        }
    }

    #[test]
    fn only_official_assets_with_a_matching_checksum_are_accepted() {
        let official = format!("https://github.com/{REPO}/releases/download/1.4.0/umu.tar");
        let sha = format!("{:x}", Sha256::digest(b"0123456789"));
        let digest = format!("sha256:{sha}");
        let valid = release(&official, Some(&digest));
        assert_eq!(portable_asset(&valid).unwrap().1, sha);
        assert!(portable_asset(&release(&official, None)).is_err());
        assert!(portable_asset(&release("https://example.com/umu.tar", Some(&digest))).is_err());

        verify(b"0123456789", 10, &sha).unwrap();
        assert!(verify(b"0123456780", 10, &sha).is_err());
        assert!(verify(b"0123456789", 11, &sha).is_err());
    }
}
