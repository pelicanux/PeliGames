//! The pictures and the videos of games that are in this computer, and the posts with them.
use super::attachment::{kind_of, prepare};
use crate::{DesktopServices, proton::runtime};
use peligames_core::{
    game_activity::STEAM_ROOTS,
    matrix::chat::{Transfer, send_post},
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

/// The newest ones are what a person has just played.
const MOST: usize = 60;
/// Folders inside the one of the pictures are read too, but not the whole disk.
const DEPTH: usize = 2;

/// A picture, a GIF or a video in this computer that may be posted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screenshot {
    pub path: PathBuf,
    /// The game of the Steam that it is of.
    pub steam_app: Option<String>,
    modified: SystemTime,
}

/// The newest ones of the Steam and of the folders of pictures and videos. Slow: not for the thread of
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
    for (key, usual) in [("XDG_PICTURES_DIR", "Pictures"), ("XDG_VIDEOS_DIR", "Videos")] {
        collect(&chosen_folder(home, key, usual), DEPTH, None, &mut found);
    }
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
            && kind_of(&path).is_some()
            && let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified())
        {
            found.push(Screenshot { path, steam_app: app.map(str::to_owned), modified });
        }
    }
}

/// A folder as the desktop of the person has it.
pub(super) fn chosen_folder(home: &Path, key: &str, usual: &str) -> PathBuf {
    let chosen = fs::read_to_string(home.join(".config/user-dirs.dirs")).ok().and_then(|text| {
        let value =
            text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('='))?;
        let value = value.trim().trim_matches('"');
        Some(match value.strip_prefix("$HOME") {
            Some(inside) => home.join(inside.trim_start_matches('/')),
            None => PathBuf::from(value),
        })
    });
    // Some desktops point it to the home when there is no such folder.
    chosen.filter(|path| path.is_absolute() && path != home).unwrap_or_else(|| home.join(usual))
}

impl DesktopServices {
    /// Posts `text` with the files at `paths`: a video, or some pictures.
    pub fn matrix_post(
        &self,
        room: &str,
        text: &str,
        paths: &[PathBuf],
        game: Option<&str>,
        transfer: Arc<Transfer>,
    ) -> Result<String, String> {
        let files = paths.iter().map(|path| prepare(path)).collect::<Result<_, _>>()?;
        transfer.check()?;
        runtime()?.block_on(send_post(room, text, files, game, transfer))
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
        fs::create_dir_all(home.join("Videos")).unwrap();
        fs::write(home.join("Videos/c.mkv"), "video").unwrap();
        fs::write(home.join("Imagens/notes.txt"), "text").unwrap();
        let found = screenshots(home);
        let names: Vec<_> =
            found.iter().map(|one| one.path.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(names, ["c.mkv", "b.PNG", "a.jpg"]);
        assert_eq!(found[2].steam_app.as_deref(), Some("620"));
    }
}
