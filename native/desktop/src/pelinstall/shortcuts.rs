//! Desktop shortcuts of one library entry, across every folder that may hold them.
use super::*;
use crate::uninstall::shortcut_directories;
use peligames_core::desktop_shortcuts;
use std::collections::BTreeSet;

impl DesktopServices {
    pub fn program_shortcuts(&self, home: &Path, id: &str) -> Result<Vec<PathBuf>, String> {
        desktop_shortcuts::find_at(&shortcut_directories(home), id)
    }

    /// Points the shortcuts of an entry to its current name, executable and launcher.
    pub fn update_program_shortcuts(&self, home: &Path, id: &str) -> Result<usize, String> {
        let launcher = crate::launch_request::shortcut_launcher()?;
        self.point_shortcuts(home, &self.registered_program(id)?, &launcher)
    }

    /// Points the shortcuts of every entry to a launcher that changed place, including those of
    /// games whose disk is not mounted now. Failures only go to the launcher log.
    pub(crate) fn redirect_program_shortcuts(&self, home: &Path, launcher: &Path) {
        let records = match self.installation_records() {
            Ok(records) => records,
            Err(error) => return self.log_launcher("ERROR", &format!("Atalhos: {error}")),
        };
        for program in records.into_iter().flat_map(|record| record.entries).map(Program::from) {
            if let Err(error) = self.point_shortcuts(home, &program, launcher) {
                self.log_launcher("ERROR", &format!("Atalhos de {}: {error}", program.id));
            }
        }
    }

    fn point_shortcuts(
        &self,
        home: &Path,
        program: &Program,
        launcher: &Path,
    ) -> Result<usize, String> {
        let icon = self.shortcut_icon(Path::new(&program.executable));
        desktop_shortcuts::update_at(
            &shortcut_directories(home),
            &program.id,
            &program.name,
            launcher,
            &icon,
        )
    }

    /// Keeps the shortcuts with the name of the game. The settings are already saved, so a
    /// shortcut that cannot be written only goes to the launcher log.
    pub fn rename_program_shortcuts(&self, home: &Path, id: &str) {
        if let Err(error) = self.update_program_shortcuts(home, id) {
            self.log_launcher("ERROR", &format!("Atalhos de {id}: {error}"));
        }
    }

    pub fn remove_program_shortcuts(&self, home: &Path, id: &str) -> Result<usize, String> {
        self.registered_program(id)?;
        desktop_shortcuts::remove_at(
            &shortcut_directories(home),
            &BTreeSet::from([id.to_owned()]),
        )
        .map(|removed| removed.count)
    }

    pub(super) fn registered_program(&self, id: &str) -> Result<Program, String> {
        self.installed_programs()?
            .into_iter()
            .find(|program| program.id == id)
            .ok_or_else(|| "Jogo não registrado na biblioteca.".into())
    }
}
