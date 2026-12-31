//! Thin desktop facade for launching and monitoring PeliGames and external launcher sessions.
use crate::{DesktopServices, library::LibraryGame};
pub use peligames_core::execution::{BUSY, ExecutionPaths, ExecutionStatus};
use peligames_core::external_launchers::{BATTLE_NET, LaunchTarget, build_launch_command, check_launcher_closed};
use std::{path::Path, sync::atomic::Ordering, time::Duration};

impl DesktopServices {
    pub fn set_direct_log_capture(&self, direct: bool) {
        self.direct_log_capture.store(direct, Ordering::Release);
    }

    pub fn execution_paths(&self, home: &Path) -> ExecutionPaths {
        let mut paths = ExecutionPaths::at(self.root(), home);
        paths.direct_log_capture = self.direct_log_capture.load(Ordering::Acquire);
        paths
    }

    pub fn execution_statuses(&self, home: &Path) -> Result<Vec<ExecutionStatus>, String> {
        self.executions.statuses(&self.execution_paths(home))
    }

    pub fn execution_active(&self, home: &Path) -> bool {
        self.executions.active(&self.execution_paths(home))
    }

    pub fn start_game(
        &self,
        home: &Path,
        game: &LibraryGame,
    ) -> Result<Option<ExecutionStatus>, String> {
        self.log_launcher(
            "INFO",
            &format!(
                "Abrindo jogo: nome={}, launcher={}, caminho={}",
                game.info.name,
                game.info.launcher,
                game.id()
            ),
        );
        self.log_unreadable_scripts(home, game);
        let paths = self.execution_paths(home);
        let result = (|| -> Result<Option<ExecutionStatus>, String> {
            match game.info.launcher.as_str() {
                "PeliGames" => self
                    .executions
                    .start_peligames_program(&paths, game.id(), None, &[])
                    .map(Some),
                "Steam" => {
                    let app_id = game
                        .info
                        .app_id
                        .as_deref()
                        .filter(|id| !id.is_empty())
                        .ok_or("Steam AppID indisponível.")?;
                    self.executions.start_steam_request(&paths, game.id(), app_id, || {
                        if app_id == "892970" && game.platform.as_deref() == Some("native")
                            && self.start_nexus_valheim_profile(game)?
                        {
                            return Ok(None);
                        }
                        if game.external_id.is_some() {
                            peligames_core::external_settings::steam_setup::prepare_launch(
                                self.root(),
                                &home.join(".config/PeliGames"),
                                home,
                                &self.pelirun_root()?,
                                &crate::external_settings::target(game)?,
                            )?;
                        }
                        peligames_core::execution::open_steam(app_id).map(Some)
                    }).map(Some)
                }
                "Heroic" | "Lutris" | "Faugus" | "Bottles" | "Epic Games" | BATTLE_NET => {
                    let target = LaunchTarget {
                        name: &game.info.name,
                        path: game.id(),
                        directory: game.directory.as_deref(),
                        launcher: &game.info.launcher,
                        app_id: game.info.app_id.as_deref(),
                        native_linux: game.platform.as_deref() == Some("native"),
                        prefix: game.prefix.as_deref(),
                        proton: game.proton.as_deref(),
                        external_id: game.external_id.as_deref(),
                        external_store: game.external_store.as_deref(),
                        flatpak: game.flatpak,
                    };
                    let host_config = home.join(".config/PeliGames");
                    check_launcher_closed(self.root(), &host_config, &paths.mangohud, &target)?;
                    let mut command = build_launch_command(
                        home,
                        self.root(),
                        &host_config,
                        &paths.umu_runners,
                        &target,
                    )?;
                    let launcher = &game.info.launcher;
                    let mut open = move || {
                        command.spawn().map_err(|_| {
                            format!(
                                "Não foi possível abrir {launcher}. Verifique se está instalado e se os wrappers estão disponíveis."
                            )
                        })
                    };
                    if Path::new(game.id()).is_dir() {
                        return self
                            .executions
                            .start_external_with(&paths, game.id(), launcher, open)
                            .map(Some);
                    }

                    // The original launcher only monitors external games with a known install path.
                    let mut child = open()?;
                    for _ in 0..5 {
                        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                            return if status.success() {
                                Ok(None)
                            } else {
                                Err(format!(
                                    "{launcher} recusou a execução. Confira o jogo no launcher de origem."
                                ))
                            };
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    std::thread::spawn(move || {
                        let _ = child.wait();
                    });
                    Ok(None)
                }
                other => Err(format!("A execução direta para {other} não é suportada.")),
            }
        })();
        match &result {
            Ok(Some(status)) if status.state == "cancelled" => self.log_launcher(
                "INFO",
                &format!("Abertura cancelada: {}", game.info.name),
            ),
            Ok(Some(status)) => self.log_launcher(
                "INFO",
                &format!("Jogo iniciado: {} (log={})", game.info.name, status.log),
            ),
            Ok(None) => {
                self.log_launcher("INFO", &format!("Jogo iniciado: {}", game.info.name));
            }
            Err(error) => self.log_launcher(
                "ERROR",
                &format!("Falha ao iniciar {}: {error}", game.info.name),
            ),
        }
        result
    }

    fn start_nexus_valheim_profile(&self, game: &LibraryGame) -> Result<bool, String> {
        let Some(directory) = game.directory.as_deref() else {
            return Ok(false);
        };
        let Some(session) = crate::proton::runtime()?.block_on(
            self.addon_manager.native_launch_session("nexus", "game", &"0.1.19".parse().expect("Nexus version")),
        )? else {
            return Ok(false);
        };
        let reply = self.native_addon_call(
            &session,
            "native.action",
            serde_json::json!({
                "context": {
                    "language": "pt-BR",
                    "directory": directory,
                    "native_game": true,
                    "launcher": "Steam",
                    "app_id": "892970"
                },
                "action": { "id": "launch.active-valheim-profile", "value": null },
            }),
        )?;
        reply["started"].as_bool().ok_or_else(|| "O add-on Nexus não confirmou o estado do perfil.".into())
    }

    pub fn stop_execution(&self, home: &Path, id: &str) -> Result<ExecutionStatus, String> {
        let result = self.executions.cancel(&self.execution_paths(home), id);
        self.log_result(&format!("Encerramento de execução ({id})"), &result);
        result
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::installation::InstallationRequest;
    use std::{
        fs,
        os::unix::fs::PermissionsExt,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
        time::{Duration, Instant},
    };

    static COUNTER: AtomicU64 = AtomicU64::new(1);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("{tag}-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn desktop_execution_runs_stops_and_refreshes_playtime() {
        let temp = TempDir::new("peligames-desktop-exec");
        let root = temp.0.join("cfg");
        let home = temp.0.join("home");
        let runner = temp.0.join("wine");
        let game_dir = temp.0.join("games/fixture");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(runner.join("bin")).unwrap();

        let wine_script = "#!/bin/sh\npython3 -c 'import os; os.execv(\"/bin/sleep\", [\"fixture.exe\", \"0.8\"])'\n";
        fs::write(runner.join("bin/wine"), wine_script).unwrap();
        fs::write(runner.join("bin/wineserver"), "#!/bin/sh\nexit 0\n").unwrap();
        fs::set_permissions(runner.join("bin/wine"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::set_permissions(
            runner.join("bin/wineserver"),
            fs::Permissions::from_mode(0o755),
        )
        .unwrap();

        let exe = temp.0.join("fixture.exe");
        fs::write(&exe, b"MZfixture").unwrap();

        let services = DesktopServices::open(root.clone()).unwrap();
        services.set_direct_log_capture(true);

        let games = services
            .add_existing_game(InstallationRequest {
                name: "Desktop Fixture".into(),
                directory: game_dir.to_string_lossy().into_owned(),
                executable: exe.to_string_lossy().into_owned(),
                proton: runner.to_string_lossy().into_owned(),
                cover_url: None,
            })
            .unwrap();
        let game = games.into_iter().next().unwrap();

        let initial = services.start_game(&home, &game).unwrap().unwrap();
        assert_eq!(initial.state, "starting");

        let deadline = Instant::now() + Duration::from_secs(6);
        let mut saw_running = false;
        let mut ended = false;
        while Instant::now() < deadline {
            let list = services.execution_statuses(&home).unwrap();
            if let Some(status) = list.iter().find(|s| s.id == initial.id) {
                if status.state == "running" {
                    saw_running = true;
                }
                if !status.active() {
                    ended = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        assert!(saw_running, "desktop launch should transition to running");
        assert!(ended, "desktop launch should settle to exited");

        let refreshed = services.library_activity(&home).unwrap();
        let found = refreshed.iter().find(|g| g.id() == game.id()).unwrap();
        assert!(found.last_played > 0);
    }
}
