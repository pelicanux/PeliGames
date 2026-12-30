//! Disk keys for cover variants, shared by artwork rendering and uninstall.
use peligames_core::{maintenance::journal::validate_ancestors, paths};
use std::{
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

pub(crate) fn directory(root: &Path) -> PathBuf {
    paths::layout::join(root, "cache/artwork-thumbnails")
}

pub fn cache_filename(source: &Path, width: u32, height: u32, banner: bool) -> Option<String> {
    let metadata = fs::metadata(source).ok()?;
    Some(filename(source, &metadata, width, height, banner))
}

fn filename(
    source: &Path,
    metadata: &fs::Metadata,
    width: u32,
    height: u32,
    banner: bool,
) -> String {
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs());
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hash);
    metadata.len().hash(&mut hash);
    modified.hash(&mut hash);
    width.hash(&mut hash);
    height.hash(&mut hash);
    banner.hash(&mut hash);
    format!("{:016x}.rgba", hash.finish())
}

pub fn target_dimensions(width: f32, height: f32, banner: bool) -> (u32, u32) {
    if !banner {
        return (320, 480);
    }
    let aspect = if width > 1. && height > 1. {
        (width / height).clamp(0.5, 4.5)
    } else {
        560. / 260.
    };
    let target_w = (((280. * aspect) / 8.).round() as u32 * 8).clamp(160, 1280);
    (target_w, 280)
}

/// Tells `prune` that a variant is still of use, at most once a day.
pub fn mark_used(variant: &Path) {
    const DAY: Duration = Duration::from_secs(86_400);
    let Ok(file) = fs::File::options().write(true).open(variant) else { return };
    let used = file.metadata().and_then(|data| data.modified()).ok();
    if used.and_then(|used| used.elapsed().ok()).is_some_and(|since| since > DAY) {
        let _ = file.set_modified(SystemTime::now());
    }
}

/// Removes the variants that were not used for the longest, until they fit in `limit` bytes. Each
/// width of the window makes new ones, and any of them can be made again.
pub(crate) fn prune(cache: &Path, limit: u64) -> Result<(), String> {
    validate_ancestors(&cache.join("asset"))?;
    let Ok(entries) = fs::read_dir(cache) else { return Ok(()) };
    let mut variants: Vec<_> = entries
        .flatten()
        .filter(|entry| is_variant(&entry.file_name().to_string_lossy()))
        .filter_map(|entry| {
            let data = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            Some((data.modified().ok()?, data.len(), entry.path()))
        })
        .collect();
    variants.sort_unstable();
    let mut whole: u64 = variants.iter().map(|(_, length, _)| length).sum();
    for (_, length, path) in variants {
        if whole <= limit {
            break;
        }
        fs::remove_file(path).map_err(|error| error.to_string())?;
        whole -= length;
    }
    Ok(())
}

fn is_variant(name: &str) -> bool {
    name.strip_suffix(".rgba")
        .is_some_and(|hash| hash.len() == 16 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

pub(crate) fn owned_variants(root: &Path, source: &Path) -> Result<Vec<PathBuf>, String> {
    let cache = directory(root);
    // Check before deriving or probing paths below an optionally absent cache.
    validate_ancestors(&cache.join("asset"))?;
    let metadata = fs::metadata(source).map_err(|error| error.to_string())?;
    let (cover_width, cover_height) = target_dimensions(0., 0., false);
    let standard = filename(source, &metadata, cover_width, cover_height, false);
    let banners = (160..=1280)
        .step_by(8)
        .map(|width| filename(source, &metadata, width, 280, true));
    Ok(std::iter::once(standard)
        .chain(banners)
        .map(|name| cache.join(name))
        .filter(|path| path.exists())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variants_not_used_for_the_longest_are_removed() {
        let cache = std::env::temp_dir().join(format!("peligames-prune-{}", std::process::id()));
        fs::create_dir_all(&cache).unwrap();
        let old = SystemTime::now() - Duration::from_secs(10 * 86_400);
        let write = |name: &str, days: u64| {
            let path = cache.join(name);
            fs::write(&path, [0; 100]).unwrap();
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(old + Duration::from_secs(days * 86_400)).unwrap();
            path
        };
        let variants = [2, 0, 1].map(|day| write(&format!("{day:016x}.rgba"), day));
        let other = write("notes.txt", 0);
        mark_used(&variants[1]);
        prune(&cache, 200).unwrap();
        assert_eq!(variants.each_ref().map(|path| path.exists()), [true, true, false]);
        prune(&cache, 0).unwrap();
        assert!(variants.iter().all(|path| !path.exists()) && other.exists());
        fs::remove_dir_all(&cache).unwrap();
        assert!(prune(&cache, 0).is_ok());
    }
}
