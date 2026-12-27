//! Installation folders whose games left the library: reused as they are, or recreated empty
//! after an explicit confirmation of exactly what was shown.
use crate::{
    game_profiles::GameProfile,
    installation_paths::track_created_directory,
    installation_records::{InstallationRecord, Metadata, destinations, with_library_lock},
    installation_registry,
    prefix_processes::{lock_prefix, prefix_in_use},
    uninstall::{ensure_no_copy_dependents_at, same_location},
};
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedDestination {
    pub name: String,
    pub directory: PathBuf,
    pub prefix: PathBuf,
    /// Identifies the folder as it was inspected; recreating refuses any other state.
    pub token: String,
    /// Why this folder can only be reused.
    pub reset_refusal: Option<String>,
}

pub fn inspect_at<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    directory: &Path,
) -> Result<Option<RemovedDestination>, String> {
    with_library_lock(index, || inspect::<A, K>(index, directory))
}

fn inspect<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    directory: &Path,
) -> Result<Option<RemovedDestination>, String> {
    if !directory.join("installation.json").is_file() {
        return Ok(None);
    }
    let directory = directory.canonicalize().map_err(|e| e.to_string())?;
    let bytes = fs::read(directory.join("installation.json")).map_err(|e| e.to_string())?;
    let record: InstallationRecord<A, GameProfile, K> = serde_json::from_slice(&bytes)
        .map_err(|e| format!("Registro de instalação inválido: {e}"))?;
    if Path::new(&record.directory) != directory || !record.entries.is_empty() {
        return Ok(None);
    }
    let prefix = PathBuf::from(&record.prefix);
    if !prefix.starts_with(&directory) || !prefix.is_dir() {
        return Ok(None);
    }
    let reset_refusal = reset_refusal::<A, K>(index, &directory, &prefix)?;
    let mut hash = Sha256::new();
    hash.update(&bytes);
    for path in [&directory, &prefix] {
        let info = fs::metadata(path).map_err(|e| e.to_string())?;
        hash.update(info.dev().to_le_bytes());
        hash.update(info.ino().to_le_bytes());
    }
    Ok(Some(RemovedDestination {
        name: record.name,
        directory,
        prefix,
        token: format!("{:x}", hash.finalize()),
        reset_refusal,
    }))
}

fn reset_refusal<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    directory: &Path,
    prefix: &Path,
) -> Result<Option<String>, String> {
    if directory.join("copy.json").is_file() {
        return Ok(Some("Esta pasta pertence a uma cópia gerenciada. Desinstale a cópia antes de criar um prefixo novo neste local.".into()));
    }
    let redirected = prefix
        .canonicalize()
        .is_ok_and(|path| !path.starts_with(directory))
        || fs::symlink_metadata(prefix).is_ok_and(|meta| meta.file_type().is_symlink());
    if redirected {
        return Ok(Some("O prefixo foi redirecionado para fora da instalação. Confira as pastas antes de recriá-lo.".into()));
    }
    let roots = destinations(index)?;
    for root in roots
        .iter()
        .map(Path::new)
        .filter(|root| *root != directory)
    {
        let Some(other) =
            installation_registry::read::<InstallationRecord<A, GameProfile, K>>(index, root)?
        else {
            continue;
        };
        let shares = other.entries.iter().any(|entry| {
            same_location(Path::new(&entry.prefix), prefix)
                || entry
                    .profile
                    .as_ref()
                    .is_some_and(|profile| same_location(Path::new(&profile.base), prefix))
        });
        if shares {
            return Ok(Some("Outro jogo registrado utiliza este prefixo. Remova essas entradas antes de recriá-lo.".into()));
        }
    }
    if let Err(error) = ensure_no_copy_dependents_at::<A, K>(index, &roots, prefix) {
        return Ok(Some(error));
    }
    if !roots.iter().any(|root| Path::new(root) == directory) {
        return Ok(Some("Esta pasta não está no registro de instalações gerenciadas. Reaproveite-a ou remova os arquivos manualmente após conferir seu conteúdo.".into()));
    }
    Ok(None)
}

