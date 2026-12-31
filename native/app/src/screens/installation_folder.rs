//! The default folder of a new game, which follows its name. The disk is only touched when the
//! installation starts.
use crate::state::Shell;
use gpui::*;

#[derive(Default)]
pub(crate) struct State {
    /// The default folder was chosen, for a game with this name.
    following: Option<Following>,
}

#[derive(Default)]
struct Following {
    name: String,
    folder: String,
}

impl State {
    pub fn is_chosen(&self) -> bool {
        self.following.is_some()
    }
}

impl Shell {
    pub fn choose_default_folder(&mut self, cx: &mut Context<Self>) {
        self.game_directory.update(cx, |input, cx| input.set_content(String::new(), cx));
        self.installation_folder.following = Some(Following::default());
        self.follow_game_name(cx);
        cx.notify();
    }

    /// The name or the folder may have changed. Another folder is a choice of the person.
    pub(crate) fn follow_game_name(&mut self, cx: &mut Context<Self>) {
        let Some(following) = &mut self.installation_folder.following else {
            return;
        };
        if self.game_directory.read(cx).content != following.folder {
            self.installation_folder.following = None;
            return;
        }
        let name = self.game_name.read(cx).content.trim().to_string();
        if self.installation_busy || following.name == name {
            return;
        }
        let folder = if name.is_empty() {
            Ok(String::new())
        } else {
            self.services
                .default_installation_folder(&self.isolated_home, &name)
                .map(|path| path.to_string_lossy().into_owned())
        };
        match folder {
            Ok(folder) => {
                *following = Following { name, folder: folder.clone() };
                self.game_directory.update(cx, |input, cx| input.set_content(folder, cx));
            }
            Err(error) => self.message = Some(error),
        }
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use crate::{
        navigation::Route,
        screens::appimage::tests::{Computer, click, launcher},
    };
    use gpui::TestAppContext;
    use std::sync::{Arc, atomic::{AtomicBool, Ordering}};

    #[gpui::test]
    fn the_default_folder_follows_the_name_and_is_not_created(cx: &mut TestAppContext) {
        cx.update(crate::widgets::input::init);
        let (_profile, shell, _, cx) = launcher("default-folder", Computer::default(), cx);
        shell.update(cx, |shell, cx| {
            shell.preferences.reduce_motion = true;
            shell.library_runtime.loaded = true;
            shell.route = Route::Install;
            cx.notify();
        });
        cx.run_until_parked();
        let library = shell.read_with(cx, |shell, _| shell.isolated_home.join("Games/PeliGames"));
        assert!(cx.debug_bounds("installation-folder-hint").is_none());
        click(cx, "installation-default-folder");
        assert!(cx.debug_bounds("installation-folder-hint").is_some());

        for name in ["Hollow", "Hollow Knight", ""] {
            shell.update(cx, |shell, cx| {
                shell.game_name.update(cx, |input, cx| input.set_content(name.into(), cx));
            });
            cx.run_until_parked();
            let folder = shell.read_with(cx, |shell, cx| shell.game_directory.read(cx).content.to_string());
            let expected = if name.is_empty() { String::new() } else { library.join(name).to_string_lossy().into() };
            assert_eq!(folder, expected);
        }
        // A folder of the person stays, whatever the name is.
        for (field, text) in [("folder", "/mnt/games"), ("name", "Celeste")] {
            shell.update(cx, |shell, cx| {
                let input = if field == "name" { &shell.game_name } else { &shell.game_directory };
                input.update(cx, |input, cx| input.set_content(text.into(), cx));
            });
            cx.run_until_parked();
        }
        shell.read_with(cx, |shell, cx| {
            assert_eq!(shell.game_directory.read(cx).content.as_ref() as &str, "/mnt/games");
        });
        assert!(!library.exists());
    }

    #[gpui::test]
    fn the_window_stays_while_a_game_is_installed(cx: &mut TestAppContext) {
        let (_profile, shell, _, cx) = launcher("close-installing", Computer::default(), cx);
        let cancel = Arc::new(AtomicBool::new(false));
        shell.update(cx, |shell, cx| {
            assert!(shell.may_close(cx));
            shell.installation_cancel = Some(cancel.clone());
            assert!(!shell.may_close(cx));
            assert!(!shell.chrome_ui.toasts.is_empty());
            cancel.store(true, Ordering::Relaxed);
            assert!(shell.may_close(cx));
        });
    }
}
