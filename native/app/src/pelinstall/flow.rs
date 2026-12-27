//! Changes of step and what each one starts.
use super::{
    Assistant, Mode, Step,
    operation::{CoverQuery, Finished, Operation},
    start::copy_name,
};
use gpui::*;
use peligames_desktop::pelinstall::Program;
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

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
                let created = shortcut
                    .then(|| services.create_desktop_shortcut(&id, None))
                    .transpose();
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
}
