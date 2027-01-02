//! Asks the desktop for the whole screen and gives the window back as it was.
use gpui::Window;

/// The desktop answers later and may refuse, and what exists is a toggle. A new request waits
/// for the previous answer; otherwise leaving right after entering would be lost.
#[derive(Default)]
pub(crate) struct WindowState {
    wanted: Option<bool>,
    requested: Option<bool>,
    /// Whether the window already covered the screen before it was asked for.
    before: bool,
}

impl WindowState {
    pub fn enter(&mut self, window: &Window) {
        self.before = window.is_fullscreen() && self.requested.is_none();
        self.wanted = Some(true);
        self.settle(window);
    }

    pub fn leave(&mut self, window: &Window) {
        self.wanted = Some(self.before);
        self.settle(window);
    }

    /// Called on every frame, which also happens when the window changes size.
    pub fn settle(&mut self, window: &Window) {
        if self.must_toggle(window.is_fullscreen()) {
            window.toggle_fullscreen();
        }
    }

    fn must_toggle(&mut self, fullscreen: bool) -> bool {
        if self.requested == Some(fullscreen) {
            self.requested = None;
        }
        if self.requested.is_some() {
            return false;
        }
        self.requested = self.wanted.take().filter(|wanted| *wanted != fullscreen);
        self.requested.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::WindowState;

    #[test]
    fn leaving_before_the_answer_of_the_desktop_is_not_lost() {
        let mut state = WindowState {
            wanted: Some(true),
            ..Default::default()
        };
        assert!(state.must_toggle(false));
        state.wanted = Some(false);
        assert!(!state.must_toggle(false), "the first request has no answer yet");
        assert!(state.must_toggle(true));
        assert!(!state.must_toggle(false));
        assert!(!state.must_toggle(true), "a choice made on the desktop is left alone");
    }
}
