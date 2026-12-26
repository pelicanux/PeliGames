//! Disk keys for cover variants, shared by artwork rendering and uninstall.
use peligames_core::{maintenance::journal::validate_ancestors, paths};
use std::{
    fs,
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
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
