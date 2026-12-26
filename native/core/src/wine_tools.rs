//! Launcher-owned prefix tools. Catalog text is parsed as data, never sourced or evaluated.
mod output;
#[cfg(target_os = "linux")]
mod process;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
static BUSY: AtomicBool = AtomicBool::new(false);
static SESSION: Mutex<Option<(String, Arc<AtomicBool>)>> = Mutex::new(None);
pub fn cancel(id: &str) -> Result<(), String> {
    let session = SESSION.lock().map_err(|e| e.to_string())?;
    let (active, cancel) = session.as_ref().ok_or("A operação já foi concluída.")?;
    if active != id {
        return Err("Esta operação já foi substituída.".into());
    }
    cancel.store(true, Ordering::Release);
    Ok(())
}
struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut session) = SESSION.lock() {
            *session = None;
        }
        BUSY.store(false, Ordering::Release);
    }
}
#[derive(Clone)]
pub struct Package {
    pub id: String,
    pub category: String,
    pub title: String,
    pub installed: bool,
}

#[derive(Clone)]
pub enum Action {
    Catalog,
    Install(Vec<String>),
    Interface,
    Uninstaller,
}

pub struct Target {
    pub prefix: PathBuf,
    pub proton: PathBuf,
    pub logs: PathBuf,
    pub catalog_cache: PathBuf,
}

pub type Progress = Arc<dyn Fn(String) + Send + Sync>;
fn parse_catalog(text: &str, installed: &[String]) -> Vec<Package> {
    let mut result = Vec::new();
    let mut metadata_selected = false;
    for line in text.lines() {
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.first() == Some(&"w_metadata") {
            metadata_selected = false;
        }
        if parts.len() >= 3
            && parts[0] == "w_metadata"
            && ["dlls", "fonts"].contains(&parts[2])
            && valid_id(parts[1])
        {
            metadata_selected = true;
            result.push(Package {
                id: parts[1].into(),
                category: parts[2].into(),
                title: parts[1].into(),
                installed: installed.iter().any(|id| id == parts[1]),
            });
        } else if let Some(title) = line
            .trim()
            .strip_prefix("title=\"")
            .and_then(|v| v.strip_suffix('"'))
        {
            if metadata_selected {
                if let Some(last) = result.last_mut() {
                    last.title = title.replace("\\\"", "\"");
                }
            }
        }
    }
    result.sort_by(|a, b| a.id.cmp(&b.id));
    result.dedup_by(|a, b| a.id == b.id);
    result
}
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}
async fn catalog(
    proton: &Path,
    prefix: &Path,
    cache: &Path,
    progress: &Progress,
) -> Result<Vec<Package>, String> {
    progress("Carregando o catálogo de DLLs e fontes do Winetricks…".into());
    let mut text = None;
    for relative in ["protonfixes/winetricks", "files/protonfixes/winetricks"] {
        if let Ok(source) = fs::read_to_string(proton.join(relative)) {
            text = Some(source);
            break;
        }
    }
    if text.is_none() && crate::installation_validation::native_wine(proton).is_some() {
        text = fs::read_to_string("/usr/bin/winetricks").ok();
    }
    if text.is_none() {
        text = fs::read_to_string(cache).ok();
        if text.is_none() {
            progress("Consultando o catálogo oficial do Winetricks…".into());
            let mut response = reqwest::Client::builder()
                .timeout(Duration::from_secs(45))
                .build()
                .map_err(|e| e.to_string())?
                .get(
                    "https://raw.githubusercontent.com/Winetricks/winetricks/master/src/winetricks",
                )
                .send()
                .await
                .map_err(|e| format!("Falha ao obter catálogo: {e}"))?
                .error_for_status()
                .map_err(|e| e.to_string())?;
            let mut bytes = Vec::new();
            while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
                if bytes.len() + chunk.len() > 4_000_000 {
                    return Err("Catálogo Winetricks excede o limite de tamanho.".into());
                }
                bytes.extend_from_slice(&chunk);
            }
            let source = String::from_utf8(bytes).map_err(|e| e.to_string())?;
            if !source.contains("WINETRICKS_VERSION=") {
                return Err("Catálogo Winetricks inválido.".into());
            }
            if let Some(parent) = cache.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            peligames_mod_config::write_atomic(cache, &source)?;
            text = Some(source);
        }
    }
    let installed: Vec<String> = fs::read_to_string(prefix.join("winetricks.log"))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    let result = parse_catalog(&text.unwrap_or_default(), &installed);
    if result.is_empty() {
        return Err("Nenhuma DLL ou fonte encontrada no catálogo Winetricks.".into());
    }
    progress(format!("{} componentes disponíveis.", result.len()));
    Ok(result)
}
async fn cancellable<T>(
    future: impl std::future::Future<Output = Result<T, String>>,
    cancel: &AtomicBool,
) -> Result<T, String> {
    tokio::select! {
        result = future => result,
        _ = async {while !cancel.load(Ordering::Acquire) {tokio::time::sleep(Duration::from_millis(50)).await;}} => Err("PELIGAMES_WINE_TOOL_CANCELLED".into()),
    }
}

