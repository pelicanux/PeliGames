//! Choices of files and folders, and the folders reserved for this window.
use super::{
    Assistant, Mode, Step,
    location::{Place, Release},
};
use crate::widgets::{file_filter, input::TextInput};
use gpui::*;
use peligames_desktop::pelinstall::validate_file;
use std::path::PathBuf;

impl Assistant {
    pub(super) fn release(&self, folders: Release, cx: &App) -> Task<()> {
        let services = self.services.clone();
        cx.background_executor().spawn(async move {
            for folder in folders {
                if let Err(error) = services.release_installation_destination(&folder) {
                    eprintln!("Pasta reservada: {error}");
                }
            }
        })
    }

    pub(super) fn release_location(&mut self, cx: &mut Context<Self>) {
        let folders = self.location.reset();
        self.release(folders, cx).detach();
    }

    pub(super) fn choose_default_folder(&mut self, window: &Window, cx: &mut Context<Self>) {
        let name = self.name(cx);
        let reserved = self.location.place() == Some(Place::Default)
            && self.location.directory(&name).is_some();
        if reserved {
            return;
        }
        self.error = None;
        let revision = self.location.begin_default();
        let folder = name.clone();
        self.run(
            window,
            cx,
            move |services, home| services.reserve_game_folder(home, &folder),
            move |assistant, reserved, _, cx| match reserved {
                Ok(path) => {
                    let released = assistant.location.finish_default(revision, &name, path);
                    assistant.release(released, cx).detach();
                    assistant.show_directory(cx);
                }
                Err(error) => assistant.error = Some(error),
            },
        );
    }

    fn show_directory(&self, cx: &mut Context<Self>) {
        if let Some(directory) = self.location.directory(&self.name(cx)) {
            self.directory
                .update(cx, |input, cx| input.set_content(directory, cx));
        }
    }

    /// Typing another folder is a choice like the one of the system picker.
    pub(super) fn directory_edited(&mut self, input: Entity<TextInput>, cx: &mut Context<Self>) {
        let typed = input.read(cx).content.to_string();
        let current = self.location.directory(&self.name(cx));
        if self.step == Step::Location && current.is_some_and(|current| current != typed) {
            let released = self.location.choose(typed);
            self.release(released, cx).detach();
        }
        cx.notify();
    }

    pub(super) fn choose_folder(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.error = None;
        // Mounted disks live in /mnt; every other folder stays reachable from there.
        let picked = cx.prompt_for_paths_in(
            PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                title: Some(self.text("where_should_it_be_installed").into()),
                accept_label: None,
                file_filter: None,
            },
            "/mnt".into(),
        );
        self.receive_path(picked, window, cx, |assistant, folder, _, cx| {
            let released = assistant
                .location
                .choose(folder.to_string_lossy().into_owned());
            assistant.release(released, cx).detach();
            assistant.show_directory(cx);
        });
    }

    pub(super) fn choose_file(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.error = None;
        let (title, extensions): (_, &[&str]) = if self.mode == Some(Mode::Add) {
            ("select_executable", &["exe"])
        } else {
            ("select_installer", &["exe", "msi"])
        };
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            title: Some(self.text(title).into()),
            accept_label: None,
            file_filter: Some(file_filter::windows(&self.preferences.language, extensions)),
        });
        self.receive_path(picked, window, cx, |assistant, file, window, cx| {
            assistant.run(
                window,
                cx,
                move |_, _| validate_file(&file.to_string_lossy()),
                |assistant, file, _, cx| match file {
                    Ok(file) => {
                        assistant.file = file.to_string_lossy().into_owned();
                        assistant.load_icon(cx);
                    }
                    Err(error) => assistant.error = Some(error),
                },
            );
        });
    }

    fn receive_path(
        &self,
        picked: impl Future<
            Output = Result<anyhow::Result<Option<Vec<PathBuf>>>, impl std::fmt::Display + 'static>,
        > + 'static,
        window: &Window,
        cx: &mut Context<Self>,
        receive: impl FnOnce(&mut Self, PathBuf, &mut Window, &mut Context<Self>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let picked = match picked.await {
                Ok(Ok(paths)) => Ok(paths.and_then(|paths| paths.into_iter().next())),
                Ok(Err(error)) => Err(error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let _ = this.update_in(cx, |assistant, window, cx| {
                match picked {
                    Ok(Some(path)) => receive(assistant, path, window, cx),
                    Ok(None) => {}
                    Err(error) => assistant.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
