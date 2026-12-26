use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InstalledProton {
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub managed_by_peligames: bool,
}
impl InstalledProton {
    pub fn display_name(&self) -> String {
        if self.managed_by_peligames {
            format!("(PG) {}", self.name)
        } else {
            self.name.clone()
        }
    }
}
fn scan_roots(roots: impl IntoIterator<Item = PathBuf>) -> Vec<InstalledProton> {
    let mut found = BTreeMap::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            // Steam aliases delegate to an existing runner; they are not another Proton.
            if path
                .join(".peligames-proton-path")
                .symlink_metadata()
                .is_ok()
            {
                continue;
            }
            if !path.is_dir() || !path.join("proton").is_file() {
                continue;
            }
            let Ok(canonical) = path.canonicalize() else {
                continue;
            };
            let name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            found
                .entry(canonical.to_string_lossy().into_owned())
                .or_insert(name);
        }
    }
    let mut result: Vec<_> = found
        .into_iter()
        .map(|(path, name)| InstalledProton { name, path, managed_by_peligames: false })
        .collect();
    result.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    result
}

/// `root` and its grouping folders (e.g. ge-proton/, cachyos-proton/ or one
/// the user made): a runner copied anywhere one level down is found, as in
/// Steam's compatibilitytools.d or Heroic's tools folders.
fn grouped(root: PathBuf) -> Vec<PathBuf> {
    let mut roots = vec![root.clone()];
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir()
                && !path.join("proton").exists()
                && !path.join("bin/wine").exists()
                && !entry.file_name().to_string_lossy().starts_with('.')
            {
                roots.push(path);
            }
        }
    }
    roots
}
/// Standalone Wine builds (a folder with bin/wine and bin/wineserver), as
/// Lutris and Heroic keep them and as a user copies one into PeliGames.
fn wine_builds(roots: impl IntoIterator<Item = PathBuf>) -> Vec<InstalledProton> {
    let mut found = BTreeMap::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_name().to_string_lossy().starts_with('.')
                || crate::installation_validation::native_wine(&path).is_none()
            {
                continue;
            }
            let Ok(canonical) = path.canonicalize() else {
                continue;
            };
            found
                .entry(canonical.to_string_lossy().into_owned())
                .or_insert_with(|| format!("{} (Wine)", entry.file_name().to_string_lossy()));
        }
    }
    found
        .into_iter()
        .map(|(path, name)| InstalledProton { name, path, managed_by_peligames: false })
        .collect()
}
fn system_wines(paths: impl IntoIterator<Item = PathBuf>) -> Vec<InstalledProton> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for directory in paths {
        if !directory.is_absolute() {
            continue;
        }
        for name in ["wine", "wine64"] {
            let path = directory.join(name);
            if crate::installation_validation::native_wine(&path).is_none() {
                continue;
            }
            let Ok(real) = path.canonicalize() else {
                continue;
            };
            if seen.insert(real) {
                found.push(InstalledProton {
                    name: format!("Wine do sistema ({name})"),
                    path: path.to_string_lossy().into_owned(),
                    managed_by_peligames: false,
                });
            }
        }
    }
    found
}