pub async fn execute(
    target: Target,
    action: Action,
    id: String,
    progress: Progress,
    backend: impl FnOnce() -> Result<PathBuf, String> + Send + 'static,
) -> Result<Vec<Package>, String> {
    if BUSY
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("Uma ferramenta Wine já está em execução.".into());
    }
    let _guard = Guard;
    let cancel = Arc::new(AtomicBool::new(false));
    *SESSION.lock().map_err(|e| e.to_string())? = Some((id.clone(), cancel.clone()));
    let prefix = target
        .prefix
        .canonicalize()
        .map_err(|_| "Prefixo do jogo indisponível.")?;
    if !prefix.join("drive_c").is_dir() {
        return Err("O prefixo Wine ainda não foi inicializado. Execute o jogo antes de usar as ferramentas.".into());
    }
    let catalog = || catalog(&target.proton, &prefix, &target.catalog_cache, &progress);
    if matches!(&action, Action::Catalog) {
        return cancellable(catalog(), &cancel).await;
    }
    let (command, packages) = match &action {
        Action::Install(packages) => {
            if packages.is_empty() || packages.len() > 40 {
                return Err("Selecione de 1 a 40 componentes.".into());
            }
            let available = cancellable(catalog(), &cancel).await?;
            if packages
                .iter()
                .any(|id| !valid_id(id) || !available.iter().any(|p| p.id == *id && !p.installed))
            {
                return Err("Componente inválido ou já instalado no prefixo.".into());
            }
            ("install", packages.as_slice())
        }
        Action::Interface => ("winetricks-gui", &[][..]),
        Action::Uninstaller => ("uninstaller", &[][..]),
        Action::Catalog => unreachable!("catalog returned above"),
    };
    crate::game_settings::validate_winetricks_runner(&target.proton, command)?;
    let join = crate::execution::prefix_in_use(&prefix)
        || (prefix.join("pfx").is_dir() && crate::execution::prefix_in_use(&prefix.join("pfx")));
    let _lease = if join {
        None
    } else {
        Some(crate::execution::lock_prefix(&prefix)?)
    };
    let umu = cancellable(
        async {
            tokio::task::spawn_blocking(backend)
                .await
                .map_err(|e| e.to_string())?
        },
        &cancel,
    )
    .await?;
    if cancel.load(Ordering::Acquire) {
        return Err("PELIGAMES_WINE_TOOL_CANCELLED".into());
    }
    fs::create_dir_all(&target.logs).map_err(|e| e.to_string())?;
    let logfile = target.logs.join(format!("winetricks-{command}.log"));
    let log = Arc::new(Mutex::new(
        crate::bounded_logs::LogWriter::create(&logfile).map_err(|e| e.to_string())?,
    ));
    progress(format!("Winetricks · {command}"));
    let mut cmd = crate::game_settings::prepare_wine_tool_command(
        &umu,
        &target.proton,
        &prefix,
        command,
        packages,
        join,
    );
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(target_os = "linux")]
    tokio::task::spawn_blocking({
        let progress = progress.clone();
        let cancel = cancel.clone();
        move || process::run(cmd, id, cancel, progress, log)
    })
    .await
    .map_err(|e| e.to_string())??;
    #[cfg(not(target_os = "linux"))]
    return Err("Ferramentas Wine requerem Linux.".into());
    cancellable(catalog(), &cancel).await
}