/// Deletes the inspected folder and leaves it empty, reserved for the new installation of
/// `executable`.
pub fn recreate_at<A: Metadata + Default, K: Metadata + Default>(
    index: &Path,
    directory: &Path,
    token: &str,
    executable: &Path,
) -> Result<(), String> {
    with_library_lock(index, || {
        let removed = inspect::<A, K>(index, directory)?
            .ok_or("Este destino não é mais uma instalação removida da biblioteca.")?;
        if removed.token != token {
            return Err("A instalação mudou. Confira novamente o aviso antes de apagar.".into());
        }
        if let Some(refusal) = removed.reset_refusal {
            return Err(refusal);
        }
        let directory = removed.directory;
        let executable = executable
            .canonicalize()
            .map_err(|_| "O executável selecionado não está disponível.")?;
        if executable.starts_with(&directory) {
            return Err("O executável selecionado está dentro da pasta que seria apagada. Escolha um executável ou instalador externo antes de recriar o prefixo.".into());
        }
        if prefix_in_use(&removed.prefix) {
            return Err("Feche o jogo e as ferramentas Wine antes de recriar o prefixo.".into());
        }
        let _lease = lock_prefix(&removed.prefix)?;
        if holds_a_mount(&directory)? {
            return Err(
                "Desmonte os perfis e outras montagens desta pasta antes de recriar o prefixo."
                    .into(),
            );
        }
        fs::remove_dir_all(&directory)
            .map_err(|e| format!("Não foi possível apagar o prefixo: {e}"))?;
        fs::create_dir(&directory).map_err(|e| {
            format!("O prefixo foi removido, mas não foi possível recriar a pasta: {e}")
        })?;
        track_created_directory(&directory)
    })
}

/// A mount, or a folder that contains mounted profiles, is never removed recursively.
fn holds_a_mount(directory: &Path) -> Result<bool, String> {
    let mounts = fs::read_to_string("/proc/self/mountinfo").map_err(|e| e.to_string())?;
    Ok(mounts
        .lines()
        .filter_map(|line| line.split_whitespace().nth(4))
        .any(|path| {
            let path = path
                .replace("\\040", " ")
                .replace("\\011", "\t")
                .replace("\\012", "\n")
                .replace("\\134", "\\");
            Path::new(&path).starts_with(directory)
        }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        advanced_settings::AdvancedSettings, game_profiles::ProfileKind,
        installation_records::add_at, installation_validation::InstallationRequest,
        uninstall::remove_entry_at,
    };
    use std::os::unix::fs::PermissionsExt;

    type Entry = crate::installation_records::InstalledEntry<AdvancedSettings, GameProfile>;

    fn add(root: &Path, index: &Path, folder: &str) -> (PathBuf, Entry) {
        let runner = root.join("runner");
        fs::create_dir_all(&runner).unwrap();
        fs::write(runner.join("proton"), "#!/bin/sh\n").unwrap();
        fs::set_permissions(runner.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
        let executable = root.join("external.exe");
        fs::write(&executable, b"MZ").unwrap();
        let directory = root.join(folder);
        let entry = add_at::<AdvancedSettings, GameProfile, ProfileKind>(
            index,
            InstallationRequest {
                name: folder.into(),
                directory: directory.to_string_lossy().into_owned(),
                executable: executable.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            },
        )
        .unwrap();
        (directory, entry)
    }

    #[test]
    fn a_removed_game_folder_is_recreated_only_as_it_was_shown() {
        let root = std::env::temp_dir().join(format!("peligames-removed-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let index = root.join("config/installed-destinations.json");
        let (directory, entry) = add(&root, &index, "Game");
        let (other, _) = add(&root, &index, "Other");
        let save = directory.join("save.dat");
        fs::write(&save, "keep").unwrap();
        let inspect = |directory: &Path| {
            inspect_at::<AdvancedSettings, ProfileKind>(&index, directory).unwrap()
        };
        let recreate = |token: &str, executable: &Path| {
            recreate_at::<AdvancedSettings, ProfileKind>(&index, &directory, token, executable)
        };
        let installer = root.join("external.exe");

        // Still in the library.
        assert_eq!(inspect(&directory), None);
        remove_entry_at::<AdvancedSettings, ProfileKind>(&index, &entry.path).unwrap();
        let removed = inspect(&directory).unwrap();
        assert_eq!(removed.name, "Game");
        assert_eq!(removed.reset_refusal, None);

        // The base of an overlay copy is refused.
        let copy = other.join("copy.json");
        let reference = serde_json::json!({"kind": "overlay", "source": directory});
        fs::write(&copy, reference.to_string()).unwrap();
        assert!(inspect(&directory).unwrap().reset_refusal.is_some());
        assert!(recreate(&removed.token, &installer).is_err());
        fs::remove_file(copy).unwrap();

        assert!(recreate("old-token", &installer).is_err());
        let inside = directory.join("setup.exe");
        fs::write(&inside, b"MZ").unwrap();
        assert!(
            recreate(&removed.token, &inside)
                .unwrap_err()
                .contains("dentro")
        );
        assert!(save.is_file());

        recreate(&removed.token, &installer).unwrap();
        assert!(fs::read_dir(&directory).unwrap().next().is_none());
        assert!(crate::installation_paths::is_empty_reservation(&directory));
        assert!(installer.is_file() && other.join("installation.json").is_file());
        fs::remove_dir_all(root).unwrap();
    }
}
