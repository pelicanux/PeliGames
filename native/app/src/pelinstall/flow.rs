//! Changes of step, choices of files and folders, and what runs in the background.
use super::{Assistant, Mode, Step, dialogs::Dialog, location::Release, start::copy_name};
use crate::widgets::file_filter;
use gpui::*;
use peligames_desktop::{
    DesktopServices,
    pelinstall::{Cover, CoverSearch, Outcome, Program, RepairRequest, Request, validate_file},
    startup,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Everything an operation needs, taken from the window before it starts.
struct Operation {
    mode: Mode,
    /// Entry being repaired.
    entry: Option<String>,
    name: String,
    directory: String,
    file: String,
    proton: String,
    cover: CoverQuery,
    covers: Arc<CoverSearch>,
    cancel: Arc<AtomicBool>,
    create_shortcut: bool,
    update_shortcuts: bool,
    remove_shortcuts: bool,
}

enum CoverQuery {
    /// The entry already has the cover of this name.
    Saved(String),
    Search(String),
}

/// The game is in the library. Failures after that are shown together with the result.
#[derive(Default)]
struct Finished {
    outcome: Outcome,
    created: Option<PathBuf>,
    updated: usize,
    removed: usize,
    failure: Option<String>,
}

impl Operation {
    fn perform(self, services: &DesktopServices, home: &Path) -> Result<Finished, String> {
        let cover = match &self.cover {
            CoverQuery::Saved(cover) => Some(Cover::Saved(cover.clone())),
            CoverQuery::Search(name) => self.covers.find(services, name),
        };
        let request = |cover| Request {
            name: self.name.clone(),
            directory: self.directory.clone().into(),
            file: self.file.clone(),
            proton: self.proton.clone(),
            cover,
        };
        let outcome = match self.mode {
            Mode::Install => services.install_program(home, request(cover), &self.cancel)?,
            Mode::Add => services.add_program(home, request(cover))?,
            Mode::Repair => services.repair_program(
                home,
                RepairRequest {
                    path: self.entry.clone().unwrap_or_default(),
                    name: self.name.clone(),
                    proton: self.proton.clone(),
                    prefix: self.directory.clone(),
                    executable: self.file.clone(),
                },
                cover,
                &self.cancel,
            )?,
        };
        let mut finished = Finished {
            outcome,
            ..Finished::default()
        };
        if let Err(error) = self.update_shortcuts(services, home, &mut finished) {
            finished.failure = Some(error);
        }
        Ok(finished)
    }

    fn update_shortcuts(
        &self,
        services: &DesktopServices,
        home: &Path,
        finished: &mut Finished,
    ) -> Result<(), String> {
        let programs = &finished.outcome.programs;
        // An installation still waits for the choice of executable.
        let [program] = programs.as_slice() else {
            return Ok(());
        };
        if self.mode == Mode::Install {
            return Ok(());
        }
        if self.remove_shortcuts {
            finished.removed = services.remove_program_shortcuts(home, &program.id)?;
        } else if self.update_shortcuts {
            finished.updated = services.update_program_shortcuts(home, &program.id)?;
        }
        if self.create_shortcut {
            finished.created = Some(services.create_desktop_shortcut(&program.id, None)?);
        }
        Ok(())
    }
}

impl Assistant {
    pub(super) fn enter(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        self.error = None;
        self.selector.open = None;
        self.scrolls[super::List::Body as usize]
            .scroll
            .set_offset(point(px(0.), px(0.)));
        match step {
            Step::Name => window.focus(&self.name.read(cx).focus_handle(cx)),
            Step::Proton => self.scan_protons(window, cx),
            Step::Review => {
                if self.mode == Some(Mode::Repair) {
                    self.shortcuts.clear_choices();
                    self.refresh_shortcuts(window, cx);
                }
                self.search_cover(cx);
            }
            _ => {}
        }
        if step != Step::Name {
            window.focus(&self.focus);
        }
        self.load_icon(cx);
        cx.notify();
    }

    fn cover_query(&self, cx: &App) -> CoverQuery {
        let name = self.name(cx);
        match self.target().map(|target| &target.program) {
            Some(program) if name == program.name || name == copy_name(&program.name) => {
                match &program.cover {
                    Some(cover) => CoverQuery::Saved(cover.clone()),
                    None => CoverQuery::Search(program.name.clone()),
                }
            }
            _ => CoverQuery::Search(name),
        }
    }

    /// Looks for the cover while the choices are reviewed, once the name stops changing.
    pub(super) fn search_cover(&mut self, cx: &mut Context<Self>) {
        let CoverQuery::Search(name) = self.cover_query(cx) else {
            return;
        };
        let searched = self.cover_search.as_ref().map(|(name, _)| name);
        if self.step != Step::Review || name.is_empty() || searched == Some(&name) {
            return;
        }
        let (services, covers) = (self.services.clone(), self.covers.clone());
        let query = name.clone();
        let task = cx.spawn(async move |_, cx| {
            let executor = cx.background_executor().clone();
            executor.timer(Duration::from_millis(600)).await;
            executor
                .spawn(async move {
                    covers.find(&services, &query);
                })
                .await;
        });
        self.cover_search = Some((name, task));
    }

    fn release(&self, folders: Release, cx: &App) -> Task<()> {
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
        let reserved = self.location.place() == Some(super::location::Place::Default)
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
    pub(super) fn directory_edited(
        &mut self,
        input: Entity<crate::widgets::input::TextInput>,
        cx: &mut Context<Self>,
    ) {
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

    /// Confirms what could have changed since the review, then starts.
    pub(super) fn install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_finish(cx) {
            return;
        }
        self.busy = true;
        self.error = None;
        if self.mode == Some(Mode::Repair) {
            let id = self.target().map(|target| target.program.id.clone());
            self.run(
                window,
                cx,
                move |services, home| {
                    services.program_shortcuts(home, id.as_deref().unwrap_or_default())
                },
                |assistant, found, window, cx| match found {
                    Ok(found)
                        if found.is_empty() != assistant.shortcuts.existing.is_empty() =>
                    {
                        assistant.busy = false;
                        assistant.shortcuts.replace(found);
                        assistant.error = Some(
                            "Os atalhos foram alterados. Confira a opção de atalho antes de reparar."
                                .into(),
                        );
                    }
                    Ok(_) => assistant.start(window, cx),
                    Err(error) => {
                        assistant.busy = false;
                        assistant.error = Some(error);
                    }
                },
            );
        } else {
            let directory = PathBuf::from(self.destination(cx));
            self.run(
                window,
                cx,
                move |services, _| services.removed_destination(&directory),
                |assistant, removed, window, cx| match removed {
                    Ok(None) => assistant.start(window, cx),
                    Ok(Some(removed)) => assistant.ask_reuse(removed, window, cx),
                    Err(error) => {
                        assistant.busy = false;
                        assistant.error = Some(error);
                    }
                },
            );
        }
        cx.notify();
    }

    pub(super) fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mode) = self.mode else { return };
        let target = self.target().map(|target| &target.program);
        // Without a new Proton a repair only changes the entry.
        let runs = match mode {
            Mode::Install => true,
            Mode::Add => false,
            Mode::Repair => target.is_some_and(|target| target.proton != self.proton.value),
        };
        let operation = Operation {
            mode,
            entry: target.map(|target| target.id.clone()),
            name: self.name(cx),
            directory: self.destination(cx),
            file: self.file.clone(),
            proton: self.proton.value.clone(),
            cover: self.cover_query(cx),
            covers: self.covers.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            create_shortcut: self.shortcuts.create,
            update_shortcuts: self.shortcuts.update,
            remove_shortcuts: self.shortcuts.remove,
        };
        self.cancel = operation.cancel.clone();
        self.busy = true;
        if runs {
            self.enter(Step::Running, window, cx);
        }
        self.run(
            window,
            cx,
            move |services, home| operation.perform(services, home),
            Self::finish,
        );
    }

    fn finish(
        &mut self,
        result: Result<Finished, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.busy = false;
        self.cancelling = false;
        self.dialogs.dismiss_cancel();
        match result {
            Ok(finished) => {
                let Finished { outcome, .. } = finished;
                let error = finished.failure.or_else(|| outcome.warning.clone());
                let missing = outcome.programs.is_empty().then(|| {
                    "Nenhum executável foi encontrado. Abra o PeliGames para verificar a instalação e adicionar o executável."
                        .to_owned()
                });
                self.enter(Step::Done, window, cx);
                self.error = error.or(missing);
                self.choosing = self.mode == Some(Mode::Install) && !outcome.programs.is_empty();
                self.show_programs(outcome.programs.clone());
                if self.choosing {
                    self.chosen = None;
                }
                self.shortcuts.created = finished.created;
                self.shortcuts.updated = finished.updated;
                self.shortcuts.removed = finished.removed;
                self.outcome = Some(outcome);
            }
            Err(error) => {
                self.enter(Step::Review, window, cx);
                self.error = Some(error);
            }
        }
        if std::mem::take(&mut self.close_after_cancel) {
            self.close(window, cx);
        }
    }

    fn show_programs(&mut self, programs: Vec<Program>) {
        self.chosen = programs.first().map(|program| program.id.clone());
        self.programs = programs;
    }

    /// Ends the installer and every process it left in the prefix.
    pub(super) fn cancel(&mut self, close: bool, cx: &mut Context<Self>) {
        self.cancel.store(true, Ordering::Release);
        self.cancelling = true;
        self.close_after_cancel = close;
        self.error = None;
        cx.notify();
    }

    /// Keeps only the chosen executable in the library.
    pub(super) fn confirm_program(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(id) = self.chosen.clone().filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        self.error = None;
        let shortcut = self.shortcuts.create && self.shortcuts.created.is_none();
        self.run(
            window,
            cx,
            move |services, _| {
                services.choose_executable(&id)?;
                let chosen = services.installed_programs()?;
                let created =
                    shortcut.then(|| services.create_desktop_shortcut(&id, None)).transpose();
                Ok::<_, String>((id, chosen, created))
            },
            |assistant, result, _, _| {
                assistant.busy = false;
                match result {
                    Ok((id, mut programs, created)) => {
                        programs.retain(|program| program.id == id);
                        assistant.show_programs(programs);
                        assistant.choosing = false;
                        assistant.receive_shortcut(created);
                    }
                    Err(error) => assistant.error = Some(error),
                }
            },
        );
        cx.notify();
    }

    fn receive_shortcut(&mut self, created: Result<Option<PathBuf>, String>) {
        match created {
            Ok(Some(path)) => self.shortcuts.created = Some(path),
            Ok(None) => {}
            Err(error) => self.error = Some(error),
        }
    }

    pub(super) fn create_shortcut(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(id) = self.chosen.clone().filter(|_| !self.busy) else {
            return;
        };
        self.busy = true;
        self.error = None;
        self.run(
            window,
            cx,
            move |services, _| services.create_desktop_shortcut(&id, None).map(Some),
            |assistant, created, _, _| {
                assistant.busy = false;
                assistant.receive_shortcut(created);
            },
        );
        cx.notify();
    }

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
