//! Download of the official launcher installers, only from the hosts of each publisher.
use crate::{installation_records::write_json, prefix_preparation::check_cancelled};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

const MAX_INSTALLER_BYTES: u64 = 1024 * 1024 * 1024;
const REDIRECTED: &str = "Redirecionamento do instalador não autorizado.";

/// An installer on disk and where it came from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DownloadedInstaller {
    pub path: PathBuf,
    /// Address that served the file, after redirects.
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
}

const RECORD: &str = "installer-download.json";

impl DownloadedInstaller {
    /// The launcher whose installer ran in `directory`.
    pub(crate) fn launcher_of(directory: &Path) -> Option<String> {
        let record = fs::read(directory.join(RECORD)).ok()?;
        let record: serde_json::Value = serde_json::from_slice(&record).ok()?;
        record.get("launcher")?.as_str().map(str::to_owned)
    }

    /// Keeps in the launcher's folder which file installed it, with which runner.
    pub(crate) fn record(&self, directory: &Path, id: &str, proton: &str) -> Result<(), String> {
        #[derive(Serialize)]
        struct Record<'a> {
            launcher: &'a str,
            url: &'a str,
            sha256: &'a str,
            bytes: u64,
            proton: &'a str,
        }
        write_json(
            &directory.join(RECORD),
            &Record { launcher: id, url: &self.url, sha256: &self.sha256, bytes: self.bytes, proton },
        )
        .map_err(|e| format!("Não foi possível guardar o registro do download: {e}"))
    }
}

/// Whether the publisher of the launcher called `id` serves its installer from `url`.
/// Akamai is shared by many companies, so only the exact hosts of each one are accepted there.
fn trusted_host(id: &str, url: &reqwest::Url) -> bool {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return false;
    }
    let host = url.host_str().unwrap_or_default();
    let under = |domain: &str| {
        host.strip_suffix(domain).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    };
    match id {
        "ubisoft-connect" => host == "ubistatic3-a.akamaihd.net" || under("ubisoft.com"),
        "ea-app" => host == "origin-a.akamaihd.net" || under("ea.com") || under("origin.com"),
        "battle-net" => under("battle.net") || under("blizzard.com"),
        _ => false,
    }
}

fn has_pe_or_msi_magic(path: &Path) -> bool {
    let mut header = [0u8; 8];
    if File::open(path)
        .and_then(|mut f| f.read_exact(&mut header))
        .is_err()
    {
        return false;
    }
    header.starts_with(b"MZ")
        || header.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}

/// Downloads the installer of the launcher called `id`, validating its hosts across redirects,
/// PE/MSI header, maximum size, and optional pinned SHA-256 digest. `received` hears how many bytes
/// arrived and how many there are.
pub async fn download_installer(
    id: &str,
    url: &str,
    destination: &Path,
    expected_sha256: Option<&str>,
    cancel: &AtomicBool,
    received: &dyn Fn(u64, Option<u64>),
) -> Result<DownloadedInstaller, String> {
    check_cancelled(cancel)?;
    let url = reqwest::Url::parse(url).map_err(|e| e.to_string())?;
    if !trusted_host(id, &url) {
        return Err("Origem do instalador não autorizada.".into());
    }
    let launcher = id.to_owned();
    let client = reqwest::Client::builder()
        // A whole installer over a slow connection: the limit of the original launcher.
        .timeout(Duration::from_secs(900))
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() >= 8 {
                return attempt.error("Muitos redirecionamentos no download do instalador.");
            }
            if !trusted_host(&launcher, attempt.url()) {
                return attempt.error(REDIRECTED);
            }
            attempt.follow()
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Falha ao baixar instalador: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Servidor respondeu com erro {} ao baixar o instalador.",
            response.status()
        ));
    }
    if !trusted_host(id, response.url()) {
        return Err(REDIRECTED.into());
    }
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut file = File::create(destination).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let expected = response.content_length().filter(|length| *length > 0);
    let mut total: u64 = 0;
    let mut head = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        check_cancelled(cancel)?;
        total = total.saturating_add(chunk.len() as u64);
        if total > MAX_INSTALLER_BYTES {
            let _ = fs::remove_file(destination);
            return Err("Instalador excede o tamanho máximo permitido (1 GiB).".into());
        }
        if head.len() < 32 {
            let take = (32 - head.len()).min(chunk.len());
            head.extend_from_slice(&chunk[..take]);
        }
        hasher.update(&chunk);
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        received(total, expected);
    }
    file.flush().map_err(|e| e.to_string())?;
    let trimmed = head
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map(|i| &head[i..])
        .unwrap_or(&[]);
    if trimmed.starts_with(b"<") || !has_pe_or_msi_magic(destination) {
        let _ = fs::remove_file(destination);
        return Err("O arquivo baixado não é um instalador Windows válido (PE/MSI).".into());
    }
    let digest = format!("{:x}", hasher.finalize());
    if let Some(expected) = expected_sha256
        && !expected.eq_ignore_ascii_case(&digest)
    {
        let _ = fs::remove_file(destination);
        return Err("SHA-256 do instalador não confere com a receita oficial.".into());
    }
    Ok(DownloadedInstaller {
        path: destination.to_owned(),
        url: response.url().to_string(),
        sha256: digest,
        bytes: total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trusted(id: &str, url: &str) -> bool {
        trusted_host(id, &reqwest::Url::parse(url).unwrap())
    }

    #[test]
    fn each_launcher_only_downloads_from_its_publisher() {
        for recipe in crate::game_installation::launcher_recipes().unwrap() {
            assert!(trusted(&recipe.id, &recipe.download.url), "{}", recipe.id);
        }
        assert!(trusted("ea-app", "https://download.ea.com/x"));
        assert!(trusted("ubisoft-connect", "https://ubisoft.com:443/x"));
        for (id, url) in [
            ("ea-app", "http://ea.com/x"),
            ("ea-app", "https://ea.com.evil.test/x"),
            ("ea-app", "https://evil-ea.com/x"),
            ("ea-app", "https://user@ea.com/x"),
            ("ea-app", "https://ea.com:8443/x"),
            ("ea-app", "https://localhost/x"),
            // The same shared network, but somebody else's address in it.
            ("ea-app", "https://attacker.akamaihd.net/x"),
            ("ea-app", "https://ubistatic3-a.akamaihd.net/x"),
            ("ubisoft-connect", "https://origin-a.akamaihd.net/x"),
            ("battle-net", "https://origin-a.akamaihd.net/x"),
            ("battle-net", "https://www.ea.com/x"),
            ("unknown", "https://www.ea.com/x"),
        ] {
            assert!(!trusted(id, url), "{id} {url}");
        }
    }

    #[test]
    fn a_download_that_cannot_be_recorded_is_an_error() {
        let file = std::env::temp_dir().join(format!("peligames-record-{}", uuid::Uuid::new_v4()));
        fs::write(&file, b"not a folder").unwrap();
        let error = DownloadedInstaller::default().record(&file, "ea-app", "/runner").unwrap_err();
        assert!(error.starts_with("Não foi possível guardar o registro do download"), "{error}");
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_foreign_address_is_refused_before_any_request() {
        let destination = std::env::temp_dir()
            .join(format!("peligames-foreign-{}/Setup.exe", uuid::Uuid::new_v4()));
        let error = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(download_installer(
                "battle-net",
                "https://attacker.akamaihd.net/Setup.exe",
                &destination,
                None,
                &AtomicBool::new(false),
                &|_, _| {},
            ))
            .unwrap_err();
        assert_eq!(error, "Origem do instalador não autorizada.");
        assert!(!destination.parent().unwrap().exists());
    }
}
