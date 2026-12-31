//! Managed copies of launcher-owned prefixes; external game directories stay explicitly shared.
use crate::{
    execution::{InstalledGameEntry, RawSettings, lock_prefix, prefix_in_use},
    game_profiles::{self, GameProfile, ProfileKind},
    installation_layout::OWNED_MARKER,
    installation_records,
    paths,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

static ACTIVE: Mutex<Option<(String, Arc<AtomicBool>)>> = Mutex::new(None);

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        if let Ok(mut slot) = ACTIVE.lock() {
            *slot = None;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyKind {
    Full,
    Reflink,
    Overlay,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CopyOptions {
    pub parent: String,
    pub suggested_name: String,
    pub filesystem: String,
    pub reflink: bool,
    pub overlay: bool,
    pub reason: Option<String>,
    pub shared_game_directory: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CopyRequest {
    pub path: String,
    pub name: String,
    pub parent: String,
    pub kind: CopyKind,
    #[serde(default)]
    pub acknowledged: bool,
}

#[derive(Serialize, Deserialize)]
struct Metadata {
    version: u32,
    source: String,
    kind: CopyKind,
    #[serde(default)]
    shared_game_directory: Option<String>,
}

fn source_at(
    index: &Path,
    path: &str,
) -> Result<(InstalledGameEntry, PathBuf, PathBuf), String> {
    let (entry, directory) =
        installation_records::copy_source_at::<RawSettings, GameProfile, ProfileKind>(index, path)?;
    if let Some(profile) = &entry.profile {
        game_profiles::ensure_ready(profile)?;
    }
    let prefix = Path::new(&entry.prefix)
        .canonicalize()
        .map_err(|_| "Prefixo indisponível.")?;
    let executable = Path::new(&entry.executable)
        .canonicalize()
        .map_err(|_| "Executável indisponível.")?;
    if !prefix.join("drive_c").is_dir() || !executable.is_file() {
        return Err("O prefixo Wine ou executável deste jogo não está disponível.".into());
    }
    Ok((entry, directory, prefix))
}

fn shared_game_directory(executable: &str, prefix: &Path) -> Result<Option<String>, String> {
    let executable = Path::new(executable)
        .canonicalize()
        .map_err(|_| "Executável indisponível.")?;
    Ok(if executable.starts_with(prefix) {
        None
    } else {
        Some(
            executable
                .parent()
                .ok_or("Pasta do jogo inválida.")?
                .to_string_lossy()
                .into_owned(),
        )
    })
}

fn copied_executable(executable: &Path, base: &Path, prefix: &Path) -> PathBuf {
    executable
        .strip_prefix(base)
        .map(|relative| prefix.join(relative))
        .unwrap_or_else(|_| executable.to_path_buf())
}

pub fn filesystem(path: &Path) -> String {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(path) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
            return "desconhecido".into();
        };
        let mut info: libc::statfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statfs(path.as_ptr(), &mut info) } == 0 {
            return match info.f_type as i64 {
                0x9123_683E => "Btrfs",
                0x5846_5342 => "XFS",
                0xEF53 => "ext4/ext3/ext2",
                0xCA45_1A4E => "bcachefs",
                _ => "outro",
            }
            .into();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
    "desconhecido".into()
}

pub fn same_device(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        return fs::metadata(a)
            .ok()
            .zip(fs::metadata(b).ok())
            .is_some_and(|(a, b)| a.dev() == b.dev());
    }
    #[cfg(not(unix))]
    {
        let _ = (a, b);
        false
    }
}

/// Checks real reflink capability inside `parent` instead of trusting filesystem ID alone.
pub fn probe_reflink(parent: &Path) -> bool {
    let probe = parent.join(format!(".peligames-copy-check-{}", uuid::Uuid::new_v4()));
    if fs::create_dir(&probe).is_err() {
        return false;
    }
    let result = (|| {
        fs::write(probe.join("source"), b"PeliGames")?;
        Command::new("cp")
            .args(["--reflink=always", "--"])
            .arg(probe.join("source"))
            .arg(probe.join("copy"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
    })();
    let _ = fs::remove_dir_all(probe);
    result.unwrap_or(false)
}

fn copy_name_base(name: &str, is_copy: bool) -> &str {
    let mut base = name.trim();
    if is_copy {
        if let Some((title, suffix)) = base.rsplit_once(" (") {
            if suffix
                .strip_suffix(')')
                .and_then(|value| value.parse::<u32>().ok())
                .is_some_and(|n| n > 0)
            {
                base = title.trim_end();
            }
        }
        loop {
            let previous = base;
            for marker in [" - cópia", " - copy"] {
                if let Some((title, suffix)) = base.rsplit_once(marker) {
                    if suffix.is_empty()
                        || suffix
                            .strip_prefix(' ')
                            .and_then(|value| value.parse::<u32>().ok())
                            .is_some_and(|n| n > 0)
                    {
                        base = title.trim_end();
                    }
                }
            }
            if base == previous || base.is_empty() {
                break;
            }
        }
    }
    if base.is_empty() { name.trim() } else { base }
}

pub fn suggested_copy_name(name: &str, parent: &Path, is_copy: bool) -> Result<String, String> {
    let base = copy_name_base(name, is_copy);
    for number in 1..=u32::MAX {
        let suffix = format!(" ({number})");
        let title: String = base.chars().take(100 - suffix.len()).collect();
        let candidate = format!("{}{suffix}", title.trim_end());
        match fs::symlink_metadata(parent.join(&candidate)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(candidate),
            Err(error) => return Err(format!("Não foi possível verificar o nome da cópia: {error}")),
            Ok(_) => {}
        }
    }
    Err("Não há um nome numerado disponível para a cópia.".into())
}

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.chars().count() <= 100
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|c| c.is_control() || ['/', '\\', ':', ','].contains(&c))
}

fn check_cancel(flag: &AtomicBool) -> Result<(), String> {
    if flag.load(Ordering::Acquire) {
        Err("Cópia cancelada. A instalação original foi preservada.".into())
    } else {
        Ok(())
    }
}

pub fn busy() -> bool {
    ACTIVE.lock().is_ok_and(|slot| slot.is_some())
}

pub fn new_operation_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Cancels the currently running copy operation matching `id`.
pub fn cancel(id: &str) -> Result<(), String> {
    let slot = ACTIVE.lock().map_err(|e| e.to_string())?;
    let (active, flag) = slot.as_ref().ok_or("A cópia já foi concluída.")?;
    if active != id {
        return Err("Outra cópia está em execução.".into());
    }
    flag.store(true, Ordering::Release);
    Ok(())
}

/// Computes available copy destinations, filesystem metadata, and supported copy modes.
pub fn options_at(index: &Path, path: &str, parent: Option<&str>) -> Result<CopyOptions, String> {
    let (entry, directory, prefix) = source_at(index, path)?;
    let parent = parent
        .map(PathBuf::from)
        .unwrap_or(
            directory
                .parent()
                .ok_or("Pasta de origem inválida.")?
                .to_path_buf(),
        )
        .canonicalize()
        .map_err(|_| "A pasta de destino não está disponível.")?;
    if !parent.is_dir() || parent.starts_with(&prefix) {
        return Err("Escolha uma pasta fora da instalação original.".into());
    }
    let reflink = same_device(&prefix, &parent)
        && game_profiles::reflink_available(&prefix)
        && probe_reflink(&parent);
    let suggested_name =
        suggested_copy_name(&entry.name, &parent, directory.join("copy.json").is_file())?;
    Ok(CopyOptions {
        parent: parent.to_string_lossy().into_owned(),
        suggested_name,
        filesystem: filesystem(&parent),
        reflink,
        overlay: entry
            .profile
            .as_ref()
            .is_none_or(|p| p.kind != ProfileKind::Overlay)
            && game_profiles::overlay_available(),
        reason: None,
        shared_game_directory: shared_game_directory(&entry.executable, &prefix)?,
    })
}

pub fn options(path: &str, parent: Option<&str>) -> Result<CopyOptions, String> {
    options_at(&paths::app_path("installed-destinations.json")?, path, parent)
}

fn copy_tree(
    source: &Path,
    destination: &Path,
    reflink: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    copy_path(source, destination, reflink, cancel, true)
}

fn copy_path(
    source: &Path,
    destination: &Path,
    reflink: bool,
    cancel: &AtomicBool,
    contents: bool,
) -> Result<(), String> {
    let error_path =
        std::env::temp_dir().join(format!("peligames-copy-error-{}", uuid::Uuid::new_v4()));
    let error_file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&error_path)
        .map_err(|e| e.to_string())?;
    fs::remove_file(&error_path).map_err(|e| e.to_string())?;
    let mut child = Command::new("cp")
        .args([
            "-a",
            if reflink {
                "--reflink=always"
            } else {
                "--reflink=never"
            },
            "--",
        ])
        .arg(if contents {
            source.join(".")
        } else {
            source.to_path_buf()
        })
        .arg(destination)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(error_file.try_clone().map_err(|e| e.to_string())?)
        .spawn()
        .map_err(|e| format!("Não foi possível iniciar a cópia: {e}"))?;
    loop {
        if cancel.load(Ordering::Acquire) {
            let _ = child.kill();
            let _ = child.wait();
            return check_cancel(cancel);
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    return Ok(());
                }
                let mut file = error_file;
                let _ = file.seek(SeekFrom::Start(0));
                let mut text = String::new();
                let _ = file.take(8192).read_to_string(&mut text);
                return Err(format!("Falha ao copiar: {}", text.trim()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e.to_string());
            }
        }
    }
}

