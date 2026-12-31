//! Crop before rounding: GPUI's ObjectFit::Cover rounds the oversized image,
//! not its viewport, so a cropped image can otherwise retain square corners.
use super::*;
use crate::widgets::{neon::rounded, picture_cache::PictureCache};
use image::DynamicImage;
use peligames_scene::GenericArt;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub(crate) struct Source {
    path: PathBuf,
    banner: bool,
    width: u32,
    height: u32,
}
impl Source {
    pub(crate) fn new(source: Option<&str>, width: f32, height: f32, banner: bool) -> Option<Self> {
        let path = source.and_then(cached_local_artwork_path)?;
        let (width, height) = target_dimensions(width, height, banner);
        Some(Self { path, banner, width, height })
    }

    /// The picture, or nothing while it is loaded.
    pub(crate) fn load(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
        if let Some(ready) = self.ready() {
            return Some(Ok(ready));
        }
        window.use_asset::<CroppedArtwork>(self, cx)
    }

    /// The picture when it is already in memory, which is never in the tests.
    fn ready(&self) -> Option<Arc<RenderImage>> {
        if cfg!(test) {
            return None;
        }
        ready_images().lock().ok()?.get(self).cloned()
    }
}
struct CroppedArtwork;

static CACHE_DIR: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn set_cache_dir(dir: PathBuf) {
    let _ = CACHE_DIR.set(dir);
}

fn ready_images() -> &'static Mutex<PictureCache<Source>> {
    static READY: OnceLock<Mutex<PictureCache<Source>>> = OnceLock::new();
    READY.get_or_init(Default::default)
}

/// Lets go of the pictures past `limit` bytes that were not in the last drawing.
pub(crate) fn trim(limit: usize, window: &mut Window, cx: &mut App) {
    let gone = ready_images().lock().map(|mut ready| ready.trim(limit)).unwrap_or_default();
    for (source, picture) in gone {
        cx.remove_asset::<CroppedArtwork>(&source);
        cx.drop_image(picture, Some(window));
    }
}

pub(crate) use peligames_desktop::artwork_thumbnails::target_dimensions;

pub(crate) fn cached_local_artwork_path(source: &str) -> Option<PathBuf> {
    if GenericArt::from_source(source).is_some() {
        return Some(PathBuf::from(source));
    }
    if cfg!(test) {
        return peligames_desktop::library::local_artwork_path(source);
    }
    static PATHS: OnceLock<Mutex<HashMap<String, Option<PathBuf>>>> = OnceLock::new();
    let cache = PATHS.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(found) = guard.get(source)
    {
        return found.clone();
    }
    let resolved = peligames_desktop::library::local_artwork_path(source);
    if resolved.is_some()
        && let Ok(mut guard) = cache.lock()
    {
        guard.insert(source.to_string(), resolved.clone());
    }
    resolved
}

/// The picture of a game, when it is still in the disk.
pub(crate) fn available(source: &Option<String>) -> Option<&str> {
    source.as_deref().filter(|source| cached_local_artwork_path(source).is_some())
}

fn cache_file_for(source: &Source) -> Option<PathBuf> {
    if cfg!(test)
        || source.path.ancestors().any(|path| {
            path.file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|name| name.starts_with("peligames-installation-artwork-"))
        })
    {
        return None;
    }
    let filename = peligames_desktop::artwork_thumbnails::cache_filename(
        &source.path, source.width, source.height, source.banner,
    )?;
    let dir = CACHE_DIR
        .get()
        .cloned()
        .unwrap_or_else(|| std::env::temp_dir().join("peligames-artwork-cache"));
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.join(filename))
}

