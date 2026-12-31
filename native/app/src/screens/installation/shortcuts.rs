//! The shortcuts asked for in the form, made when the game is already in the library.
use super::*;
use peligames_desktop::installation::ExecutableCandidate;
use std::path::PathBuf;

/// The game that the shortcuts open.
pub(in crate::screens) enum GameOf {
    Folder(PathBuf),
    Id(String),
}

/// The program that starts the game, among the ones of its folder.
pub(super) fn main_program(programs: &[ExecutableCandidate]) -> Option<String> {
    let main = programs.iter().find(|program| program.recommended).or(programs.first())?;
    Some(main.id.clone())
}

impl Shell {
    pub(in crate::screens) fn create_game_shortcuts(
        &mut self,
        game: GameOf,
        places: ShortcutPlaces,
        cx: &mut Context<Self>,
    ) {
        if places == ShortcutPlaces::default() {
            return;
        }
        let (service, home) = (self.services.clone(), self.isolated_home.clone());
        let work = cx.background_executor().spawn(async move {
            let id = match game {
                GameOf::Id(id) => Some(id),
                GameOf::Folder(folder) => main_program(&service.installation_executables(&folder)?),
            };
            id.map_or(Ok(()), |id| service.create_program_shortcuts(&home, &id, places))
        });
        cx.spawn(async move |shell, cx| {
            let done = work.await;
            let _ = shell.update(cx, |shell, cx| {
                let (kind, message) = match done {
                    Ok(()) => ("info", shell.step_text("shortcuts_created")),
                    Err(error) => ("error", error),
                };
                shell.push_notice(kind, None, message, None, cx);
            });
        })
        .detach();
    }
}
