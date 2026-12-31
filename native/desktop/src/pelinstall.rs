//! What the installation assistant asks from the library: matches of a Windows file, folders,
//! installing, adding and repairing. Its window keeps only the draft of these choices.
mod shortcuts;
pub use shortcuts::ShortcutPlaces;

use crate::{
    DesktopServices,
    installation::{DraftArtwork, Entry, GameProfile, LIBRARY, ProfileKind, Record, Settings, index},
};
use peligames_core::{
    executable_icon, installation_paths, installation_records as records,
    installation_registry as registry,
    installation_validation::{InstallationRequest, validate_executable},
    prefix_repair, removed_destination,
};
pub use peligames_core::{prefix_repair::RepairRequest, removed_destination::RemovedDestination};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, atomic::AtomicBool},
};

/// An executable of the library, as the assistant lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub executable: String,
    pub prefix: String,
    pub proton: String,
    pub cover: Option<String>,
    /// Where the installation mentions it, such as a Windows shortcut.
    pub source: Option<String>,
    pub recommended: bool,
}

impl From<Entry> for Program {
    fn from(entry: Entry) -> Self {
        Self {
            id: entry.path,
            name: entry.name,
            executable: entry.executable,
            prefix: entry.prefix,
            proton: entry.proton,
            cover: entry.cover_url,
            source: entry.discovery_source,
            recommended: entry.recommended,
        }
    }
}

/// A library entry that runs the given file, or that was installed from it.
#[derive(Clone, Debug)]
pub struct Match {
    pub program: Program,
    pub installer: Option<PathBuf>,
}

/// Cover for the game: one its library entry already has, or one found for the draft.
#[derive(Clone, Debug)]
pub enum Cover {
    Saved(String),
    Draft(Arc<DraftArtwork>, String),
}

/// Covers searched while the assistant is open, each name only once.
#[derive(Default)]
pub struct CoverSearch {
    found: Mutex<Search>,
}
#[derive(Default)]
struct Search {
    draft: Option<Arc<DraftArtwork>>,
    covers: HashMap<String, Option<String>>,
}

impl CoverSearch {
    /// Starts with answers already known, which are not searched again.
    pub fn known(covers: impl IntoIterator<Item = (String, Option<String>)>) -> Self {
        Self {
            found: Mutex::new(Search {
                draft: None,
                covers: covers.into_iter().collect(),
            }),
        }
    }

    /// Waits for a search already running. Without a result the game simply has no cover.
    pub fn find(&self, services: &DesktopServices, name: &str) -> Option<Cover> {
        let mut search = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let draft = match &search.draft {
            Some(draft) => draft.clone(),
            None => search
                .draft
                .insert(Arc::new(DraftArtwork::new().ok()?))
                .clone(),
        };
        let cover = search
            .covers
            .entry(name.trim().into())
            .or_insert_with(|| services.installation_cover(name, &draft).ok().flatten())
            .clone()?;
        Some(Cover::Draft(draft, cover))
    }
}

pub struct Request {
    pub name: String,
    pub directory: PathBuf,
    pub file: String,
    pub proton: String,
    pub cover: Option<Cover>,
}

/// What an operation that reached the library left there.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    pub prefix: String,
    pub log: Option<PathBuf>,
    pub programs: Vec<Program>,
    /// The files are in place, but something about the entry could not be saved.
    pub warning: Option<String>,
}

/// Resolves a file given by the user or by the command line, relative to the current folder.
pub fn validate_file(value: &str) -> Result<PathBuf, String> {
    let path = std::path::absolute(value).map_err(|e| e.to_string())?;
    validate_executable(&path.to_string_lossy())
}

/// Folder that the default location gives to a game with this name.
pub fn game_folder_name(name: &str) -> String {
    installation_paths::folder_name(name.trim())
}

/// The program's own icon, as PNG.
pub fn icon(executable: &Path) -> Option<Vec<u8>> {
    executable_icon::extract_png(executable).ok()
}