fn steam_libraries(home: &Path, data: &Path) -> BTreeSet<PathBuf> {
    let mut libraries = BTreeSet::from([
        data.to_path_buf().join("Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ]);
    for steam in libraries.clone() {
        for relative in ["config/libraryfolders.vdf", "steamapps/libraryfolders.vdf"] {
            if let Ok(vdf) = std::fs::read_to_string(steam.join(relative)) {
                for line in vdf.lines() {
                    let fields: Vec<_> = line.split('"').collect();
                    if fields.get(1) == Some(&"path") {
                        if let Some(path) = fields.get(3) {
                            libraries.insert(PathBuf::from(path.replace("\\\\", "/")));
                        }
                    }
                }
            }
        }
    }
    libraries
}

pub fn scan(
    home: &Path,
    data: &Path,
    protons: PathBuf,
    scan_steam: bool,
    system_paths: Vec<PathBuf>,
) -> Result<Vec<InstalledProton>, String> {
    let wines = protons
        .parent()
        .ok_or("Pasta de runners inválida.")?
        .join("wine");
    // Both folders exist so a user can drop a runner in without guessing the layout.
    for folder in [&protons, &wines] {
        let _ = std::fs::create_dir_all(folder);
    }
    let managed: BTreeSet<_> = crate::proton_manager::Family::ALL
        .into_iter()
        .filter_map(|family| crate::proton_manager::managed_runner_path(family, &protons))
        .collect();
    let mut roots = grouped(protons);
    roots.extend([
        home.join(".local/share/compatibilitytools.d"),
        home.join(".local/share/lutris/runners/proton"),
        home.join(".config/heroic/tools/proton"),
        home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/tools/proton"),
        PathBuf::from("/opt/proton"),
    ]);
    {
        roots.push(data.join("lutris/runners/proton"));
    }

    if scan_steam {
        roots.extend([
            PathBuf::from("/usr/share/steam/compatibilitytools.d"),
            PathBuf::from("/usr/local/share/steam/compatibilitytools.d"),
        ]);
        {
            roots.push(data.join("Steam/compatibilitytools.d"));
        }
        for library in steam_libraries(home, data) {
            roots.push(library.join("compatibilitytools.d"));
            roots.push(library.join("steamapps/common"));
        }
    }
    let mut found = scan_roots(roots);
    {
        // System Wine is always included when installed.
        let mut paths = system_paths;
        paths.extend([PathBuf::from("/usr/bin"), PathBuf::from("/usr/local/bin")]);
        found.extend(system_wines(paths));
    }
    {
        // Standalone Wine builds: PeliGames' own folder, Lutris and Heroic.
        let mut wine_roots = grouped(wines);
        wine_roots.extend([
            home.join(".local/share/lutris/runners/wine"),
            home.join(".config/heroic/tools/wine"),
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/tools/wine"),
        ]);
        {
            wine_roots.push(data.join("lutris/runners/wine"));
        }
        found.extend(wine_builds(wine_roots));
    }
    for runner in &mut found {
        runner.managed_by_peligames = managed.contains(Path::new(&runner.path));
    }
    Ok(found)
}

#[cfg(test)]
mod discovery_tests {
    use super::*;
    #[test]
    fn system_wine_discovery_deduplicates_links_and_preserves_the_command_path() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root =
            std::env::temp_dir().join(format!("peligames-system-wine-{}", uuid::Uuid::new_v4()));
        let bin = root.join("bin");
        let lib = root.join("lib");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&lib).unwrap();
        let real = lib.join("wine-loader");
        std::fs::write(&real, "#!/bin/sh\nexit 99\n").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o755)).unwrap();
        symlink(&real, bin.join("wine")).unwrap();
        symlink(&real, bin.join("wine64")).unwrap();
        assert!(
            system_wines([bin.clone()]).is_empty(),
            "no wineserver means an unusable runner"
        );
        std::fs::write(bin.join("wineserver"), "fixture").unwrap();
        std::fs::set_permissions(
            bin.join("wineserver"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        let found = system_wines([bin.clone(), bin.clone()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, bin.join("wine").to_string_lossy());
        let runner = crate::installation_validation::validate_proton(&found[0].path).unwrap();
        assert_eq!(runner, bin.join("wine"));
        assert_eq!(
            crate::installation_validation::runner_backend_with(&found[0].path, || panic!(
                "Wine must not request UMU"
            ))
            .unwrap(),
            runner
        );
        let mut command = std::process::Command::new(&runner);
        crate::installation_validation::wine_environment(
            &mut command,
            &runner,
            &root.join("prefix"),
        );
        assert!(
            command.get_envs().any(|(key, value)| key == "WINESERVER"
                && value == Some(bin.join("wineserver").as_os_str()))
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn runners_dropped_into_peligames_folders_are_found_like_steam_and_heroic() {
        use std::os::unix::fs::PermissionsExt;
        let root =
            std::env::temp_dir().join(format!("peligames-runner-drop-{}", uuid::Uuid::new_v4()));
        let protons = root.join("runners/proton");
        let wines = root.join("runners/wine");
        let proton = |dir: PathBuf| {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("proton"), "#!/bin/sh\n").unwrap();
        };
        proton(protons.join("Proton-Copied-Directly"));
        proton(protons.join("ge-proton/GE-Proton11-7"));
        proton(protons.join("my-group/Proton-In-A-Group"));
        let executable = |path: PathBuf| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        executable(wines.join("wine-staging-11/bin/wine"));
        executable(wines.join("wine-staging-11/bin/wineserver"));
        executable(wines.join("broken-wine/bin/wine")); // no wineserver: not usable
        let mut names: Vec<String> = scan_roots(grouped(protons))
            .into_iter()
            .map(|p| p.name)
            .collect();
        names.sort();
        assert_eq!(
            names,
            [
                "GE-Proton11-7",
                "Proton-Copied-Directly",
                "Proton-In-A-Group"
            ]
        );
        let found = wine_builds([wines.clone(), root.join("missing")]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "wine-staging-11 (Wine)");
        assert_eq!(
            crate::installation_validation::validate_proton(&found[0].path).unwrap(),
            wines.join("wine-staging-11").canonicalize().unwrap()
        );
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn steam_aliases_are_hidden_without_removing_or_renaming_real_runners() {
        let root = std::env::temp_dir().join(format!(
            "peligames-proton-discovery-{}",
            uuid::Uuid::new_v4()
        ));
        let real = root.join("GE-Proton-Test");
        let alias = root.join("peligames-1234567890abcdef");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir(&alias).unwrap();
        std::fs::write(real.join("proton"), "original").unwrap();
        std::os::unix::fs::symlink(real.join("proton"), alias.join("proton")).unwrap();
        std::fs::write(alias.join(".peligames-proton-path"), real.to_str().unwrap()).unwrap();
        let found = scan_roots([root.clone()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "GE-Proton-Test");
        assert_eq!(
            found[0].path,
            real.canonicalize().unwrap().to_string_lossy()
        );
        assert!(alias.join("proton").is_file());
        assert_eq!(
            std::fs::read_to_string(real.join("proton")).unwrap(),
            "original"
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