pub(super) fn load_source_image(source: &Source) -> Result<Arc<RenderImage>, ImageCacheError> {
    if let Some(existing) = source.ready() {
        return Ok(existing);
    }
    let expected_len = (source.width as usize)
        .saturating_mul(source.height as usize)
        .saturating_mul(4);
    let cache_path = cache_file_for(source);
    let mut rgba_bytes = None;
    if let Some(ref cpath) = cache_path
        && let Ok(bytes) = std::fs::read(cpath)
        && bytes.len() == expected_len
    {
        peligames_desktop::artwork_thumbnails::mark_used(cpath);
        rgba_bytes = Some(bytes);
    }
    let mut pixels = if let Some(bytes) = rgba_bytes {
        image::RgbaImage::from_raw(source.width, source.height, bytes)
            .expect("validated thumbnail byte length")
    } else {
        let picture = read_picture(&source.path, source.banner)?;
        let cropped = crop(picture, source.width, source.height);
        if let Some(ref cpath) = cache_path {
            let tmp = cpath.with_extension(format!("tmp-{}", std::process::id()));
            if std::fs::write(&tmp, cropped.as_raw()).is_ok() && source.path.is_file() {
                let _ = std::fs::rename(&tmp, cpath);
                if !source.path.is_file() {
                    let _ = std::fs::remove_file(cpath);
                }
            }
            let _ = std::fs::remove_file(&tmp);
        }
        cropped
    };
    if !source.banner {
        peligames_scene::store_cached_cover(
            source.path.clone(),
            pixels.width(),
            pixels.height(),
            pixels.as_raw().clone(),
        );
    }
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    let rendered = Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        pixels
    )]));
    if !cfg!(test)
        && let Ok(mut guard) = ready_images().lock()
    {
        guard.insert(source.clone(), rendered.clone());
    }
    Ok(rendered)
}

/// Pre-warm visible recent banners and first-screen library covers before first
/// paint so cached artwork renders on frame 1 without async pop-in.
pub(crate) fn prewarm(
    games: &[peligames_desktop::library::LibraryGame],
    language: &str,
    recent_w: f32,
    recent_h: f32,
) {
    if cfg!(test) || games.is_empty() {
        return;
    }
    let ordered = super::model::filtered(games, "", "all", language);
    let recents = super::model::recent_from_filtered(games, &ordered);
    let (rw, rh) = target_dimensions(recent_w, recent_h, true);
    let (cw, ch) = target_dimensions(0., 0., false);
    let mut sources = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for &idx in &recents {
        let g = &games[idx];
        let raw = g.banner_url.as_deref().or(g.info.cover_url.as_deref());
        let raw = raw.unwrap_or_else(|| generic_source(&g.info.name));
        if let Some(path) = cached_local_artwork_path(raw) {
            let s = Source {
                path,
                banner: true,
                width: rw,
                height: rh,
            };
            if seen.insert(s.clone()) {
                sources.push(s);
            }
        }
    }
    for &idx in ordered.iter().take(24) {
        let info = &games[idx].info;
        let raw = info.cover_url.as_deref().unwrap_or_else(|| generic_source(&info.name));
        if let Some(path) = cached_local_artwork_path(raw) {
            let s = Source {
                path,
                banner: false,
                width: cw,
                height: ch,
            };
            if seen.insert(s.clone()) {
                sources.push(s);
            }
        }
    }
    if sources.is_empty() {
        return;
    }
    let workers = sources.len().min(4);
    let queue = Mutex::new(sources.into_iter());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(source) = queue.lock().ok().and_then(|mut q| q.next()) {
                    let _ = load_source_image(&source);
                }
            });
        }
    });
}

impl Asset for CroppedArtwork {
    type Source = Source;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;
    fn load(
        source: Source,
        _: &mut App,
    ) -> impl std::future::Future<Output = Self::Output> + Send + 'static {
        async move { load_source_image(&source) }
    }
}
fn crop(image: image::DynamicImage, width: u32, height: u32) -> image::RgbaImage {
    let src = image.into_rgba8();
    let (sw, sh) = src.dimensions();
    if sw == 0 || sh == 0 || width == 0 || height == 0 {
        return image::RgbaImage::new(width.max(1), height.max(1));
    }
    let target_aspect = width as f64 / height as f64;
    let src_aspect = sw as f64 / sh as f64;
    let (cw, ch) = if src_aspect > target_aspect {
        (
            ((sh as f64 * target_aspect).round() as u32).clamp(1, sw),
            sh,
        )
    } else {
        (
            sw,
            ((sw as f64 / target_aspect).round() as u32).clamp(1, sh),
        )
    };
    let cx = (sw - cw) / 2;
    let cy = (sh - ch) / 2;
    let sub = image::imageops::crop_imm(&src, cx, cy, cw, ch).to_image();
    if cw == width && ch == height {
        sub
    } else {
        image::imageops::resize(&sub, width, height, image::imageops::FilterType::Triangle)
    }
}
fn cached_cover(source: Option<&str>) -> Option<Arc<RenderImage>> {
    let path = source.and_then(cached_local_artwork_path)?;
    let (width, height) = target_dimensions(0., 0., false);
    Source { path, banner: false, width, height }.ready()
}

