//! The videos of the posts, kept here to be opened by the player of the computer.
use super::attachment::format_of;
use crate::{DesktopServices, paths::layout, proton::runtime};
use peligames_core::matrix::chat::{Transfer, fetch_file};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The last ones are here to be seen again without another download.
const KEPT: usize = 5;
const MOST: usize = 512 * 1024 * 1024;

/// `name` with only what is safe in the name of a file.
fn clean(name: &str) -> String {
    let name: String = name
        .chars()
        .map(|letter| if letter.is_ascii_alphanumeric() { letter } else { '-' })
        .take(80)
        .collect();
    name.trim_matches('-').to_owned()
}

fn files(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect()
}

fn kept(folder: &Path, name: &str) -> Option<PathBuf> {
    files(folder).into_iter().find(|file| file.file_stem().is_some_and(|stem| stem == name))
}

fn keep(folder: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    // Only a video is given to another program, whatever the message said that it was.
    let start = &bytes[..bytes.len().min(64)];
    let (_, extension) = format_of(start).ok_or("Este arquivo não é um vídeo conhecido.")?;
    let failed = |error: std::io::Error| error.to_string();
    fs::create_dir_all(folder).map_err(failed)?;
    let mut others = files(folder);
    others.sort_by_key(|file| fs::metadata(file).and_then(|m| m.modified()).ok());
    let old = others.len().saturating_sub(KEPT - 1);
    for file in &others[..old] {
        let _ = fs::remove_file(file);
    }
    let path = folder.join(format!("{name}.{extension}"));
    let incoming = folder.join(format!("incoming-{name}"));
    fs::write(&incoming, bytes).and_then(|()| fs::rename(&incoming, &path)).map_err(failed)?;
    Ok(path)
}

impl DesktopServices {
    /// Brings the video at `mxc`, unless it is already here as `name`, and says where it is.
    pub fn matrix_video(
        &self,
        mxc: &str,
        name: &str,
        transfer: &Transfer,
    ) -> Result<PathBuf, String> {
        let folder = layout::join(self.root(), layout::POSTED_VIDEOS);
        let name = clean(name);
        if let Some(path) = kept(&folder, &name) {
            return Ok(path);
        }
        let bytes = runtime()?.block_on(fetch_file(mxc, MOST, transfer))?;
        keep(&folder, &name, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_videos_are_kept_and_the_old_ones_leave() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("videos");
        let video = b"\0\0\0\x18ftypisom";
        assert!(keep(&folder, "a", b"#!/bin/sh").is_err());
        for index in 0..KEPT + 2 {
            let path = keep(&folder, &format!("v{index}"), video).unwrap();
            let time =
                std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(index as u64);
            fs::File::options().write(true).open(path).unwrap().set_modified(time).unwrap();
        }
        assert_eq!(files(&folder).len(), KEPT);
        assert!(kept(&folder, "v0").is_none());
        assert_eq!(kept(&folder, "v6"), Some(folder.join("v6.mp4")));
        assert_eq!(clean("../@ana:x/$b"), "ana-x--b");
    }
}
