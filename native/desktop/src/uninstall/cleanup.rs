//! Metadata and generated artwork owned by a confirmed PeliGames uninstall.
use crate::{installation, library, library_overrides};
use peligames_core::{artwork, maintenance::journal::validate_ancestors, paths};
use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

pub(super) struct Inventory {
    records: Vec<installation::Record>,
}

impl Inventory {
    pub(super) fn read(root: &Path) -> Result<Self, String> {
        let index = paths::layout::join(root, "installed-destinations.json");
        let mut records = Vec::new();
        for directory in peligames_core::installation_records::destinations(&index)? {
            if let Some(record) =
                peligames_core::installation_registry::peek(&index, Path::new(&directory))?
            {
                records.push(record);
            }
        }
        Ok(Self { records })
    }

    pub(super) fn clean(
        self,
        root: &Path,
        removed: &peligames_core::uninstall::RemovedInstallation,
        shortcuts: &[PathBuf],
        cached: Vec<library::LibraryGame>,
    ) -> Vec<String> {
        let ids = &removed.entries;
        let mut warnings = Vec::new();
        let mut artwork = BTreeSet::new();
        let mut directories = BTreeSet::new();
        for game in &cached {
            artwork.extend(game_artwork(game).map(str::to_owned));
            directories.extend(game.directory.iter().cloned());
        }
        for record in self.records {
            let mut removed_any = false;
            let mut retained_any = false;
            for game in record.entries {
                if ids.contains(&game.path) {
                    removed_any = true;
                    artwork.extend(game.cover_url);
                    directories.insert(game.directory);
                } else {
                    retained_any = true;
                }
            }
            for entry in record.overrides {
                if ids.contains(&entry.source) {
                    artwork.extend(entry.cover_url);
                }
            }
            if removed_any && !retained_any {
                artwork.extend(record.cover_url);
            }
        }
        match library_overrides::remove_peligames_artwork(root, ids) {
            Ok(removed) => artwork.extend(removed),
            Err(err) => warnings.push(format!("Capas da biblioteca: {err}")),
        }
        let playtime = paths::layout::join(root, "playtime.json");
        if let Err(err) = validate_ancestors(&playtime)
            .and_then(|()| peligames_core::playtime::remove_entries_at(&playtime, ids))
        {
            warnings.push(format!("Tempo de jogo: {err}"));
        }
        if let Err(err) = Self::clean_launch_profiles(root, &directories) {
            warnings.push(format!("Perfis PeliRun: {err}"));
        }
        let result = Self::clean_cache(root, artwork, directories);
        if let Err(err) = result {
            warnings.push(err);
        }
        if let Err(err) = clean_shortcut_icons(root, shortcuts, &removed.shortcut_icons) {
            warnings.push(format!("Ícones dos atalhos: {err}"));
        }
        warnings
    }

    /// Another entry of the same installation still uses its exported profile.
    fn clean_launch_profiles(root: &Path, directories: &BTreeSet<String>) -> Result<(), String> {
        let kept: BTreeSet<_> = Self::read(root)?
            .records
            .into_iter()
            .flat_map(|record| record.entries)
            .map(|entry| entry.directory)
            .collect();
        let profiles = peligames_core::launch_profiles::root_for(root)?;
        for directory in directories.difference(&kept) {
            peligames_core::launch_profiles::remove_installation_at(
                &profiles,
                Path::new(directory),
            )?;
        }
        Ok(())
    }