impl DesktopServices {
    pub(crate) fn installation_records(&self) -> Result<Vec<Record>, String> {
        let index = index(self.root());
        records::destinations(&index)?
            .iter()
            .filter_map(|directory| {
                registry::read::<Record>(&index, Path::new(directory)).transpose()
            })
            .collect()
    }

    /// Every registered program whose file still exists.
    pub fn installed_programs(&self) -> Result<Vec<Program>, String> {
        Ok(self
            .installation_records()?
            .into_iter()
            .flat_map(|record| record.entries)
            .filter(|entry| Path::new(&entry.executable).is_file())
            .map(Program::from)
            .collect())
    }

    pub fn installer_matches(&self, file: &Path) -> Result<Vec<Match>, String> {
        let selected = validate_executable(&file.to_string_lossy())?;
        let same = |path: &str| {
            Path::new(path)
                .canonicalize()
                .is_ok_and(|path| path == selected)
        };
        let mut matches = Vec::new();
        for record in self.installation_records()? {
            let installer = Path::new(&record.installer)
                .canonicalize()
                .ok()
                .filter(|path| path.is_file());
            let installed_from = installer.as_ref() == Some(&selected);
            matches.extend(
                record
                    .entries
                    .into_iter()
                    .filter(|entry| Path::new(&entry.executable).is_file())
                    .filter(|entry| installed_from || same(&entry.executable))
                    .map(|entry| Match {
                        program: entry.into(),
                        installer: installer.clone(),
                    }),
            );
        }
        Ok(matches)
    }

    /// Family of Protons chosen in the settings: `ge-proton` or `cachyos-proton`.
    pub fn preferred_proton_family(&self) -> Result<Option<String>, String> {
        Ok(peligames_core::config::read_launcher_config_at(self.root())?.preferred_proton_family)
    }

    /// The default folder of a game, not created yet. A folder whose game left the library is offered
    /// again, for `removed_destination` to explain.
    pub fn default_game_folder(&self, home: &Path, name: &str) -> Result<PathBuf, String> {
        let root = home.join(LIBRARY);
        let folder = game_folder_name(name);
        let reusable = self.removed_destination(&root.join(&folder))?.is_some();
        installation_paths::free_directory(&root, &folder, reusable)
    }

    pub fn removed_destination(
        &self,
        directory: &Path,
    ) -> Result<Option<RemovedDestination>, String> {
        removed_destination::inspect_at::<Settings, ProfileKind>(&index(self.root()), directory)
    }

    /// Deletes the folder shown by `removed_destination` and leaves it empty.
    pub fn recreate_destination(
        &self,
        home: &Path,
        removed: &RemovedDestination,
        executable: &Path,
    ) -> Result<(), String> {
        self.refuse_while_playing(
            home,
            "Feche o jogo e as ferramentas Wine antes de recriar o prefixo.",
        )?;
        removed_destination::recreate_at::<Settings, ProfileKind>(
            &index(self.root()),
            &removed.directory,
            &removed.token,
            executable,
        )
    }

    /// The assistant never works while a game started by the launcher is running.
    pub fn refuse_while_playing(&self, home: &Path, reason: &str) -> Result<(), String> {
        if self
            .execution_statuses(home)?
            .iter()
            .any(|status| status.active())
        {
            return Err(reason.into());
        }
        Ok(())
    }

    /// Runs the installer to its end and registers what it left in the prefix.
    pub fn install_program(
        &self,
        home: &Path,
        request: Request,
        cancel: &AtomicBool,
    ) -> Result<Outcome, String> {
        self.refuse_while_playing(home, "Encerre o jogo ou programa antes de instalar.")?;
        let (request, draft) = request.split();
        let name = request.name.clone();
        self.log_launcher("INFO", &format!("Instalação de {name}: iniciada"));
        let result = self.run_installer(home, request, cancel);
        self.log_operation(&format!("Instalação de {name}"), result.as_ref().err());
        let outcome = result?;
        if let Some(error) = outcome.library_error {
            return Ok(Outcome {
                prefix: outcome.prefix,
                log: Some(outcome.log_path),
                warning: Some(error),
                ..Outcome::default()
            });
        }
        let warning = draft.and_then(|(draft, cover)| {
            self.finish_installation_artwork(
                Path::new(&outcome.directory),
                &name,
                &draft,
                Some(&cover),
                None,
            )
            .err()
            .map(|error| format!("Instalação concluída, mas a capa não foi salva: {error}"))
        });
        Ok(Outcome {
            programs: self.programs_of(&outcome.prefix)?,
            prefix: outcome.prefix,
            log: Some(outcome.log_path),
            warning,
        })
    }

