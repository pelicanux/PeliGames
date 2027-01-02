//! Opens the launcher with the size that it had when it was closed, for who wants it.
use crate::state::Shell;
use gpui::*;
use peligames_desktop::window_size::Preferences;
use std::time::Duration;

const USUAL: Size<Pixels> = size(px(1200.), px(820.));
pub(crate) const LEAST: Size<Pixels> = size(px(960.), px(640.));
/// Dragging an edge changes the size many times: it is written once, after the last one.
const PAUSE: Duration = Duration::from_millis(600);

/// A size that was not written yet.
#[derive(Default)]
pub(crate) struct State(Option<Task<()>>);

fn pair(size: Size<Pixels>) -> (f32, f32) {
    (size.width.into(), size.height.into())
}

/// How the window of the launcher opens.
pub(crate) fn opening(own: &Preferences, cx: &App) -> WindowBounds {
    // It may have been in the largest screen.
    let screens = cx.displays();
    let most = screens.iter().map(|display| display.bounds().size);
    let most = most.reduce(|one, other| one.max(&other)).map(pair);
    let last = own.opening(pair(LEAST), most);
    let opening = last.map_or(USUAL, |(width, height)| size(px(width), px(height)));
    let bounds = Bounds::centered(None, opening, cx);
    if own.remember && own.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

impl Shell {
    pub(crate) fn follow_window_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let following = cx.observe_window_bounds(window, |s, window, cx| {
            if s.preferences.window_size.remember && s.note_window_size(window) {
                s.window_size.0 = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(PAUSE).await;
                    let _ = this.update(cx, |s, _| s.write_window_size());
                }));
            }
        });
        self._subscriptions.push(following);
    }

    pub(crate) fn switch_window_size(&mut self, window: &Window, cx: &mut Context<Self>) {
        let own = &mut self.preferences.window_size;
        own.remember = !own.remember;
        if own.remember {
            self.note_window_size(window);
        }
        self.window_size.0 = None;
        self.save_preferences(cx);
        cx.notify();
    }

    /// Answers whether it changed. The whole screen is a mode, not a size to come back to.
    fn note_window_size(&mut self, window: &Window) -> bool {
        let own = &mut self.preferences.window_size;
        let before = own.clone();
        match window.window_bounds() {
            WindowBounds::Windowed(bounds) => {
                own.size = Some(pair(bounds.size));
                own.maximized = false;
            }
            WindowBounds::Maximized(_) => own.maximized = true,
            WindowBounds::Fullscreen(_) => {}
        }
        *own != before
    }

    /// Also called when the launcher closes, which may be right after a change.
    pub(crate) fn write_window_size(&mut self) {
        if self.window_size.0.take().is_some()
            && let Err(error) = self.services.save_preferences(&self.preferences)
        {
            self.message = Some(error);
        }
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use super::{LEAST, PAUSE, USUAL, opening};
    use crate::{navigation::*, state::Shell};
    use gpui::{Modifiers, TestAppContext, WindowBounds, px, size};

    #[gpui::test]
    fn the_window_opens_with_the_last_size_when_the_person_wants(cx: &mut TestAppContext) {
        let root =
            std::env::temp_dir().join(format!("peligames-window-size-{}", std::process::id()));
        let host =
            peligames_desktop::DesktopServices::open(root.join(".config/PeliGames")).unwrap();
        let (shell, cx) = cx.add_window_view(|window, cx| {
            let mut shell = Shell::new(host.clone(), root.clone(), window, cx);
            shell.follow_window_size(window, cx);
            shell.route = Route::Settings;
            shell.settings_page = SettingsPage::Tools;
            shell
        });
        let stored = || host.preferences().unwrap().window_size;
        let pause = |cx: &mut gpui::VisualTestContext| {
            cx.executor().advance_clock(PAUSE * 2);
            cx.run_until_parked();
        };
        cx.simulate_resize(size(px(1100.), px(900.)));
        pause(cx);
        assert_eq!(stored().size, None, "nobody asked for it");

        let option = cx.debug_bounds("maintenance-window-size").unwrap();
        cx.simulate_click(option.center(), Modifiers::default());
        assert_eq!(stored().size, Some((1100., 900.)));
        cx.simulate_resize(size(px(1300.), px(700.)));
        assert_eq!(stored().size, Some((1100., 900.)), "it waits for the last change");
        pause(cx);
        assert_eq!(stored().size, Some((1300., 700.)));

        // Closing does not wait.
        cx.simulate_resize(size(px(1010.), px(710.)));
        shell.update(cx, |shell, cx| assert!(shell.may_close(cx)));
        let mut last = stored();
        assert_eq!(last.size, Some((1010., 710.)));

        cx.update(|_, cx| {
            let opens = opening(&last, cx);
            assert!(matches!(opens, WindowBounds::Windowed(own) if own.size == size(px(1010.), px(710.))));
            last.maximized = true;
            assert!(matches!(opening(&last, cx), WindowBounds::Maximized(_)));
            last.remember = false;
            assert!(matches!(opening(&last, cx), WindowBounds::Windowed(own) if own.size == USUAL));
        });
        assert!(LEAST.width < USUAL.width);
        let _ = std::fs::remove_dir_all(root);
    }
}
