//! Steam setup actions for the desktop hosts.
use crate::{
    DesktopServices,
    external_settings::target,
    library::{LibraryGame, Sources},
};
pub use peligames_core::external_settings::steam_setup::Manual;
use peligames_core::{
    external_settings::{self, steam_setup},
    launch_profiles,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Configure,
    Verify,
    Revert,
    Restart,
}

impl DesktopServices {
    pub fn steam_setup_pending(
        &self,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<bool, String> {
        if game.info.launcher != "Steam" || game.external_id.is_none() {
            return Ok(false);
        }
        let game = target(game)?;
        let Some(saved) = external_settings::load_from(
            self.root(),
            &sources.peligames_config,
            &game.external_id,
        )?
        else {
            return Ok(false);
        };
        Ok(steam_setup::pending(
            &sources.home,
            &launch_profiles::default_root()?,
            &game,
            &saved,
        ))
    }

    pub fn steam_setup(
        &self,
        sources: &Sources,
        game: &LibraryGame,
        action: Action,
    ) -> Result<Option<Manual>, String> {
        if game.info.launcher != "Steam" {
            return Err("Este jogo não pertence à Steam.".into());
        }
        let game = target(game)?;
        let root = self.root();
        let reference = &sources.peligames_config;
        let home = &sources.home;
        let profiles = launch_profiles::default_root()?;
        match action {
            Action::Revert => steam_setup::revert(root, reference, home, &profiles, &game)?,
            Action::Restart => steam_setup::restart(root, reference, home, &profiles, &game)?,
            Action::Configure | Action::Verify => {
                let saved = external_settings::load_from(root, reference, &game.external_id)?
                    .ok_or("Perfil Steam indisponível.")?;
                if action == Action::Configure {
                    return steam_setup::manual(home, &profiles, &game, &saved).map(Some);
                }
                steam_setup::verify(home, &profiles, &game, &saved)?;
            }
        }
        Ok(None)
    }
}