    fn clean_cache(
        root: &Path,
        references: BTreeSet<String>,
        directories: BTreeSet<String>,
    ) -> Result<(), String> {
        let covers = paths::layout::join(root, "covers");
        validate_ancestors(&covers.join("asset"))?;
        let cache_index = artwork::cached_index(&covers);
        let resolve = |value: &str| {
            library::local_artwork_path(value).or_else(|| {
                value
                    .starts_with("https://")
                    .then(|| cache_index.get(&artwork::url_identity(value)).cloned())
                    .flatten()
            })
        };
        // Collect raw rows as well as visible ones. Hidden and merged rows may
        // still own a local image. Portable records keep their base cover, too.
        let mut kept = BTreeSet::new();
        let mut kept_dirs = BTreeSet::new();
        for game in library::cached(root)?
            .into_iter()
            .chain(crate::library_recovery::entries(root)?)
        {
            kept.extend(game_artwork(&game).filter_map(resolve).map(normalize));
            kept_dirs.extend(game.directory);
        }
        for record in Self::read(root)?.records {
            kept.extend(record.cover_url.as_deref().and_then(resolve).map(normalize));
            kept_dirs.insert(record.directory);
            for entry in record.entries {
                kept.extend(entry.cover_url.as_deref().and_then(resolve).map(normalize));
                kept_dirs.insert(entry.directory);
            }
            for entry in record.overrides {
                kept.extend(entry.cover_url.as_deref().and_then(resolve).map(normalize));
            }
        }
        for cover in library_overrides::Overrides::read(root)?
            .covers
            .into_values()
        {
            for value in cover
                .custom
                .into_iter()
                .chain(cover.automatic)
                .chain(cover.previous)
            {
                kept.extend(resolve(&value).map(normalize));
            }
        }
        let kept_dirs: BTreeSet<_> = kept_dirs
            .into_iter()
            .map(PathBuf::from)
            .map(normalize)
            .collect();
        let analyzer = paths::layout::join(root, "analyzer_cache.json");
        validate_ancestors(&analyzer)?;
        let mut warnings = Vec::new();
        if fs::symlink_metadata(&analyzer).is_ok_and(|meta| meta.is_file()) {
            let owned_directories = directories.iter().filter_map(|directory| {
                let path = PathBuf::from(directory);
                (path.is_absolute() && !kept_dirs.contains(&normalize(path)))
                    .then_some(directory.as_str())
            });
            if let Err(err) = peligames_core::analyzer::invalidate_games(root, owned_directories) {
                warnings.push(format!("Cache de análise: {err}"));
            }
        }
        let candidates: BTreeSet<_> = references
            .iter()
            .filter_map(|value| resolve(value))
            .collect();
        for candidate in candidates {
            if !kept.contains(&normalize(candidate.clone()))
                && let Err(err) = remove_cover(root, &covers, &candidate)
            {
                warnings.push(format!("{}: {err}", candidate.display()));
            }
        }
        if warnings.is_empty() {
            Ok(())
        } else {
            Err(warnings.join("\n"))
        }
    }
}

fn normalize(path: PathBuf) -> PathBuf {
    path.canonicalize().unwrap_or(path)
}

fn game_artwork(game: &library::LibraryGame) -> impl Iterator<Item = &str> {
    [
        game.info.cover_url.as_deref(),
        game.automatic_cover_url.as_deref(),
        game.banner_url.as_deref(),
    ]
    .into_iter()
    .flatten()
}

// A reference alone does not make a user-provided image ours. Only regular
// files in our cache with a launcher-generated allocation marker are eligible.
fn remove_cover(root: &Path, covers: &Path, image: &Path) -> Result<(), String> {
    if image.parent() != Some(covers)
        || !image
            .file_stem()
            .and_then(|value| value.to_str())
            .is_some_and(paths::names::valid)
        || !image
            .extension()
            .and_then(|value| value.to_str())
            .is_some_and(|ext| matches!(ext, "png" | "jpg" | "jpeg" | "webp"))
    {
        return Ok(());
    }
    let marker = image.with_extension("identity");
    if !fs::symlink_metadata(&marker)
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= 130)
        || !fs::symlink_metadata(image).is_ok_and(|metadata| metadata.is_file())
    {
        return Ok(());
    }
    let identity = fs::read_to_string(&marker).map_err(|err| err.to_string())?;
    let identity = identity.trim();
    let digest = identity.strip_prefix("automatic-").unwrap_or(identity);
    if !is_uuid(identity)
        && !(digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
    {
        return Ok(());
    }
    let thumbnails = crate::artwork_thumbnails::owned_variants(root, image)?;
    remove_regular_file(image)?;
    // Retain markers when another extension still uses the same slot.
    if !["png", "jpg", "jpeg", "webp"]
        .iter()
        .any(|ext| fs::symlink_metadata(image.with_extension(ext)).is_ok())
    {
        remove_regular_file(&marker)?;
    }
    for thumbnail in thumbnails {
        remove_regular_file(&thumbnail)?;
    }
    Ok(())
}

