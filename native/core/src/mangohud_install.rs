use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
pub type Reporter = Arc<dyn Fn(Progress) + Send + Sync>;
const MAX_SIZE: u64 = 256 * 1024 * 1024;
static OPERATION: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut op) = OPERATION.lock() {
            *op = None;
        }
    }
}
fn begin() -> Result<(Guard, Arc<AtomicBool>), String> {
    let mut op = OPERATION.lock().map_err(|_| "Operação ocupada.")?;
    if op.is_some() {
        return Err("O MangoHUD já está sendo baixado ou instalado.".into());
    }
    let flag = Arc::new(AtomicBool::new(false));
    *op = Some(flag.clone());
    Ok((Guard, flag))
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Ready {
    pub version: String,
    pub sha256: String,
    pub size: u64,
}
#[derive(Clone, Serialize)]
pub struct Progress {
    pub phase: &'static str,
    pub downloaded: u64,
    pub total: u64,
    pub speed_bytes_per_sec: f64,
}
fn progress(report: &Reporter, phase: &'static str, downloaded: u64, total: u64, speed: f64) {
    report(Progress {
        phase,
        downloaded,
        total,
        speed_bytes_per_sec: speed,
    });
}
fn directory() -> Result<PathBuf, String> {
    let dir = crate::mangohud_config::directory()?.join("downloads");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    if fs::symlink_metadata(&dir)
        .map_err(|e| e.to_string())?
        .file_type()
        .is_symlink()
    {
        return Err("Pasta de downloads inválida.".into());
    }
    Ok(dir)
}
fn valid_ready(r: &Ready) -> bool {
    r.sha256.len() == 64
        && r.sha256.bytes().all(|b| b.is_ascii_hexdigit())
        && r.size > 0
        && r.size <= MAX_SIZE
        && r.version.len() < 40
}
fn path_at(dir: &std::path::Path, r: &Ready) -> Result<PathBuf, String> {
    if !valid_ready(r) {
        return Err("Pacote MangoHUD inválido.".into());
    }
    Ok(dir.join(format!("{}.tar.gz", r.sha256)))
}
pub fn mangohud_downloaded() -> Result<Option<Ready>, String> {
    downloaded_at(directory()?)
}
pub fn downloaded_at(dir: PathBuf) -> Result<Option<Ready>, String> {
    crate::mangohud_config::safe_directory(&dir)?;
    let manifest = dir.join("ready.json");
    let Ok(bytes) = fs::read(manifest) else {
        return Ok(None);
    };
    if bytes.len() > 4096 {
        return Ok(None);
    }
    let Ok(r) = serde_json::from_slice::<Ready>(&bytes) else {
        return Ok(None);
    };
    if !valid_ready(&r) {
        return Ok(None);
    }
    let file = path_at(&dir, &r)?;
    Ok(fs::symlink_metadata(file)
        .ok()
        .filter(|m| m.is_file() && !m.file_type().is_symlink() && m.len() == r.size)
        .map(|_| r))
}
fn redirect_allowed(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        )
}
struct Partial(PathBuf);
impl Drop for Partial {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
pub async fn download_mangohud(app: Reporter, version: String) -> Result<Ready, String> {
    download_at(directory()?, app, version).await
}
pub async fn download_at(dir: PathBuf, app: Reporter, version: String) -> Result<Ready, String> {
    crate::mangohud_config::safe_directory(&dir)?;
    let (_guard, cancel) = begin()?;
    if std::env::consts::ARCH != "x86_64" {
        return Err("O pacote oficial disponível requer um sistema x86_64.".into());
    }
    progress(&app, "checking", 0, 0, 0.);
    let release = crate::mangohud_runtime::mangohud_latest_release().await?;
    if release.version != version {
        return Err("A versão estável mudou. Consulte a versão mais recente novamente.".into());
    }
    let digest = release.sha256.ok_or(
        "O GitHub não forneceu o checksum do pacote. Não é possível instalar com segurança.",
    )?;
    let ready = Ready {
        version: release.version,
        sha256: digest,
        size: release.size,
    };
    if !valid_ready(&ready) {
        return Err("Tamanho do pacote inválido.".into());
    }
    let staging = Partial(dir.join(format!(".{}.part", uuid::Uuid::new_v4())));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&staging.0)
        .map_err(|e| e.to_string())?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(1800))
        .user_agent(concat!("PeliGames/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() < 5 && redirect_allowed(attempt.url()) {
                attempt.follow()
            } else {
                attempt.error("Redirecionamento não permitido")
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    if cancel.load(Ordering::Relaxed) {
        return Err("Download cancelado.".into());
    }
    let mut response = client
        .get(release.download_url)
        .send()
        .await
        .map_err(|_| "Falha ao baixar MangoHUD. Verifique a conexão.")?
        .error_for_status()
        .map_err(|_| "O GitHub recusou o download do pacote.")?;
    let mut hash = Sha256::new();
    let mut downloaded = 0;
    let start = Instant::now();
    let mut last = Instant::now();
    progress(&app, "downloading", 0, ready.size, 0.);
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "O download foi interrompido. Tente novamente.")?
    {
        if cancel.load(Ordering::Relaxed) {
            return Err("Download cancelado.".into());
        }
        downloaded += chunk.len() as u64;
        if downloaded > ready.size {
            return Err("Tamanho do pacote diferente do esperado.".into());
        }
        hash.update(&chunk);
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        if last.elapsed() >= Duration::from_millis(100) {
            progress(
                &app,
                "downloading",
                downloaded,
                ready.size,
                downloaded as f64 / start.elapsed().as_secs_f64().max(0.001),
            );
            last = Instant::now();
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return Err("Download cancelado.".into());
    }
    progress(&app, "verifying", downloaded, ready.size, 0.);
    if downloaded != ready.size || format!("{:x}", hash.finalize()) != ready.sha256 {
        return Err("A integridade do pacote não pôde ser confirmada. Baixe novamente.".into());
    }
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    fs::rename(&staging.0, path_at(&dir, &ready)?).map_err(|e| e.to_string())?;
    let manifest = dir.join(format!(".ready-{}.json", uuid::Uuid::new_v4()));
    fs::write(
        &manifest,
        serde_json::to_vec(&ready).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(manifest, dir.join("ready.json")).map_err(|e| e.to_string())?;
    progress(&app, "complete", downloaded, ready.size, 0.);
    Ok(ready)
}
pub fn cancel_mangohud_download() -> Result<(), String> {
    if let Some(flag) = OPERATION.lock().map_err(|_| "Operação ocupada.")?.as_ref() {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}
pub async fn install_mangohud(app: Reporter, appimage: bool) -> Result<(), String> {
    install_at(directory()?, app, appimage).await
}
pub async fn install_at(dir: PathBuf, app: Reporter, appimage: bool) -> Result<(), String> {
    crate::mangohud_config::safe_directory(&dir)?;
    let (_guard, _) = begin()?;
    let ready = downloaded_at(dir.clone())?.ok_or("Baixe o MangoHUD antes de instalar.")?;
    // Never trust a checksum read from a user-writable manifest for root execution.
    let official = crate::mangohud_runtime::mangohud_latest_release().await?;
    if official.version != ready.version
        || official.sha256.as_deref() != Some(&ready.sha256)
        || official.size != ready.size
    {
        return Err("O pacote baixado não corresponde à versão estável atual. Busque e baixe a versão novamente.".into());
    }
    let file = path_at(&dir, &ready)?;
    progress(&app, "authorizing", 0, 0, 0.);
    tokio::task::spawn_blocking(move||{
  if !std::path::Path::new("/usr/bin/pkexec").is_file(){return Err("Instale o Polkit para autorizar a instalação do MangoHUD.".into());}
  // The administrator runs this launcher's own executable; an AppImage that
  // is not installed is mounted where root cannot read it.
  if appimage{return Err("Instale o PeliGames (botão Instalar) para instalar o MangoHUD.".into());}
  let helper=std::env::current_exe().and_then(|path|path.canonicalize()).map_err(|_|"Não foi possível localizar o executável do PeliGames.")?;
  let log=dir.parent().ok_or("Pasta de instalação inválida.")?.join("installation.log");
  let mut command=std::process::Command::new("/usr/bin/pkexec");
  crate::bounded_logs::capture(&mut command,&log)?;
  progress(&app,"installing",0,0,0.);
  let status=command.arg(helper).arg(crate::mangohud_root::FLAG).arg(file).arg(ready.sha256).arg(ready.size.to_string())
    .stdin(std::process::Stdio::null()).status().map_err(|_|"Não foi possível solicitar autorização de administrador.")?;
  match status.code(){Some(0)=>{progress(&app,"installed",0,0,0.);Ok(())},Some(126)=>Err("A autorização foi cancelada. O pacote continua disponível para instalar.".into()),Some(127)=>Err("A autorização de administrador falhou. Verifique o Polkit.".into()),_=>Err("A instalação do MangoHUD falhou. Consulte MangoHUD/installation.log e tente novamente.".into())}
 }).await.map_err(|e|e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cached_package_is_resolved_only_inside_the_supplied_profile() {
        let root =
            std::env::temp_dir().join(format!("peligames-mango-cache-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let ready = Ready {
            version: "v1.0.0".into(),
            sha256: "a".repeat(64),
            size: 3,
        };
        fs::write(root.join("ready.json"), serde_json::to_vec(&ready).unwrap()).unwrap();
        fs::write(path_at(&root, &ready).unwrap(), b"abc").unwrap();
        assert_eq!(
            downloaded_at(root.clone()).unwrap().unwrap().version,
            "v1.0.0"
        );
        fs::remove_file(path_at(&root, &ready).unwrap()).unwrap();
        assert!(downloaded_at(root.clone()).unwrap().is_none());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn rejects_untrusted_redirects() {
        for url in [
            "http://github.com/a",
            "https://evil.example/a",
            "https://github.com:8443/a",
        ] {
            assert!(!redirect_allowed(&url.parse().unwrap()));
        }
        assert!(redirect_allowed(
            &"https://release-assets.githubusercontent.com/a"
                .parse()
                .unwrap()
        ));
    }
    #[test]
    fn rejects_bad_cached_metadata() {
        assert!(!valid_ready(&Ready {
            version: "v1.0.0".into(),
            sha256: "../../x".into(),
            size: 1
        }));
        assert!(!valid_ready(&Ready {
            version: "v1.0.0".into(),
            sha256: "a".repeat(64),
            size: MAX_SIZE + 1
        }));
    }
}