/// The cover of a game, or the one of those that have none, when it was already read.
pub(crate) fn cached_game_cover(info: &peligames_desktop::GameInfo) -> Option<Arc<RenderImage>> {
    cached_cover(Some(available(&info.cover_url).unwrap_or_else(|| generic_source(&info.name))))
}

/// Whether `artwork` draws this picture at once, without waiting for it to be loaded.
pub(crate) fn is_ready(source: &str, width: f32, height: f32, banner: bool) -> bool {
    let Some(path) = cached_local_artwork_path(source).filter(|_| !cfg!(test)) else {
        return true;
    };
    let (width, height) = target_dimensions(width, height, banner);
    let source = Source { path, banner, width, height };
    ready_images().lock().is_ok_and(|ready| ready.contains(&source))
}

/// What stands for the address of the picture of a game that has none.
pub(crate) fn generic_source(name: &str) -> &'static str {
    GenericArt::of(name).source
}

pub(crate) fn generic_cover(
    name: &str,
    radius: impl Into<Corners<Pixels>>,
) -> Option<AnyElement> {
    artwork(Some(generic_source(name)), radius, 0., 0., false)
}

/// Reads a picture of a game, from the disk or one of those that come with the launcher.
pub(crate) fn read_picture(path: &Path, banner: bool) -> Result<DynamicImage, ImageCacheError> {
    if let Some(art) = path.to_str().and_then(GenericArt::from_source) {
        return Ok(art.picture(banner)?.into());
    }
    let mut reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode()?)
}

pub(crate) fn artwork(
    source: Option<&str>,
    radius: impl Into<Corners<Pixels>>,
    width: f32,
    height: f32,
    banner: bool,
) -> Option<AnyElement> {
    artwork_styled(source, radius, width, height, banner, false)
}

pub(crate) fn artwork_styled(
    source: Option<&str>,
    radius: impl Into<Corners<Pixels>>,
    width: f32,
    height: f32,
    banner: bool,
    grayscale: bool,
) -> Option<AnyElement> {
    let radius = radius.into();
    let source = Source::new(source, width, height, banner)?;
    if let Some(ready) = source.ready() {
        return Some(
            rounded(img(ready), radius)
                .grayscale(grayscale)
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill)
                .into_any_element(),
        );
    }
    Some(
        rounded(img(move |window: &mut Window, cx: &mut App| source.load(window, cx)), radius)
        .grayscale(grayscale)
        .absolute()
        .inset_0()
        .size_full()
        .object_fit(ObjectFit::Fill)
        .into_any_element(),
    )
}
#[cfg(test)]
mod tests {
    use super::crop;
    #[test]
    fn crop_fills_the_rounded_viewport_instead_of_rounding_outside_it() {
        let source = image::RgbaImage::from_fn(12, 4, |x, _| {
            image::Rgba([if (4..8).contains(&x) { 255 } else { 0 }, 0, 0, 255])
        });
        let result = crop(image::DynamicImage::ImageRgba8(source), 4, 4);
        assert_eq!(result.dimensions(), (4, 4));
        assert!(result.pixels().all(|p| p[0] == 255));
    }
    #[test]
    fn target_dimensions_preserve_recent_banner_aspect_ratio() {
        for (w, h) in [(248.0f32, 146.0f32), (440.0, 146.0), (218.0, 146.0)] {
            let (tw, th) = super::target_dimensions(w, h, true);
            let card_aspect = w / h;
            let crop_aspect = tw as f32 / th as f32;
            assert!(
                (card_aspect - crop_aspect).abs() / card_aspect < 0.03,
                "banner crop stretched for {w}x{h}: {tw}x{th}"
            );
        }
        assert_eq!(super::target_dimensions(155., 232., false), (320, 480));
    }
}
