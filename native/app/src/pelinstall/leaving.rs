//! Playing, opening the launcher and closing the window.
use super::{Assistant, Step, dialogs::Dialog};
use gpui::*;
use peligames_desktop::startup;

impl Assistant {
    pub(super) fn play(&mut self, window: &Window, cx: &mut Context<Self>) {
        if let Some(id) = self.chosen.clone() {
            self.leave_to(move || startup::launch_entry(&id), window, cx);
        }
    }

    /// Opens the launcher, on one game if given, and closes this window.
    pub(super) fn open_launcher(
        &mut self,
        game: Option<String>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_to(
            move || match game {
                Some(id) => startup::show_in_launcher(&id),
                None => startup::show_launcher(),
            },
            window,
            cx,
        );
    }

    fn leave_to(
        &mut self,
        open: impl FnOnce() -> Result<(), String> + Send + 'static,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        self.run(
            window,
            cx,
            move |_, _| open(),
            |assistant, opened, window, cx| {
                assistant.busy = false;
                match opened {
                    Ok(()) => assistant.close(window, cx),
                    Err(error) => assistant.error = Some(error),
                }
            },
        );
        cx.notify();
    }

    /// The title bar opens the launcher and keeps this window.
    pub(super) fn open_launcher_from_title(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.launcher_opening = true;
        self.run(
            window,
            cx,
            |_, _| startup::show_launcher(),
            |assistant, opened, _, _| {
                assistant.launcher_opening = false;
                if let Err(error) = opened {
                    assistant.error = Some(error);
                }
            },
        );
        cx.notify();
    }

    /// The user started choosing and nothing was installed yet.
    fn unfinished(&self, cx: &App) -> bool {
        self.outcome.is_none()
            && self.step != Step::Removed
            && (self.location.place().is_some()
                || !self.proton.value.is_empty()
                || !self.name(cx).is_empty())
    }

    pub(super) fn request_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.step == Step::Running && self.busy {
            if !self.cancelling {
                self.ask_cancel(true, window, cx);
            }
            return;
        }
        if self.busy || self.dialogs.blocks(cx) {
            return;
        }
        if self.unfinished(cx) {
            self.show_dialog(Dialog::Exit, window, cx);
        } else {
            self.close(window, cx);
        }
    }

    pub(super) fn close(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.closing = true;
        let folders = self.location.reset();
        let released = self.release(folders, cx);
        cx.spawn_in(window, async move |_, cx| {
            released.await;
            let _ = cx.update(|window, _| window.remove_window());
        })
        .detach();
    }
}
