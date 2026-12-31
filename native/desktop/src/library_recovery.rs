//! Recover launcher-owned manifests from user-selected folders, without executable discovery.
use crate::installation::{GameProfile as Profile, ProfileKind, Settings};
use peligames_core::installation_records::destinations;
type InstallationRecord =
    peligames_core::installation_records::InstallationRecord<Settings, Profile, ProfileKind>;
fn clear_runtime(settings: &mut Settings) {
    settings.0.remove("wrappers");
    settings.0.remove("launch_options");
}
fn has_runtime(settings: &Settings) -> bool {
    settings
        .0
        .get("wrappers")
        .and_then(|v| v.as_array())
        .is_some_and(|v| !v.is_empty())
        || settings
            .0
            .get("launch_options")
            .and_then(|v| v.as_str())
            .is_some_and(|v| !v.is_empty())
}
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
};
const MAX_MANIFEST: u64 = 2 * 1024 * 1024;
const MAX_INSTALLATIONS: usize = 512;
#[derive(Clone, Serialize, serde::Deserialize)]
pub struct Candidate {
    pub directory: String,
    pub name: String,
    pub kind: String,
    pub games: usize,
    pub registered: bool,
    pub warnings: Vec<String>,
    pub error: Option<String>,
}
#[derive(Clone)]
pub struct Discovery {
    found: Vec<Found>,
    map: Vec<(PathBuf, PathBuf)>,
    pub candidates: Vec<Candidate>,
    pub warnings: Vec<String>,
}
#[derive(Clone)]
struct Found {
    directory: PathBuf,
    original: Vec<u8>,
    record: InstallationRecord,
    copy: Option<Vec<u8>>,
}
fn read(path: &Path) -> Result<Vec<u8>, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
        .map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Registro não é um arquivo regular.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_MANIFEST + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_MANIFEST {
        return Err("Registro excede o limite permitido.".into());
    }
    Ok(bytes)
}
fn translate(value: &str, map: &[(PathBuf, PathBuf)]) -> String {
    if value.is_empty() || !Path::new(value).is_absolute() {
        return value.into();
    }
    map.iter()
        .find_map(|(old, new)| {
            Path::new(value).strip_prefix(old).ok().map(|rest| {
                if rest.as_os_str().is_empty() {
                    new.to_string_lossy().into_owned()
                } else {
                    new.join(rest).to_string_lossy().into_owned()
                }
            })
        })
        .unwrap_or_else(|| value.into())
}
fn valid_path(value: &str) -> bool {
    !value.is_empty()
        && Path::new(value).is_absolute()
        && !Path::new(value)
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
}
fn relocated(
    record: &InstallationRecord,
    map: &[(PathBuf, PathBuf)],
) -> Result<InstallationRecord, String> {
    let mut r: InstallationRecord =
        serde_json::from_value(serde_json::to_value(record).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let t = |s: &mut String| *s = translate(s, map);
    t(&mut r.directory);
    t(&mut r.prefix);
    t(&mut r.installer);
    if let Some(v) = &mut r.selected_executable {
        t(v);
    }
    for value in r.baseline.iter_mut().chain(r.launcher_games.iter_mut()) {
        t(value);
    }
    for values in [&mut r.known_shortcuts, &mut r.install_shortcuts]
        .into_iter()
        .flatten()
    {
        for value in values {
            t(value);
        }
    }
    for e in &mut r.entries {
        for s in [
            &mut e.path,
            &mut e.directory,
            &mut e.executable,
            &mut e.prefix,
        ] {
            t(s);
        }
        if let Some(shortcut) = &mut e.shortcut {
            t(shortcut);
        }
        for arg in &mut e.launch_arguments {
            if Path::new(arg).is_absolute() {
                t(arg);
            }
        }
        if let Some(p) = &mut e.profile {
            t(&mut p.root);
            t(&mut p.base);
        }
        // Runtime wrapper paths and launch commands belong to the previous system.
        clear_runtime(&mut e.advanced);
    }
    for o in &mut r.overrides {
        t(&mut o.source);
        t(&mut o.executable);
        if let Some(prefix) = &mut o.prefix {
            t(prefix);
        }
        if let Some(a) = &mut o.advanced {
            clear_runtime(a);
        }
    }
    Ok(r)
}
fn examine(found: &Found, map: &[(PathBuf, PathBuf)], known: &BTreeSet<String>) -> Candidate {
    let mut item = Candidate {
        directory: found.directory.to_string_lossy().into_owned(),
        name: found.record.name.clone(),
        kind: "Instalação".into(),
        games: found.record.entries.len(),
        registered: known.contains(&found.directory.to_string_lossy().into_owned()),
        warnings: vec![],
        error: None,
    };
    let inspect = || -> Result<(), String> {
        let r = relocated(&found.record, map)?;
        if Path::new(&r.directory) != found.directory || !valid_path(&r.prefix) {
            return Err("Registro contém locais inválidos ou ambíguos.".into());
        }
        if r.entries.is_empty() {
            return Err(
                "Instalação sem jogos cadastrados; pode ter sido removida da biblioteca.".into(),
            );
        }
        let shared_game_directory = found
            .copy
            .as_ref()
            .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
            .and_then(|value| {
                value["shared_game_directory"]
                    .as_str()
                    .map(|value| translate(value, map))
            });
        let mut overlay = false;
        for e in &r.entries {
            if e.launcher != "PeliGames" || !valid_path(&e.executable) || !valid_path(&e.prefix) {
                return Err("Registro não corresponde a uma instalação PeliGames válida.".into());
            }
            if let Some(p) = &e.profile {
                if !valid_path(&p.root)
                    || !Path::new(&p.root).starts_with(&found.directory)
                    || !Path::new(&p.root).is_dir()
                {
                    return Err("Pasta do perfil não encontrada nesta instalação.".into());
                }
                if p.kind == ProfileKind::Overlay {
                    overlay = true;
                    if !valid_path(&p.base) || !Path::new(&p.base).join("drive_c").is_dir() {
                        return Err("Base do overlay não encontrada. Inclua também a pasta da instalação original na busca.".into());
                    }
                    if !Path::new(&p.root).join("upper").is_dir() {
                        return Err("Pasta de alterações do overlay não encontrada.".into());
                    }
                    if !Path::new(&e.executable).starts_with(p.prefix())
                        && !shared_game_directory.as_ref().is_some_and(|folder| {
                            valid_path(folder)
                                && Path::new(&e.executable).starts_with(folder)
                                && Path::new(&e.executable).is_file()
                        })
                    {
                        return Err("Executável do overlay está fora do próprio perfil.".into());
                    }
                } else if !Path::new(&e.executable).is_file() {
                    return Err("Executável do perfil não encontrado.".into());
                }
            } else if !Path::new(&e.executable).is_file() || !Path::new(&e.prefix).is_dir() {
                return Err(
                    "Executável ou prefixo não encontrado. Preserve todas as pastas da instalação."
                        .into(),
                );
            }
        }
        if !overlay && !Path::new(&r.prefix).is_dir() {
            return Err("Prefixo da instalação não encontrado.".into());
        }
        Ok(())
    };
    item.error = inspect().err();
    if found.record.entries.iter().any(|e| {
        e.profile
            .as_ref()
            .is_some_and(|p| p.kind == ProfileKind::Overlay)
    }) {
        item.kind = "Overlay".into();
    } else if let Some(bytes) = &found.copy {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) {
            item.kind = match v["kind"].as_str() {
                Some("reflink") => "Reflink",
                Some("full") => "Cópia completa",
                _ => "Cópia",
            }
            .into();
        }
    }
    if found.record.directory != item.directory {
        item.error=Some("Esta instalação mudou de lugar. A recuperação de caminhos Wine ainda não foi migrada para o perfil experimental; os arquivos foram preservados.".into());
    }
    if !found.record.proton.is_empty() && !Path::new(&found.record.proton).is_dir() {
        item.warnings.push(
            "O Proton anterior não está disponível. Escolha outro nos detalhes após importar."
                .into(),
        );
    }
    if found
        .record
        .entries
        .iter()
        .any(|e| has_runtime(&e.advanced))
    {
        item.warnings.push(
            "Comandos e wrappers da instalação anterior serão desativados; configure-os novamente."
                .into(),
        );
    }
    item
}
pub fn discover(index: &Path, roots: Vec<String>) -> Result<Discovery, String> {
    if roots.is_empty() || roots.len() > 8 {
        return Err("Selecione de uma a oito pastas de biblioteca.".into());
    }
    let mut stack = Vec::new();
    let mut visited = BTreeSet::new();
    let mut found = Vec::new();
    let mut warnings = Vec::new();
    let mut traversed = 0;
    let mut bytes_read = 0;
    for root in roots {
        let root = PathBuf::from(root)
            .canonicalize()
            .map_err(|_| "Pasta de biblioteca indisponível.")?;
        if !root.is_dir() {
            return Err("Selecione uma pasta.".into());
        }
        stack.push((root, 0));
    }
    while let Some((folder, depth)) = stack.pop() {
        if !visited.insert(folder.clone()) {
            continue;
        }
        traversed += 1;
        if traversed > 20000 || found.len() >= MAX_INSTALLATIONS {
            warnings.push(
                "Busca limitada. Escolha pastas mais específicas para encontrar o restante.".into(),
            );
            break;
        }
        let manifest = folder.join("installation.json");
        if !manifest.exists() && folder.join(".peligames/installation.json").is_file() {
            warnings.push(format!("{} usa o formato antigo .peligames. Atualize essa instalação pelo PeliGames anterior antes de importar; os arquivos foram preservados.",folder.display()));
            continue;
        }
        if manifest.exists() {
            match read(&manifest).and_then(|bytes| {
                serde_json::from_slice::<InstallationRecord>(&bytes)
                    .map(|record| (bytes, record))
                    .map_err(|e| e.to_string())
            }) {
                Ok((original, record)) if valid_path(&record.directory) => {
                    let copy = if folder.join("copy.json").exists() {
                        match read(&folder.join("copy.json")) {
                            Ok(bytes) => Some(bytes),
                            Err(_) => {
                                warnings.push(format!(
                                    "Registro de cópia inválido em {}.",
                                    folder.display()
                                ));
                                continue;
                            }
                        }
                    } else {
                        None
                    };
                    bytes_read += original.len() + copy.as_ref().map_or(0, Vec::len);
                    if bytes_read > 32 * 1024 * 1024 {
                        warnings.push(
                            "Os registros excedem o limite da busca; selecione uma pasta menor."
                                .into(),
                        );
                        break;
                    }
                    found.push(Found {
                        directory: folder,
                        original,
                        record,
                        copy,
                    });
                }
                _ => warnings.push(format!(
                    "Registro inválido em {}. Arquivos preservados.",
                    folder.display()
                )),
            }
            continue;
        }
        if depth >= 6 {
            continue;
        }
        let entries = match fs::read_dir(&folder) {
            Ok(e) => e,
            Err(_) => {
                warnings.push(format!("Sem acesso a {}.", folder.display()));
                continue;
            }
        };
        for entry in entries.flatten().take(20000) {
            if stack.len() >= 20000 {
                warnings.push("Pasta grande demais. Selecione uma subpasta da biblioteca.".into());
                break;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if [
                ".peligames",
                ".peligames-overlay",
                "prefix",
                "pfx",
                "drive_c",
                "dosdevices",
                "upper",
                "work",
                "node_modules",
                ".git",
            ]
            .contains(&name.as_ref())
            {
                continue;
            }
            if entry
                .file_type()
                .is_ok_and(|m| m.is_dir() && !m.is_symlink())
            {
                stack.push((entry.path(), depth + 1));
            }
        }
    }
    found.sort_by(|a, b| a.directory.cmp(&b.directory));
    let mut mappings = BTreeMap::<PathBuf, PathBuf>::new();
    let mut ambiguous = BTreeSet::new();
    for f in &found {
        let old = PathBuf::from(&f.record.directory);
        if mappings
            .insert(old.clone(), f.directory.clone())
            .is_some_and(|previous| previous != f.directory)
        {
            ambiguous.insert(old);
        }
    }
    if !ambiguous.is_empty() {
        return Err("Foram encontrados registros duplicados da mesma instalação original. Selecione apenas a biblioteca que deseja recuperar.".into());
    }
    let mut map: Vec<_> = mappings.into_iter().collect();
    map.sort_by_key(|(old, _)| std::cmp::Reverse(old.components().count()));
    let known = destinations(index)?;
    let candidates=found.iter().map(|f|{let mut c=examine(f,&map,&known);if ambiguous.contains(Path::new(&f.record.directory)){c.error=Some("Mais de uma pasta usa o mesmo registro original. Busque apenas a cópia que deseja recuperar.".into());}c}).collect::<Vec<_>>();
    let mut candidates = candidates;
    for (item_found, item) in found.iter().zip(candidates.iter_mut()) {
        if item.kind != "Overlay" || item.error.is_some() {
            continue;
        }
        if let Ok(record) = relocated(&item_found.record, &map) {
            for profile in record
                .entries
                .iter()
                .filter_map(|entry| entry.profile.as_ref())
                .filter(|p| p.kind == ProfileKind::Overlay)
            {
                if let Some(base) = found
                    .iter()
                    .find(|base| translate(&base.record.prefix, &map) == profile.base)
                {
                    item.warnings.push(format!(
                        "Inclua também a instalação base: {}.",
                        base.record.name
                    ));
                }
            }
        }
    }
    Ok(Discovery {
        found,
        map,
        candidates,
        warnings,
    })
}

/// The experimental host imports registrations into its own profile only.
/// Source manifests and Wine links remain untouched while the stable app exists.
pub fn restore(
    root: &Path,
    plan: &Discovery,
    selected: &[String],
) -> Result<(usize, usize), String> {
    let chosen: BTreeSet<_> = selected.iter().cloned().collect();
    if chosen.is_empty()
        || chosen.iter().any(|d| {
            !plan
                .candidates
                .iter()
                .any(|c| &c.directory == d && !c.registered && c.error.is_none())
        })
    {
        return Err("Seleção inválida. Faça uma nova busca.".into());
    }
    let path = storage(root);
    fs::create_dir_all(path.parent().ok_or("Destino inválido.")?).map_err(|e| e.to_string())?;
    let _lock = peligames_mod_config::DirectoryLock::acquire(path.parent().unwrap())?;
    let mut records = loaded(root)?;
    let known: BTreeSet<_> = records.iter().map(|r| r.directory.clone()).collect();
    let mut games = 0;
    for f in &plan.found {
        let directory = f.directory.to_string_lossy().into_owned();
        if !chosen.contains(&directory) {
            continue;
        }
        if known.contains(&directory)
            || f.directory.canonicalize().map_err(|e| e.to_string())? != f.directory
            || read(&f.directory.join("installation.json"))? != f.original
        {
            return Err("Uma instalação mudou durante a busca. Procure novamente.".into());
        }
        if let Some(bytes) = &f.copy {
            if read(&f.directory.join("copy.json"))? != *bytes {
                return Err("O registro da cópia mudou. Procure novamente.".into());
            }
        }
        let checked = examine(f, &plan.map, &known);
        if let Some(error) = checked.error {
            return Err(error);
        }
        let record = relocated(&f.record, &plan.map)?;
        for profile in record
            .entries
            .iter()
            .filter_map(|e| e.profile.as_ref())
            .filter(|p| p.kind == ProfileKind::Overlay)
        {
            let base = plan
                .found
                .iter()
                .find(|base| translate(&base.record.prefix, &plan.map) == profile.base);
            if base.is_none_or(|base| {
                let d = base.directory.to_string_lossy().into_owned();
                !chosen.contains(&d)
                    && !known.contains(&d)
                    && !plan
                        .candidates
                        .iter()
                        .any(|c| c.directory == d && c.registered)
            }) {
                return Err("Selecione também a instalação base do overlay.".into());
            }
        }
        // Relocated Wine mappings require the original recovery's write/rollback
        // transaction. Do not silently pretend those external links were repaired.
        if f.record.directory != directory {
            return Err("Esta instalação mudou de lugar. A recuperação de caminhos Wine ainda não foi migrada para o perfil experimental; os arquivos foram preservados.".into());
        }
        games += record.entries.len();
        records.push(record);
    }
    peligames_mod_config::write_atomic(
        &path,
        &serde_json::to_string_pretty(&records).map_err(|e| e.to_string())?,
    )?;
    Ok((chosen.len(), games))
}
fn storage(root: &Path) -> PathBuf {
    peligames_core::paths::layout::join(root, "recovered-installations.json")
}
fn loaded(root: &Path) -> Result<Vec<InstallationRecord>, String> {
    match fs::read(storage(root)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(e) => Err(e.to_string()),
    }
}
pub(crate) fn entries(root: &Path) -> Result<Vec<crate::library::LibraryGame>, String> {
    let mut games = Vec::new();
    for record in loaded(root)? {
        for entry in record.entries {
            games.push(crate::installation::view(entry));
        }
    }
    Ok(games)
}
impl crate::DesktopServices {
    pub fn discover_recovery(&self, roots: Vec<String>) -> Result<Discovery, String> {
        let index = peligames_core::paths::layout::join(self.root(), "installed-destinations.json");
        let mut plan = discover(&index, roots)?;
        let records = loaded(self.root())?;
        for c in &mut plan.candidates {
            c.registered |= records.iter().any(|r| r.directory == c.directory);
        }
        Ok(plan)
    }
    pub fn restore_recovery(
        &self,
        plan: &Discovery,
        selected: &[String],
    ) -> Result<(usize, usize), String> {
        restore(self.root(), plan, selected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("peligames-recovery-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn install(&self) -> PathBuf {
            let dir = self.0.join("games/Fixture");
            fs::create_dir_all(dir.join("drive_c")).unwrap();
            let exe = dir.join("drive_c/Game.exe");
            fs::write(&exe, b"fixture").unwrap();
            let data = serde_json::json!({"name":"Fixture","directory":dir,"prefix":dir,"proton":"/fixture/runner","installer":"","cover_url":null,"entries":[{"name":"Fixture","path":"peligames:fixture","directory":dir,"executable":exe,"prefix":dir,"proton":"/fixture/runner","cover_url":null,"launcher":"PeliGames","advanced":{"wrappers":["old-wrapper"],"launch_options":"old-command","future_setting":{"preserved":true}}}],"baseline":[]});
            fs::write(
                dir.join("installation.json"),
                serde_json::to_vec_pretty(&data).unwrap(),
            )
            .unwrap();
            dir
        }
        fn host(&self) -> crate::DesktopServices {
            crate::DesktopServices::open(self.0.join("config/PeliGames")).unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn selected_recovery_persists_without_touching_portable_records_or_executables() {
        let f = Fixture::new("persist");
        let dir = f.install();
        let host = f.host();
        let manifest = dir.join("installation.json");
        let before = fs::read(&manifest).unwrap();
        let plan = host
            .discover_recovery(vec![f.0.join("games").to_string_lossy().into_owned()])
            .unwrap();
        assert_eq!(plan.candidates.len(), 1);
        assert!(plan.candidates[0].error.is_none());
        assert!(
            plan.candidates[0]
                .warnings
                .iter()
                .any(|w| w.contains("wrappers"))
        );
        assert_eq!(
            host.restore_recovery(&plan, &[dir.to_string_lossy().into_owned()])
                .unwrap(),
            (1, 1)
        );
        assert_eq!(host.library().unwrap()[0].info.name, "Fixture");
        assert_eq!(fs::read(&manifest).unwrap(), before);
        assert_eq!(fs::read(dir.join("drive_c/Game.exe")).unwrap(), b"fixture");
        let saved = loaded(host.root()).unwrap();
        assert!(!has_runtime(&saved[0].entries[0].advanced));
        assert_eq!(
            saved[0].entries[0].advanced.0["future_setting"]["preserved"],
            true
        );
        let reopened = f.host();
        assert_eq!(reopened.library().unwrap().len(), 1);
        assert!(
            reopened
                .discover_recovery(vec![dir.to_string_lossy().into_owned()])
                .unwrap()
                .candidates[0]
                .registered
        );
    }
    #[test]
    fn changed_or_unselected_records_never_import() {
        let f = Fixture::new("changed");
        let dir = f.install();
        let host = f.host();
        let plan = host
            .discover_recovery(vec![dir.to_string_lossy().into_owned()])
            .unwrap();
        assert!(host.restore_recovery(&plan, &[]).is_err());
        assert!(
            host.restore_recovery(&plan, &[f.0.to_string_lossy().into_owned()])
                .is_err()
        );
        fs::write(dir.join("installation.json"), b"changed").unwrap();
        assert!(
            host.restore_recovery(&plan, &[dir.to_string_lossy().into_owned()])
                .unwrap_err()
                .contains("mudou")
        );
        assert!(!storage(host.root()).exists());
    }
    #[test]
    fn root_limits_invalid_manifests_and_missing_executables_follow_original_validation() {
        let f = Fixture::new("validation");
        let dir = f.install();
        let host = f.host();
        assert!(host.discover_recovery(vec![]).is_err());
        assert!(
            host.discover_recovery(vec![dir.to_string_lossy().into_owned(); 9])
                .is_err()
        );
        fs::remove_file(dir.join("drive_c/Game.exe")).unwrap();
        let plan = host
            .discover_recovery(vec![dir.to_string_lossy().into_owned()])
            .unwrap();
        assert!(
            plan.candidates[0]
                .error
                .as_ref()
                .unwrap()
                .contains("Executável")
        );
        assert!(
            host.restore_recovery(&plan, &[dir.to_string_lossy().into_owned()])
                .is_err()
        );
    }
    #[test]
    fn searches_skip_symlinked_subfolders_and_do_not_repair_moved_installations() {
        let f = Fixture::new("links");
        let dir = f.install();
        let host = f.host();
        let moved = f.0.join("moved");
        fs::rename(&dir, &moved).unwrap();
        let plan = host
            .discover_recovery(vec![moved.to_string_lossy().into_owned()])
            .unwrap();
        assert!(plan.candidates[0].error.is_some());
        let scan = f.0.join("scan");
        fs::create_dir(&scan).unwrap();
        std::os::unix::fs::symlink(&moved, scan.join("link")).unwrap();
        let plan = host
            .discover_recovery(vec![scan.to_string_lossy().into_owned()])
            .unwrap();
        assert!(plan.candidates.is_empty());
    }
}

pub(crate) fn records(root: &Path) -> Result<Vec<crate::installation::Record>, String> {
    loaded(root)?
        .into_iter()
        .map(|record| {
            serde_json::from_value(serde_json::to_value(record).map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())
        })
        .collect()
}
