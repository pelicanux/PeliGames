//! Default library location and the folder of each game in it.
use crate::installation_destination::is_empty;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// A free folder of `root` for a new game, which is not created here. One that is empty is free,
/// and so is one of a game that left the library when it is `reusable`.
pub fn free_directory(root: &Path, folder: &str, reusable: bool) -> Result<PathBuf, String> {
    if matches!(folder, "" | "." | "..") || folder.contains(['/', '\\']) {
        return Err("Nome de pasta inválido.".into());
    }
    let original = root.join(folder);
    if reusable && original.join("installation.json").is_file() {
        return Ok(original);
    }
    std::iter::once(original)
        .chain((2..=10000).map(|number| root.join(format!("{folder} ({number})"))))
        .find(|path| {
            fs::symlink_metadata(path).map_or(true, |data| data.is_dir() && is_empty(path))
        })
        .ok_or_else(|| "Não foi encontrada uma pasta livre para o jogo.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_game_has_a_folder_that_is_only_named() {
        let root = std::env::temp_dir().join(format!("peligames-folder-{}", uuid::Uuid::new_v4()));
        let free = |reusable| free_directory(&root, "Among Us", reusable).unwrap();
        let first = free(false);
        assert_eq!(first, root.join("Among Us"));
        assert!(!root.exists());

        fs::create_dir_all(&first).unwrap();
        assert_eq!(free(false), first, "left empty by another time");
        fs::write(first.join("installation.json"), b"{}").unwrap();
        fs::write(root.join("Among Us (2)"), b"occupied").unwrap();
        assert_eq!(free(false), root.join("Among Us (3)"));
        assert_eq!(free(true), first);
        assert!(free_directory(&root, "../outside", false).is_err());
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
