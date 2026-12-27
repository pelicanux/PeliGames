//! PeliRun profiles of the library games. The rules live in `peligames_core::launch_profiles`.
use crate::{
    DesktopServices,
    external_settings::target,
    library::{LibraryGame, Sources},
};
use peligames_core::{
    external_settings::{self, steam},
    launch_profiles::{self, Export},
    paths,
};
use std::path::{Path, PathBuf};

fn is_user_folder(root: &Path) -> Result<bool, String> {
    Ok(root == paths::launcher_root()?)
}

/// Commands pasted in other launchers point at one folder of the user. Services opened over any
/// other launcher folder keep their own profiles and never touch those.
pub(crate) fn root_for(root: &Path) -> Result<PathBuf, String> {
    if is_user_folder(root)? {
        launch_profiles::default_root()
    } else {
        Ok(root.join("pelirun"))
    }
}

impl DesktopServices {
    pub(crate) fn pelirun_root(&self) -> Result<PathBuf, String> {
        root_for(self.root())
    }

    /// Exports the game's saved settings as a command for any launcher.
    pub fn export_pelirun_profile(
        &self,
        sources: &Sources,
        game: &LibraryGame,
    ) -> Result<Export, String> {
        let root = self.pelirun_root()?;
        let advanced = self.game_advanced_settings(sources, game)?;
        if game.external_id.is_none() {
            // The library id is not a path: profiles are keyed by the installation.
            let installation = self
                .game_metadata(sources, game)?
                .directory
                .ok_or("Diretório do jogo indisponível.")?;
            return launch_profiles::export_launch_profile_at(
                &root,
                None,
                &game.info.name,
                Path::new(&installation),
                &advanced,
            );
        }
        let external = target(game)?;
        let installation = Path::new(&external.path);
        if external.launcher == "Steam" {
            let saved = external_settings::load_from(
                self.root(),
                &sources.peligames_config,
                &external.external_id,
            )?
            .unwrap_or_default();
            let export = steam::prepare_at(&sources.home, &root, None, &external, &saved)?;
            if !external.flatpak {
                return Ok(export);
            }
            // Flatpak Steam keeps its own copy; other launchers use the user's folder.
            let export = launch_profiles::export_launch_profile_at(
                &root,
                None,
                &external.name,
                installation,
                &advanced,
            )?;
            if let Some(mods) = steam::mod_options(&sources.home, &root, &external)? {
                launch_profiles::set_mod_options_at(&root, installation, Some(&mods))?;
            }
            return Ok(export);
        }
        launch_profiles::export_launch_profile_at(
            &root,
            None,
            &external.name,
            installation,
            &advanced,
        )
    }

    /// Applies saved settings to the exported profile of a PeliGames game, when there is one.
    pub(crate) fn refresh_pelirun_profile(
        &self,
        entry: &peligames_core::game_settings::SettingsInstalledEntry,
    ) -> Result<(), String> {
        launch_profiles::refresh_at(
            &self.pelirun_root()?,
            Path::new(&entry.directory),
            &entry.name,
            &entry.advanced,
        )
    }

    /// Rebuilds every profile after a change that no single game owns.
    pub(crate) fn refresh_pelirun_profiles(&self) -> Result<(), String> {
        let profiles = launch_profiles::refresh_all_at(&self.pelirun_root()?);
        let steam = self.steam_home()?.map_or(Ok(()), |home| steam::refresh_all(&home));
        profiles.and(steam)
    }

    /// The Steam folders belong to the user's own launcher folder only.
    fn steam_home(&self) -> Result<Option<PathBuf>, String> {
        Ok(is_user_folder(self.root())?.then(dirs::home_dir).flatten())
    }

    fn update_pelirun_helper(&self) -> Result<(), String> {
        let helper = launch_profiles::update_helper_at(&self.pelirun_root()?, None);
        let steam = self.steam_home()?.map_or(Ok(()), |home| steam::update_helpers(&home));
        helper.and(steam)
    }