fn is_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(position, byte)| {
            if matches!(position, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn clean_shortcut_icons(
    root: &Path,
    shortcuts: &[PathBuf],
    icons: &BTreeSet<PathBuf>,
) -> Result<(), String> {
    if icons.is_empty() {
        return Ok(());
    }
    let directory = paths::layout::join(root, "icons/executables");
    validate_ancestors(&directory.join("icon"))?;
    let used: BTreeSet<_> = peligames_core::desktop_shortcuts::referenced_icons(shortcuts)?
        .into_iter()
        .map(normalize)
        .collect();
    let mut warnings = Vec::new();
    for icon in icons {
        if icon.parent() != Some(&directory)
            || !icon
                .file_stem()
                .and_then(|value| value.to_str())
                .is_some_and(paths::names::valid)
            || !icon
                .extension()
                .is_some_and(|ext| ext == "png" || ext == "svg")
            || !fs::symlink_metadata(icon).is_ok_and(|meta| meta.is_file())
            || used.contains(&normalize(icon.to_path_buf()))
        {
            continue;
        }
        let marker = icon.with_extension("identity");
        if !fs::symlink_metadata(&marker).is_ok_and(|meta| meta.is_file() && meta.len() <= 65)
            || !fs::read_to_string(&marker).is_ok_and(|value| {
                let digest = value.trim();
                digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
            })
        {
            continue;
        }
        if let Err(err) = remove_regular_file(icon) {
            warnings.push(format!("{}: {err}", icon.display()));
        } else if !["png", "svg"]
            .iter()
            .any(|ext| fs::symlink_metadata(icon.with_extension(ext)).is_ok())
            && let Err(err) = remove_regular_file(&marker)
        {
            warnings.push(format!("{}: {err}", marker.display()));
        }
    }
    if warnings.is_empty() {
        Ok(())
    } else {
        Err(warnings.join("\n"))
    }
}

fn remove_regular_file(path: &Path) -> Result<(), String> {
    validate_ancestors(path)?;
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.to_string()),
        },
        Ok(_) => Ok(()),
        Err(err) if err.kind() == ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameInfo;

    #[test]
    fn cache_cleanup_preserves_other_references_and_assets_without_ownership_markers() {
        let base = tempfile::tempdir().unwrap();
        let root = base.path();
        let covers = paths::layout::join(root, "covers");
        fs::create_dir_all(&covers).unwrap();
        let shared = covers.join("shared.png");
        let unowned = covers.join("manually-copied.png");
        let unreferenced = covers.join("unreferenced.png");
        for file in [&shared, &unowned, &unreferenced] {
            fs::write(file, b"fixture").unwrap();
        }
        for file in [&shared, &unreferenced] {
            fs::write(
                file.with_extension("identity"),
                "12345678-1234-1234-1234-123456789abc",
            )
            .unwrap();
        }
        library::save(
            root,
            &[library::LibraryGame::from_info(GameInfo {
                name: "Other game".into(),
                path: "steam:12345".into(),
                launcher: "Steam".into(),
                app_id: None,
                cover_url: Some(shared.to_string_lossy().into_owned()),
            })],
        )
        .unwrap();
        let candidates = [&shared, &unowned, &unreferenced]
            .into_iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        Inventory::clean_cache(root, candidates, BTreeSet::new()).unwrap();
        assert!(shared.is_file());
        assert!(unowned.is_file());
        assert!(!unreferenced.exists());
    }
}
