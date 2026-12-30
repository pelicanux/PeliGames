//! How the memory of the pictures goes back to the system, and when.
use crate::{screens::library::artwork, state::Shell};
use gpui::*;

/// Pictures are read in many threads. Without a fixed limit, glibc learns to keep blocks of this
/// size for each thread, and what was freed stays with the launcher.
const LARGE_BLOCK: libc::c_int = 256 * 1024;
/// Covers and banners of the library.
const ARTWORK: usize = 80 * 1024 * 1024;
/// Pictures of the posts and of the conversations.
const MEDIA: usize = 160 * 1024 * 1024;

/// Before any other thread starts.
pub fn return_large_blocks() {
    #[cfg(target_env = "gnu")]
    // SAFETY: it only changes a number of the allocator, and there is no other thread yet.
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, LARGE_BLOCK);
    }
}

impl Shell {
    /// Lets go of the pictures that are no longer seen. Call it before the window is drawn.
    pub(crate) fn release_pictures(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        artwork::trim(ARTWORK, window, cx);
        let media = &mut self.community.media;
        self.retired_images.extend(media.trim(MEDIA));
        if media.let_go_any() {
            // What this drawing misses is asked again after it.
            cx.on_next_frame(window, |s, _, cx| s.bring_back_pictures(cx));
        }
        for image in self.retired_images.drain(..).chain(self.scene.retired.drain(..)) {
            cx.drop_image(image, Some(window));
        }
    }
}
