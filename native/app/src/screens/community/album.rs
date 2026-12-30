//! The files of a post: one video or some pictures, which are seen one at a time.
use super::{gallery::Post, media::post::PostMedia};
use peligames_desktop::matrix::{
    attachment::kind_of,
    chat::{ChatMessage, MediaKind, POST_PICTURES},
};
use std::path::PathBuf;

/// What `message` shows, in order.
pub(super) fn files_of(message: &ChatMessage) -> Vec<PostMedia> {
    let first = message.media().zip(message.url.clone()).map(|(kind, url)| PostMedia {
        kind,
        url,
        preview: message.preview().map(str::to_owned),
    });
    let more = message.more.iter().filter(|_| first.is_some()).map(|one| PostMedia {
        kind: one.kind,
        url: one.url.clone(),
        preview: None,
    });
    first.clone().into_iter().chain(more).collect()
}

impl Post {
    /// What stands for the post where only one picture is seen.
    pub fn cover(&self) -> Option<&PostMedia> {
        self.media.first()
    }

    /// Which one is seen, of the ones there are.
    pub fn place(&self, turned: usize) -> usize {
        turned.min(self.media.len().saturating_sub(1))
    }

    /// `2/5`, when there is more than one.
    pub fn count(&self, turned: usize) -> Option<String> {
        let all = self.media.len();
        (all > 1).then(|| format!("{}/{all}", self.place(turned) + 1))
    }
}

/// Adds `new` to the `files` of a post that is being written. A video is alone, so it takes the
/// place of what was there. Returns whether all of them had a place.
pub fn add_files(files: &mut Vec<PathBuf>, new: impl IntoIterator<Item = PathBuf>) -> bool {
    let video = |path: &PathBuf| kind_of(path) == Some(MediaKind::Video);
    for path in new {
        if video(&path) || files.iter().any(video) {
            files.clear();
        }
        if files.contains(&path) {
            continue;
        }
        if files.len() == POST_PICTURES {
            return false;
        }
        files.push(path);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_together_and_a_video_is_alone() {
        let mut files = vec![];
        let mut add = |names: &[&str]| {
            let all = add_files(&mut files, names.iter().map(PathBuf::from));
            let names: Vec<_> = files.iter().map(|path| path.display().to_string()).collect();
            (all, names.join(" "))
        };
        assert_eq!(add(&["a.png", "b.gif", "a.png"]), (true, "a.png b.gif".into()));
        assert_eq!(add(&["c.mp4"]), (true, "c.mp4".into()));
        assert_eq!(add(&["d.jpg"]), (true, "d.jpg".into()));
        let many: Vec<_> = (0..POST_PICTURES).map(|index| format!("{index}.png")).collect();
        let many: Vec<_> = many.iter().map(String::as_str).collect();
        assert!(!add(&many).0, "one of them has no place");
    }
}
