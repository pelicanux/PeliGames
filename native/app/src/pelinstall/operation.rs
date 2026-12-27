//! What runs in the background: the installation, addition or repair and its shortcuts.
use super::Mode;
use peligames_desktop::{
    DesktopServices,
    pelinstall::{Cover, CoverSearch, Outcome, RepairRequest, Request},
};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

/// Everything an operation needs, taken from the window before it starts.
pub(super) struct Operation {
    pub mode: Mode,
    /// Entry being repaired.
    pub entry: Option<String>,
    pub name: String,
    pub directory: String,
    pub file: String,
    pub proton: String,
    pub cover: CoverQuery,
    pub covers: Arc<CoverSearch>,
    pub cancel: Arc<AtomicBool>,
    pub create_shortcut: bool,
    pub update_shortcuts: bool,
    pub remove_shortcuts: bool,
}

pub(super) enum CoverQuery {
    /// The entry already has the cover of this name.
    Saved(String),
    Search(String),
}

/// The game is in the library. Failures after that are shown together with the result.
#[derive(Default)]
pub(super) struct Finished {
    pub outcome: Outcome,
    pub created: Option<PathBuf>,
    pub updated: usize,
    pub removed: usize,
    pub failure: Option<String>,
}

impl Operation {
    pub fn perform(self, services: &DesktopServices, home: &Path) -> Result<Finished, String> {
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