    /// Registers a program that is already installed, without running anything.
    pub fn add_program(&self, home: &Path, request: Request) -> Result<Outcome, String> {
        self.refuse_while_playing(home, "Encerre a execução antes de adicionar.")?;
        let (request, draft) = request.split();
        let name = request.name.clone();
        let mut entry: Entry =
            records::add_at::<Settings, GameProfile, ProfileKind>(&index(self.root()), request)?;
        let mut warning = None;
        if let Some((draft, cover)) = draft {
            match self.save_program_cover(&entry.path, &name, &draft, &cover) {
                Ok(cover) => entry.cover_url = Some(cover),
                Err(error) => {
                    warning = Some(format!(
                        "Jogo adicionado, mas a capa não foi salva: {error}"
                    ));
                }
            }
        }
        Ok(Outcome {
            prefix: entry.prefix.clone(),
            log: None,
            programs: vec![entry.into()],
            warning,
        })
    }

    pub fn repair_program(
        &self,
        home: &Path,
        request: RepairRequest,
        cover: Option<Cover>,
        cancel: &AtomicBool,
    ) -> Result<Outcome, String> {
        self.refuse_while_playing(home, "Encerre os programas antes de reparar.")?;
        let (id, name) = (request.path.clone(), request.name.clone());
        self.log_launcher("INFO", &format!("Reparo de {name}: iniciado"));
        let result = prefix_repair::repair_at(
            &index(self.root()),
            &self.execution_paths(home),
            request,
            cancel,
        );
        self.log_operation(&format!("Reparo de {name}"), result.as_ref().err());
        let repaired = result?;
        let saved = repaired.entry.and_then(|entry| {
            self.refresh_pelirun_profile(&entry)?;
            Ok(entry.prefix)
        });
        let (prefix, warning) = match saved {
            Ok(prefix) => {
                let failure = match cover {
                    Some(Cover::Draft(draft, cover)) => {
                        self.save_program_cover(&id, &name, &draft, &cover).err()
                    }
                    _ => None,
                };
                let warning = failure
                    .map(|error| format!("Reparação concluída, mas a capa não foi salva: {error}"));
                (prefix, warning)
            }
            Err(error) => {
                return Ok(Outcome {
                    log: repaired.log,
                    warning: Some(error),
                    ..Outcome::default()
                });
            }
        };
        let mut programs = self.programs_of(&prefix)?;
        programs.retain(|program| program.id == id);
        Ok(Outcome {
            prefix,
            log: repaired.log,
            programs,
            warning,
        })
    }

    fn programs_of(&self, prefix: &str) -> Result<Vec<Program>, String> {
        let mut programs = self.installed_programs()?;
        programs.retain(|program| program.prefix == prefix);
        Ok(programs)
    }

    fn log_operation(&self, operation: &str, error: Option<&String>) {
        match error {
            None => self.log_launcher("INFO", &format!("{operation}: concluída")),
            Some(error) => self.log_launcher("ERROR", &format!("{operation}: {error}")),
        }
    }
}

type DraftCover = (Arc<DraftArtwork>, String);

impl Request {
    /// A draft cover only enters the library after the registration it belongs to.
    fn split(self) -> (InstallationRequest, Option<DraftCover>) {
        let (cover_url, draft) = match self.cover {
            Some(Cover::Saved(cover)) => (Some(cover), None),
            Some(Cover::Draft(draft, cover)) => (None, Some((draft, cover))),
            None => (None, None),
        };
        let request = InstallationRequest {
            name: self.name,
            directory: self.directory.to_string_lossy().into_owned(),
            executable: self.file,
            proton: self.proton,
            cover_url,
        };
        (request, draft)
    }
}

#[cfg(test)]
mod tests;
