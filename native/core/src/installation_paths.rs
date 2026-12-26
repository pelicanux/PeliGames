//! Default library location and exclusive game folder reservation.
use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Mutex,
};
// Only folders created by this process can be released by the wizard.
static RESERVATIONS: Mutex<BTreeMap<PathBuf, (u64, u64)>> = Mutex::new(BTreeMap::new());
fn identity(path: &Path) -> Result<(u64, u64), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("A pasta foi substituída ou redirecionada.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok((metadata.dev(), metadata.ino()))
    }
    #[cfg(not(unix))]
    {
        Err("Limpeza automática indisponível neste sistema.".into())
    }
}
pub fn track_created_directory(path: &Path) -> Result<(), String> {
    let id = identity(path)?;
    RESERVATIONS
        .lock()
        .map_err(|e| e.to_string())?
        .insert(path.to_path_buf(), id);
    Ok(())
}
/// Only an unchanged, still-empty folder reserved by this wizard is new preparation.
pub fn is_empty_reservation(path: &Path) -> bool {
    let Ok(reservations) = RESERVATIONS.lock() else { return false; };
    reservations.get(path).is_some_and(|expected| {
        identity(path).ok().as_ref() == Some(expected)
            && fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
    })
}

pub fn release_directory(path: &Path) -> Result<bool, String> {
    let mut reservations = RESERVATIONS.lock().map_err(|e| e.to_string())?;
    let Some(expected) = reservations.remove(path) else {
        return Ok(false);
    };
    if identity(path).ok() != Some(expected) {
        return Ok(false);
    }
    // remove_dir never removes files or a non-empty prefix, even if content arrived after the check.
    match fs::remove_dir(path) {
        Ok(()) => Ok(true),
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DirectoryNotEmpty | ErrorKind::NotFound
            ) =>
        {
            Ok(false)
        }
        Err(error) => Err(format!("Não foi possível remover a pasta vazia: {error}")),
    }
}
pub fn reserve_directory(root: &Path, folder: &str, reusable: bool) -> Result<PathBuf, String> {
    if folder.is_empty()
        || folder == "."
        || folder == ".."
        || folder.contains('/')
        || folder.contains('\\')
    {
        return Err("Nome de pasta inválido.".into());
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let original = root.join(folder);
    if reusable && original.join("installation.json").is_file() {
        return Ok(original);
    }
    for number in 1..=10000 {
        let path = root.join(if number == 1 {
            folder.to_owned()
        } else {
            format!("{folder} ({number})")
        });
        match fs::create_dir(&path) {
            Ok(()) => {
                let result = identity(&path).and_then(|id| {
                    RESERVATIONS
                        .lock()
                        .map_err(|e| e.to_string())?
                        .insert(path.clone(), id);
                    Ok(())
                });
                if let Err(error) = result {
                    let _ = fs::remove_dir(&path);
                    return Err(error);
                }
                return Ok(path);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Não foi possível criar a pasta padrão: {error}")),
        }
    }
    Err("Não foi possível reservar uma pasta livre para o jogo.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_wizard_removes_only_its_empty_reservation() {
        let root =
            std::env::temp_dir().join(format!("peligames-cancel-folder-{}", uuid::Uuid::new_v4()));
        let empty = reserve_directory(&root, "Empty", false).unwrap();
        assert!(is_empty_reservation(&empty));
        assert!(release_directory(&empty).unwrap());
        assert!(!empty.exists());
        let existing = root.join("Existing");
        fs::create_dir(&existing).unwrap();
        assert!(!release_directory(&existing).unwrap());
        assert!(existing.exists());
        let used = reserve_directory(&root, "Used", false).unwrap();
        fs::write(used.join("save.dat"), b"keep").unwrap();
        assert!(!is_empty_reservation(&used));
        assert!(!release_directory(&used).unwrap());
        assert_eq!(fs::read(used.join("save.dat")).unwrap(), b"keep");
        let replaced = reserve_directory(&root, "Replaced", false).unwrap();
        fs::rename(&replaced, root.join("Original")).unwrap();
        fs::create_dir(&replaced).unwrap();
        assert!(!is_empty_reservation(&replaced));
        assert!(!release_directory(&replaced).unwrap());
        assert!(replaced.exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn default_installation_reserves_distinct_folders() {
        let root = std::env::temp_dir().join(format!("peligames-reserve-{}", uuid::Uuid::new_v4()));
        let first = reserve_directory(&root, "Among Us", false).unwrap();
        fs::write(first.join("saves"), b"keep").unwrap();
        fs::write(root.join("Among Us (2)"), b"occupied").unwrap();
        assert_eq!(
            reserve_directory(&root, "Among Us", false).unwrap(),
            root.join("Among Us (3)")
        );
        assert_eq!(fs::read(first.join("saves")).unwrap(), b"keep");
        assert!(reserve_directory(&root, "../outside", false).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}

pub fn folder_name(title: &str) -> String {
    let normalized: String = title
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let normalized = normalized.trim_matches(|c: char| c == '.' || c.is_whitespace());
    let mut result = String::new();
    for c in normalized.chars() {
        if result.len() + c.len_utf8() > 200 {
            break;
        }
        result.push(c);
    }
    let result = result.trim();
    if result.is_empty() {
        "Jogo".into()
    } else {
        result.into()
    }
}
