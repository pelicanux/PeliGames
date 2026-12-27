//! Resolve registered game prefixes for the Winetricks catalog and operations.
use crate::{DesktopServices, library::LibraryGame};
use peligames_core::{installation_validation, paths, umu_manager, wine_tools};
use std::path::{Path, PathBuf};

pub use wine_tools::{Action, Package, Progress, cancel};

impl DesktopServices {
    pub fn run_details_winetricks(
        &self,
        home: &Path,
        game: &LibraryGame,
        action: Action,
        operation: String,
        progress: Progress,
    ) -> Result<Vec<Package>, String> {
        let (prefix, proton) = if game.external_id.is_some() {
            crate::external_settings::resolve_external_wine_prefix(self, home, game)?
        } else {
            self.registered_wine_prefix(game.id())?
        };
        let logs = if matches!(&action, Action::Catalog) {
            PathBuf::new()
        } else if game.external_id.is_some() {
            peligames_core::game_logs::prepare_root_at(
                &paths::layout::join(self.root(), "game-logs"),
                game.id(),
                &game.info.name,
                Path::new(game.executable.as_deref().unwrap_or(game.id())),
                &prefix,
            )?
            .join("winetricks")
        } else {
            peligames_core::installation_layout::destination_of(&prefix)
                .ok_or("Diretório do jogo inválido.")?
                .join("logs")
        };
        let selected = proton.to_string_lossy().into_owned();
        let runtime = crate::proton::runtime()?;
        let paths = self.execution_paths(home);
        runtime.block_on(wine_tools::execute(
            wine_tools::Target {
                prefix,
                proton,
                logs,
                catalog_cache: paths::layout::join(self.root(), "tools/winetricks-catalog.txt"),
            },
            action,
            operation,
            progress,
            move || {
                installation_validation::runner_backend_with(&selected, || {
                    umu_manager::resolve(&paths.umu_runners, &paths.home, &|| false)
                })
            },
        ))
    }
}