    /// Commands name components by path and version, so an update must reach saved profiles.
    pub(crate) fn update_pelirun_in_background(&self) {
        let host = self.clone();
        std::thread::spawn(move || {
            let result = host
                .update_pelirun_helper()
                .and_then(|()| host.refresh_pelirun_profiles());
            if result.is_err() {
                host.log_result("Atualização dos perfis PeliRun", &result);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{details_settings::EntrySettings, installation::InstallationRequest};
    use peligames_core::{
        game_reset::Section,
        launch_profiles::profile_io::universal,
        uninstall::UninstallOptions,
    };
    use std::fs;

    struct Fixture {
        base: tempfile::TempDir,
        host: DesktopServices,
        sources: Sources,
    }

    fn fixture() -> Fixture {
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().unwrap();
        let runner = base.path().join("runner");
        fs::create_dir_all(&runner).unwrap();
        fs::write(runner.join("proton"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(runner.join("proton"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::write(base.path().join("game.exe"), b"MZ\x90\0").unwrap();
        let host = DesktopServices::open(base.path().join("config")).unwrap();
        let text = |name: &str| base.path().join(name).to_string_lossy().into_owned();
        host.add_existing_game(InstallationRequest {
            name: "Fixture Game".into(),
            directory: text("games/fixture"),
            executable: text("game.exe"),
            proton: text("runner"),
            cover_url: None,
        })
        .unwrap();
        fs::create_dir_all(base.path().join("games/fixture")).unwrap();
        let sources = Sources {
            home: base.path().join("home"),
            peligames_config: base.path().join("config"),
        };
        Fixture { base, host, sources }
    }

    impl Fixture {
        fn game(&self) -> LibraryGame {
            self.host.library().unwrap().remove(0)
        }
        fn variable(&self, id: &str) -> Option<String> {
            let profiles = self.base.path().join("config/pelirun/profiles");
            let profile = universal(&profiles, id).unwrap().unwrap();
            profile.environment.get("FOO").cloned().flatten()
        }
        fn save(&self, options: &str) {
            let game = self.game();
            let meta = self.host.game_metadata(&self.sources, &game).unwrap();
            let mut advanced = self.host.game_advanced_settings(&self.sources, &game).unwrap();
            advanced.launch_options = Some(options.into());
            self.host
                .update_game_settings(EntrySettings {
                    path: game.id().into(),
                    name: game.info.name.clone(),
                    proton: meta.proton.unwrap(),
                    executable: meta.executable.unwrap(),
                    prefix: meta.prefix,
                    advanced: Some(advanced),
                })
                .unwrap();
        }
    }

    #[test]
    fn saving_and_resetting_a_game_update_its_exported_profile() {
        let fixture = fixture();
        // Without an exported profile, saving creates nothing.
        fixture.save("FOO=first %command%");
        assert!(!fixture.base.path().join("config/pelirun").exists());

        let export = fixture
            .host
            .export_pelirun_profile(&fixture.sources, &fixture.game())
            .unwrap();
        assert_eq!(export.id, "fixture-game");
        assert_eq!(fixture.variable("fixture-game").as_deref(), Some("first"));
        fixture.save("FOO=second %command%");
        assert_eq!(fixture.variable("fixture-game").as_deref(), Some("second"));

        let id = fixture.game().id().to_owned();
        fixture.host.reset_game_details(&id, Section::All).unwrap();
        assert_eq!(fixture.variable("fixture-game"), None);
    }

    #[test]
    fn uninstalling_with_settings_forgets_the_exported_profile() {
        let fixture = fixture();
        let game = fixture.game();
        fixture.host.export_pelirun_profile(&fixture.sources, &game).unwrap();
        let profile = fixture.base.path().join("config/pelirun/profiles/fixture-game.json");
        assert!(profile.is_file());
        fixture
            .host
            .uninstall_peligames_entry(
                &fixture.sources.home,
                game.id(),
                UninstallOptions { remove_prefix: true, remove_settings: true },
            )
            .unwrap();
        assert!(!profile.exists());
    }
}
