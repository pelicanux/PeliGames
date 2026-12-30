//! The pictures of games: the ones that are in this computer and the ones that are posted.
use crate::{DesktopServices, chosen_image, proton::runtime};
use image::{DynamicImage, codecs::jpeg::JpegEncoder, imageops::FilterType};
use peligames_core::{
    game_activity::STEAM_ROOTS,
    matrix::chat::{Picture, post_picture},
};
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

const LIMITS: chosen_image::Limits = chosen_image::Limits { megabytes: 60, side: 8192 };
const SIZE: u32 = 1920;
const QUALITY: u8 = 86;
/// The newest ones are what a person has just played.
const MOST: usize = 60;
/// Folders inside the one of the pictures are read too, but not the whole disk.
const DEPTH: usize = 2;

/// A picture in this computer that may be posted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screenshot {
    pub path: PathBuf,
    /// The game of the Steam that it is of.
    pub steam_app: Option<String>,
    modified: SystemTime,
}

/// The newest pictures of the Steam and of the folder of pictures. Slow: not for the thread of
/// the interface.
pub fn screenshots(home: &Path) -> Vec<Screenshot> {
    let mut found = vec![];
    let mut seen = vec![];
    for root in STEAM_ROOTS {
        // One may be a link to the other.
        let Ok(users) = home.join(root).join("userdata").canonicalize() else {
            continue;
        };
        if !seen.contains(&users) {
            of_steam(&users, &mut found);
            seen.push(users);
        }
    }
    collect(&pictures(home), DEPTH, None, &mut found);
    found.sort_by(|a, b| b.modified.cmp(&a.modified));
    found.dedup_by(|a, b| a.path == b.path);
    found.truncate(MOST);
    found
}

fn folders(path: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(path).into_iter().flatten().flatten()
}

fn of_steam(users: &Path, found: &mut Vec<Screenshot>) {
    for user in folders(users) {
        for app in folders(&user.path().join("760/remote")) {
            let id = app.file_name().to_string_lossy().into_owned();
            collect(&app.path().join("screenshots"), 0, Some(&id), found);
        }
    }
}

fn collect(folder: &Path, depth: usize, app: Option<&str>, found: &mut Vec<Screenshot>) {
    for entry in folders(folder) {
        let (path, Ok(kind)) = (entry.path(), entry.file_type()) else {
            continue;
        };
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if kind.is_dir() && depth > 0 && !hidden {
            collect(&path, depth - 1, app, found);
        } else if kind.is_file()
            && !hidden
            && is_picture(&path)
            && let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified())
        {
            found.push(Screenshot { path, steam_app: app.map(str::to_owned), modified });
        }
    }
}

fn is_picture(path: &Path) -> bool {
    let extension = path.extension().map(|extension| extension.to_ascii_lowercase());
    extension
        .is_some_and(|extension| ["png", "jpg", "jpeg", "webp"].iter().any(|e| extension == *e))
}

/// The folder of pictures that the desktop of the person uses.
fn pictures(home: &Path) -> PathBuf {
    let chosen = fs::read_to_string(home.join(".config/user-dirs.dirs")).ok().and_then(|text| {
        let value = text.lines().find_map(|line| line.trim().strip_prefix("XDG_PICTURES_DIR="))?;
        let value = value.trim().trim_matches('"');
        Some(match value.strip_prefix("$HOME") {
            Some(inside) => home.join(inside.trim_start_matches('/')),
            None => PathBuf::from(value),
        })
    });
    // Some desktops point it to the home when there is no such folder.
    chosen
        .filter(|path| path.is_absolute() && path != home)
        .unwrap_or_else(|| home.join("Pictures"))
}

/// What is posted: smaller, and without what the file says about where and how it was taken.
fn prepare(path: &Path) -> Result<Picture, String> {
    let picture = chosen_image::read(path, LIMITS)?;
    let big = picture.width().max(picture.height()) > SIZE;
    jpeg(if big { picture.resize(SIZE, SIZE, FilterType::Lanczos3) } else { picture })
}

/// A small copy, as a JPEG, to choose the picture by.
pub fn thumbnail(path: &Path) -> Result<Vec<u8>, String> {
    Ok(jpeg(chosen_image::read(path, LIMITS)?.thumbnail(640, 640))?.bytes)
}

fn jpeg(picture: DynamicImage) -> Result<Picture, String> {
    let picture = picture.into_rgb8();
    let mut bytes = vec![];
    picture
        .write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, QUALITY))
        .map_err(|error| error.to_string())?;
    Ok(Picture { bytes, width: picture.width(), height: picture.height() })
}

impl DesktopServices {
    pub fn matrix_post_picture(
        &self,
        room: &str,
        path: &Path,
        caption: &str,
        game: Option<&str>,
    ) -> Result<String, String> {
        let picture = prepare(path)?;
        runtime()?.block_on(post_picture(room, picture, caption, game))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;

    fn picture(path: &Path, size: (u32, u32), age: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        RgbImage::new(size.0, size.1).save(path).unwrap();
        let modified = SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000 - age);
        fs::File::options().write(true).open(path).unwrap().set_modified(modified).unwrap();
    }

    #[test]
    fn the_newest_pictures_come_first_and_the_steam_says_the_game() {
        let home = tempfile::tempdir().unwrap();
        let home = home.path();
        let steam = home.join(".local/share/Steam/userdata/1/760/remote/620/screenshots");
        picture(&steam.join("a.jpg"), (8, 8), 20);
        picture(&steam.join("thumbnails/a.jpg"), (8, 8), 1);
        fs::create_dir_all(home.join(".config")).unwrap();
        fs::write(home.join(".config/user-dirs.dirs"), "XDG_PICTURES_DIR=\"$HOME/Imagens\"\n")
            .unwrap();
        picture(&home.join("Imagens/Capturas/b.PNG"), (8, 8), 10);
        picture(&home.join("Imagens/.cache/c.png"), (8, 8), 5);
        fs::write(home.join("Imagens/notes.txt"), "text").unwrap();
        let found = screenshots(home);
        let names: Vec<_> =
            found.iter().map(|one| one.path.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, ["b.PNG", "a.jpg"]);
        assert_eq!(found[1].steam_app.as_deref(), Some("620"));
    }

    #[test]
    fn a_picture_is_posted_smaller_and_another_file_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("big.png");
        picture(&path, (3840, 2160), 0);
        let ready = prepare(&path).unwrap();
        assert_eq!((ready.width, ready.height), (1920, 1080));
        assert!(ready.bytes.starts_with(&[0xff, 0xd8]));
        assert!(thumbnail(&path).unwrap().len() < ready.bytes.len());
        let text = folder.path().join("text.png");
        fs::write(&text, "text").unwrap();
        assert!(prepare(&text).is_err());
    }
}
