//! Persisted executable destinations shared by all per-game add-ons.
use crate::{analyzer, game_executable, paths};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
#[derive(Clone, Serialize, Deserialize)]
pub struct Destination {
    pub root: String,
    pub executable: Option<String>,
    pub dlss_destination: Option<String>,
}
fn record(root: &Path, key: &str, label: &str) -> Result<PathBuf, String> {
    let folder = paths::layout::join(root, "GameModules");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let identity = format!("{:x}", Sha256::digest(key.as_bytes()));
    let path = paths::names::allocate(&folder, label, &identity)?.with_extension("json");
    let old = folder.join(format!("{identity}.json"));
    if !path.exists() && old.is_file() {
        fs::rename(old, &path).map_err(|e| e.to_string())?;
    }
    Ok(path)
}
pub fn resolve(
    profile: &Path,
    key: &str,
    directory: &Path,
    executable: Option<&str>,
    override_path: Option<&str>,
) -> Result<Destination, String> {
    let root = directory
        .canonicalize()
        .map_err(|_| "Pasta indisponível. Verifique o disco e a montagem.")?;
    let file = record(
        profile,
        key,
        root.file_name().and_then(|n| n.to_str()).unwrap_or("game"),
    )?;
    if file.is_file() {
        let bytes = peligames_addon_kit::package::bounded_read(&file, 1024 * 1024)?;
        if let Ok(saved) = serde_json::from_slice::<Destination>(&bytes) {
            if Path::new(&saved.root) == root
                && saved.dlss_destination.as_deref().is_some_and(|p| {
                    Path::new(p)
                        .canonicalize()
                        .is_ok_and(|p| p.starts_with(&root) && p.is_dir())
                })
            {
                return Ok(saved);
            }
        }
    }
    let selected = override_path
        .and_then(|p| Path::new(p).canonicalize().ok())
        .filter(|p| p.is_dir() && p.starts_with(&root));
    let exe = if let Some(selected) = &selected {
        analyzer::scan_directory_for_exe(selected)
    } else {
        executable
            .map(Path::new)
            .map(|path| if path.is_absolute() { path.to_path_buf() } else { root.join(path) })
            .and_then(|path| path.canonicalize().ok())
            .filter(|p| p.is_file() && p.starts_with(&root))
            .or_else(|| {
                game_executable::best_executable_dir(&root, 5)
                    .and_then(|p| analyzer::scan_directory_for_exe(&p))
            })
    };
    Ok(Destination {
        root: root.to_string_lossy().into(),
        dlss_destination: selected
            .or_else(|| exe.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf))
            .map(|p| p.to_string_lossy().into()),
        executable: exe.map(|p| p.to_string_lossy().into()),
    })
}
pub fn save(
    profile: &Path,
    key: &str,
    directory: &Path,
    destination: &Path,
) -> Result<Destination, String> {
    let root = directory.canonicalize().map_err(|e| e.to_string())?;
    let selected = destination.canonicalize().map_err(|e| e.to_string())?;
    if !selected.is_dir() || !selected.starts_with(&root) {
        return Err("Selecione uma pasta dentro desta instalação do jogo.".into());
    }
    let result = Destination {
        root: root.to_string_lossy().into(),
        executable: analyzer::scan_directory_for_exe(&selected).map(|p| p.to_string_lossy().into()),
        dlss_destination: Some(selected.to_string_lossy().into()),
    };
    let file = record(
        profile,
        key,
        root.file_name().and_then(|n| n.to_str()).unwrap_or("game"),
    )?;
    peligames_mod_config::write_atomic_bytes(
        &file,
        &serde_json::to_vec(&result).map_err(|e| e.to_string())?,
        0o600,
    )?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_shipping_binary_and_restores_only_a_destination_inside_the_same_game() {
        let root = std::env::temp_dir().join(format!(
            "peligames-addon-destination-{}",
            uuid::Uuid::new_v4()
        ));
        let game = root.join("Palworld");
        let binary = game.join("Pal/Binaries/Win64");
        let custom = game.join("Alternative");
        let profile = root.join("profile");
        fs::create_dir_all(&binary).unwrap();
        fs::create_dir(&custom).unwrap();
        fs::write(game.join("Palworld.exe"), b"MZ").unwrap();
        fs::write(binary.join("Palworld-Win64-Shipping.exe"), vec![b'M'; 1024]).unwrap();
        fs::write(custom.join("Game.exe"), b"MZ").unwrap();
        let initial = resolve(&profile, "steam:fixture", &game, None, None).unwrap();
        assert_eq!(
            initial.dlss_destination.as_deref(),
            Some(binary.to_str().unwrap())
        );
        save(&profile, "steam:fixture", &game, &custom).unwrap();
        assert_eq!(
            resolve(&profile, "steam:fixture", &game, None, None)
                .unwrap()
                .dlss_destination
                .as_deref(),
            Some(custom.to_str().unwrap())
        );
        assert!(save(&profile, "steam:fixture", &game, &root).is_err());
        assert_eq!(
            resolve(&profile, "steam:fixture", &game, None, None)
                .unwrap()
                .dlss_destination
                .as_deref(),
            Some(custom.to_str().unwrap())
        );
        fs::remove_dir_all(root).unwrap();
    }
}
