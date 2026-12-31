//! Where the program of a launcher is inside its prefix.
use crate::installation_validation::validate_executable;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Where the installer leaves the program of the launcher, inside the prefix.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LauncherExecutable {
    pub relative_paths: Vec<String>,
    /// The same with `*` in the place of a folder, such as the version that EA puts in its path.
    #[serde(default)]
    pub relative_globs: Vec<String>,
}

impl LauncherExecutable {
    /// The program of the recipe in `prefix`, never one that a link takes outside it. Among
    /// several versions, the newest.
    pub fn find(&self, prefix: &Path) -> Option<PathBuf> {
        let root = prefix.canonicalize().ok()?;
        let program = |path: PathBuf| {
            let real = path.canonicalize().ok().filter(|real| real.starts_with(&root))?;
            validate_executable(real.to_str()?).ok()?;
            Some((real, path))
        };
        let fixed: BTreeMap<PathBuf, PathBuf> =
            self.relative_paths.iter().filter_map(|path| program(prefix.join(path))).collect();
        match fixed.len() {
            0 => self
                .relative_globs
                .iter()
                .flat_map(|pattern| matching(prefix, pattern))
                .filter_map(program)
                .map(|(_, path)| path)
                .max_by_key(|path| numbers(path)),
            1 => fixed.into_values().next(),
            _ => None,
        }
    }
}

/// The paths that exist for `pattern`, where `*` is any one folder.
fn matching(prefix: &Path, pattern: &str) -> Vec<PathBuf> {
    pattern.split('/').fold(vec![prefix.to_path_buf()], |found, part| {
        found
            .into_iter()
            .flat_map(|folder| {
                if part != "*" {
                    return vec![folder.join(part)];
                }
                let entries = fs::read_dir(folder).into_iter().flatten().flatten();
                entries.map(|entry| entry.path()).collect()
            })
            .collect()
    })
}

/// The numbers in a path, which put 13.10 after 13.9.
fn numbers(path: &Path) -> Vec<u64> {
    path.to_string_lossy()
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|number| number.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_version_is_found_and_a_fixed_path_comes_first() {
        let root = std::env::temp_dir().join(format!("peligames-program-{}", uuid::Uuid::new_v4()));
        let program = |path: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, b"MZ").unwrap();
            path
        };
        let recipe = LauncherExecutable {
            relative_paths: vec!["drive_c/EA/EA/EA.exe".into()],
            relative_globs: vec!["drive_c/EA/*/EA/EA.exe".into()],
        };
        fs::create_dir_all(&root).unwrap();
        assert_eq!(recipe.find(&root), None);
        program("drive_c/EA/13.9.1/EA/EA.exe");
        let newest = program("drive_c/EA/13.10.0/EA/EA.exe");
        program("drive_c/EA/VC/other.exe");
        assert_eq!(recipe.find(&root), Some(newest));
        let fixed = program("drive_c/EA/EA/EA.exe");
        assert_eq!(recipe.find(&root), Some(fixed));
        fs::remove_dir_all(root).unwrap();
    }
}