fn has_nested_mounts(root: &Path) -> bool {
    has_other_nested_mounts(root, None)
}

fn has_other_nested_mounts(root: &Path, allowed: Option<&Path>) -> bool {
    fs::read_to_string("/proc/self/mountinfo")
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_whitespace().nth(4))
        .any(|path| {
            let path = PathBuf::from(
                path.replace("\\040", " ")
                    .replace("\\011", "\t")
                    .replace("\\012", "\n")
                    .replace("\\134", "\\"),
            );
            path != root && path.starts_with(root) && allowed != Some(path.as_path())
        })
}

fn copy_flat_overlay(
    profile: &GameProfile,
    destination: &Path,
    reflink: bool,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let prefix = profile.prefix();
    let merged = Path::new(&profile.root).join("prefix");
    for entry in fs::read_dir(&prefix).map_err(|e| e.to_string())? {
        check_cancel(cancel)?;
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if [".peligames-overlay", "installation.json", "copy.json"]
            .iter()
            .any(|skip| name == *skip)
        {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        let our_directory = kind.is_symlink()
            && path.is_dir()
            && fs::read_link(&path).is_ok_and(|link| prefix.join(link) == merged.join(&name));
        let source = if our_directory {
            merged.join(&name)
        } else {
            path
        };
        copy_path(
            &source,
            &destination.join(name),
            reflink,
            cancel,
            our_directory || kind.is_dir(),
        )?;
    }
    Ok(())
}

fn rebase_links(source: &Path, prefix: &Path) -> Result<(), String> {
    #[cfg(unix)]
    for item in walkdir::WalkDir::new(prefix).follow_links(false) {
        let item = item.map_err(|e| e.to_string())?;
        if item.file_type().is_symlink() {
            let target = fs::read_link(item.path()).map_err(|e| e.to_string())?;
            if target.is_absolute()
                && let Ok(relative) = target.strip_prefix(source)
            {
                fs::remove_file(item.path()).map_err(|e| e.to_string())?;
                std::os::unix::fs::symlink(prefix.join(relative), item.path())
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// Duplicates a managed PeliGames game/prefix using full copy, reflink, or overlay profile.
pub fn create_at(
    index: &Path,
    request: CopyRequest,
    id: String,
    external_tool_busy: bool,
    progress: impl Fn(&str),
) -> Result<InstalledGameEntry, String> {
    uuid::Uuid::parse_str(&id).map_err(|_| "Identificador de operação inválido.")?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut slot = ACTIVE.lock().map_err(|e| e.to_string())?;
        if slot.is_some() {
            return Err("Já há uma cópia em andamento.".into());
        }
        *slot = Some((id, cancel.clone()));
    }
    let _guard = Guard;
    let name = request.name.trim();
    if !valid_name(name) {
        return Err("Use um nome de pasta válido, com até 100 caracteres.".into());
    }
    let (entry, original_directory, base) = source_at(index, &request.path)?;
    if external_tool_busy || prefix_in_use(&base) {
        return Err("Feche o jogo e as ferramentas Wine desse prefixo antes de copiar.".into());
    }
    let lock_root = entry
        .profile
        .as_ref()
        .map(|profile| Path::new(&profile.root))
        .unwrap_or(&base);
    let _lease = lock_prefix(lock_root)?;
    let _mounted_prefix_lease = if lock_root != base {
        Some(lock_prefix(&base)?)
    } else {
        None
    };
    let own_mount = entry
        .profile
        .as_ref()
        .filter(|p| p.flat_copy)
        .map(|p| Path::new(&p.root).join("prefix"));
    if has_other_nested_mounts(&base, own_mount.as_deref()) {
        return Err("O prefixo contém outras pastas montadas. Desmonte-as antes de copiar.".into());
    }
    let options = options_at(index, &request.path, Some(&request.parent))?;
    let parent = PathBuf::from(&options.parent);
    if parent.starts_with(&original_directory) {
        return Err("O destino não pode ficar dentro da instalação original.".into());
    }
    if request.kind == CopyKind::Reflink && !options.reflink {
        return Err("O destino não oferece reflink no mesmo sistema de arquivos da origem.".into());
    }
    if (request.kind == CopyKind::Overlay || options.shared_game_directory.is_some())
        && !request.acknowledged
    {
        return Err(
            "Confirme que compreendeu as dependências e os arquivos compartilhados antes de copiar."
                .into(),
        );
    }
    if request.kind == CopyKind::Overlay
        && entry
            .profile
            .as_ref()
            .is_some_and(|p| p.kind == ProfileKind::Overlay)
    {
        return Err("Crie os próximos overlays pela base original. Para duplicar alterações de um overlay, use cópia completa ou reflink.".into());
    }
    if request.kind == CopyKind::Overlay && !options.overlay {
        return Err("Overlay requer fuse-overlayfs, fusermount3 e acesso a /dev/fuse.".into());
    }
    check_cancel(&cancel)?;
    let destination = parent.join(name);
    fs::create_dir(&destination).map_err(|e| {
        format!("Não foi possível criar a pasta da cópia (ela deve ser nova): {e}")
    })?;
    let mut profile: Option<GameProfile> = None;
    let result = (|| {
        progress(if options.shared_game_directory.is_some() {
            "Copiando o prefixo; a pasta externa do jogo será compartilhada…"
        } else {
            "Copiando o jogo e o prefixo…"
        });
        let prefix = if request.kind == CopyKind::Overlay {
            let created = game_profiles::create_copy_overlay(&base, &destination)?;
            let prefix = created.prefix();
            profile = Some(created);
            prefix
        } else {
            let prefix = destination.clone();
            if let Some(source) = entry.profile.as_ref().filter(|p| p.flat_copy) {
                copy_flat_overlay(source, &prefix, request.kind == CopyKind::Reflink, &cancel)?;
            } else {
                copy_tree(&base, &prefix, request.kind == CopyKind::Reflink, &cancel)?;
            }
            for name in ["installation.json", "copy.json"] {
                match fs::remove_file(prefix.join(name)) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(e.to_string()),
                }
            }
            prefix
        };
        fs::write(destination.join(OWNED_MARKER), b"PeliGames\n").map_err(|e| e.to_string())?;
        check_cancel(&cancel)?;
        if let Some(source) = entry.profile.as_ref().filter(|p| p.flat_copy) {
            rebase_links(&Path::new(&source.root).join("prefix"), &prefix)?;
        }
        rebase_links(&base, &prefix)?;
        let mut executable = Path::new(&entry.executable)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if let Some(source) = entry.profile.as_ref().filter(|p| p.flat_copy) {
            executable =
                copied_executable(&executable, &Path::new(&source.root).join("prefix"), &base);
        }
        let executable = copied_executable(&executable, &base, &prefix);
        let mut copy = entry.clone();
        copy.path = format!("peligames:{}", uuid::Uuid::new_v4());
        copy.name = name.into();
        copy.executable = executable.to_string_lossy().into_owned();
        copy.directory = executable
            .parent()
            .ok_or("Executável inválido.")?
            .to_string_lossy()
            .into_owned();
        copy.prefix = prefix.to_string_lossy().into_owned();
        copy.profile = profile.clone();
        copy.shortcut = None;
        copy.discovery_source = None;
        copy.advanced.remove("launch_options");
        copy.advanced.remove("wrappers");
        copy.launch_arguments = copy
            .launch_arguments
            .iter()
            .map(|arg| {
                Path::new(arg)
                    .strip_prefix(&base)
                    .map(|rest| prefix.join(rest).to_string_lossy().into_owned())
                    .unwrap_or_else(|_| arg.clone())
            })
            .collect();
        let metadata = Metadata {
            version: 2,
            source: base.to_string_lossy().into_owned(),
            kind: request.kind,
            shared_game_directory: options.shared_game_directory.clone(),
        };
        fs::write(
            destination.join("copy.json"),
            serde_json::to_vec_pretty(&metadata).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        check_cancel(&cancel)?;
        progress("Registrando a cópia na biblioteca…");
        installation_records::register_copy_at::<RawSettings, GameProfile, ProfileKind>(
            index,
            copy,
            &destination,
        )
    })();
    if result.is_err() {
        if let Some(profile) = &profile {
            if let Err(e) = game_profiles::remove(profile) {
                return Err(format!(
                    "A cópia falhou; não foi possível desmontar a pasta temporária: {e}. A origem foi preservada."
                ));
            }
        }
        if has_nested_mounts(&destination) {
            return Err("A cópia falhou e há uma montagem ativa no destino. A pasta foi preservada para desmontagem; a origem não foi removida.".into());
        }
        let _ = fs::remove_dir_all(&destination);
    }
    result
}

pub fn create(
    request: CopyRequest,
    id: String,
    progress: impl Fn(&str),
) -> Result<InstalledGameEntry, String> {
    create_at(
        &paths::app_path("installed-destinations.json")?,
        request,
        id,
        false,
        progress,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        installation_records::{InstallationRecord, destinations},
        installation_registry,
    };

    #[test]
    fn copy_names_and_validation_preserve_safety_rules() {
        let root = std::env::temp_dir().join(format!("peligames-copy-names-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        assert_eq!(suggested_copy_name("Jogo X", &root, false).unwrap(), "Jogo X (1)");
        fs::create_dir(root.join("Jogo X (1)")).unwrap();
        fs::write(root.join("Jogo X (2)"), b"occupied").unwrap();
        assert_eq!(suggested_copy_name("Jogo X (1)", &root, true).unwrap(), "Jogo X (3)");
        assert!(!valid_name("../escape"));
        assert!(!valid_name("a:b"));
        assert!(valid_name("Jogo Copia"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn full_copy_creates_isolated_prefix_and_registers_copy() {
        let root = std::env::temp_dir().join(format!("peligames-copy-full-{}", uuid::Uuid::new_v4()));
        let index = root.join("app/installed-destinations.json");
        let original = root.join("games/Original");
        let copies_parent = root.join("games");
        fs::create_dir_all(original.join("drive_c/game")).unwrap();
        let exe = original.join("drive_c/game/jogo.exe");
        fs::write(&exe, b"MZ").unwrap();
        fs::write(original.join("user.reg"), b"orig").unwrap();

        let mut advanced = RawSettings::new();
        advanced.insert("launch_options".into(), serde_json::json!("FOO=1 %command%"));
        advanced.insert("mangohud_enabled".into(), serde_json::json!(true));

        let entry = InstalledGameEntry {
            discovery_source: Some("manual".into()),
            recommended: false,
            shortcut: Some("old.lnk".into()),
            profile: None,
            launch_arguments: vec![original.join("drive_c/game/data").to_string_lossy().into_owned()],
            advanced,
            name: "Meu Jogo".into(),
            path: "peligames:orig-1".into(),
            directory: exe.parent().unwrap().to_string_lossy().into_owned(),
            executable: exe.to_string_lossy().into_owned(),
            prefix: original.to_string_lossy().into_owned(),
            proton: "/opt/proton".into(),
            cover_url: None,
            launcher: "PeliGames".into(),
        };
        let record = InstallationRecord::<RawSettings, GameProfile, ProfileKind> {
            name: "Meu Jogo".into(),
            directory: original.to_string_lossy().into_owned(),
            prefix: original.to_string_lossy().into_owned(),
            proton: "/opt/proton".into(),
            installer: String::new(),
            cover_url: None,
            entries: vec![entry],
            selected_executable: Some(exe.to_string_lossy().into_owned()),
            overrides: vec![],
            baseline: vec![],
            known_shortcuts: Some(vec![]),
            launcher_games: vec![],
            install_shortcuts: Some(vec![]),
            profile_kind: ProfileKind::default(),
            separate_games: false,
        };
        installation_registry::store(&index, &record).unwrap();
        let mut roots = std::collections::BTreeSet::new();
        roots.insert(original.to_string_lossy().into_owned());
        fs::create_dir_all(index.parent().unwrap()).unwrap();
        fs::write(&index, serde_json::to_vec_pretty(&roots).unwrap()).unwrap();

        let opts = options_at(&index, "peligames:orig-1", None).unwrap();
        assert_eq!(opts.suggested_name, "Meu Jogo (1)");
        assert!(opts.shared_game_directory.is_none());

        let op_id = uuid::Uuid::new_v4().to_string();
        let copied = create_at(
            &index,
            CopyRequest {
                path: "peligames:orig-1".into(),
                name: opts.suggested_name.clone(),
                parent: copies_parent.to_string_lossy().into_owned(),
                kind: CopyKind::Full,
                acknowledged: true,
            },
            op_id,
            false,
            |_| {},
        )
        .unwrap();

        let copy_dir = copies_parent.join("Meu Jogo (1)");
        assert!(copy_dir.join("copy.json").is_file());
        assert!(copy_dir.join(OWNED_MARKER).is_file());
        assert!(!copied.advanced.contains_key("launch_options"));
        assert_eq!(copied.advanced.get("mangohud_enabled"), Some(&serde_json::json!(true)));
        assert_eq!(copied.launch_arguments, vec![copy_dir.join("drive_c/game/data").to_string_lossy().into_owned()]);

        // Prefix writes in copy do not mutate original
        fs::write(copy_dir.join("user.reg"), b"copy").unwrap();
        assert_eq!(fs::read(original.join("user.reg")).unwrap(), b"orig");
        assert!(destinations(&index).unwrap().contains(&copy_dir.canonicalize().unwrap().to_string_lossy().into_owned()));

        fs::remove_dir_all(root).unwrap();
    }
}
