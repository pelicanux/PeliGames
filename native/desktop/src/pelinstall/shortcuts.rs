//! Desktop shortcuts of one library entry, across every folder that may hold them.
use super::*;
use crate::uninstall::shortcut_directories;
use peligames_core::desktop_shortcuts;
use std::collections::BTreeSet;

/// Where the person wants to find the game outside of the launcher.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShortcutPlaces {
    /// The menu of applications of the system.
    pub menu: bool,
    pub desktop: bool,
}

impl ShortcutPlaces {
    /// Only the real home follows the folders of the session, as in `shortcut_directories`.
    pub(crate) fn folders(self, home: &Path) -> Vec<PathBuf> {
        let own = dirs::home_dir().as_deref() == Some(home);
        let folder = |wanted: bool, session: Option<PathBuf>, usual: &str| {
            wanted.then(|| session.filter(|_| own).unwrap_or_else(|| home.join(usual)))
        };
        let applications = dirs::data_local_dir().map(|data| data.join("applications"));
        [
            folder(self.menu, applications, ".local/share/applications"),
            folder(self.desktop, dirs::desktop_dir(), "Desktop"),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl DesktopServices {
    pub fn create_program_shortcuts(
        &self,
        home: &Path,
        id: &str,
        places: ShortcutPlaces,
    ) -> Result<(), String> {
        for folder in places.folders(home) {
            self.create_desktop_shortcut(id, Some(&folder))?;
        }
        Ok(())
    }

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
