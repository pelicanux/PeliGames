//! Opening sequence: who owns the profile, what was requested and what keeps it from opening.
mod instance;
mod request;

pub(crate) use instance::start_updated;
pub use instance::{OpenRequests, restart};
pub use peligames_core::pelinstall::LaunchReport;
pub use request::OpenRequest;

use crate::{
    DesktopServices, launch_request, maintenance,
    maintenance::Recovery,
    profile::{self, DesktopProfile, OpenError},
};
use instance::LauncherInstance;
use peligames_core::{paths, pelinstall};
use request::Invocation;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};

pub enum Opening {
    /// The open launcher took the request, or a game session ended.
    Done,
    Launcher(Box<Launcher>),
    /// The installation assistant, which never takes the profile from an open launcher.
    Installer(Box<Installer>),
    Blocked(Blocked),
}

/// Everything the installation assistant needs.
pub struct Installer {
    pub home: PathBuf,
    pub services: DesktopServices,
    /// The file it was opened for, or why it cannot be used.
    pub file: Result<Option<PathBuf>, String>,
}

/// Everything the launcher window needs.
pub struct Launcher {
    pub profile: DesktopProfile,
    pub services: DesktopServices,
    pub requests: OpenRequests,
    pub notes: Notes,
}

/// What the launcher tells the user once it is open.
#[derive(Default)]
pub struct Notes {
    /// Failure of the shortcut this launcher was opened from.
    pub report: Option<LaunchReport>,
    /// A new profile kept after an interrupted reset still needs `confirm_new_profile`.
    pub confirm_profile: bool,
    /// Old copies of a finished reset that could not be removed.
    pub cleanup_error: Option<String>,
}

/// Shown instead of the launcher. Nothing else was loaded.
pub struct Blocked {
    pub reason: Reason,
    /// Present when this process owns the launcher: later launches bring this window forward.
    pub requests: Option<OpenRequests>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    Storage { root: PathBuf, error: String },
    Reset { root: PathBuf, error: String },
    Shortcut(LaunchReport),
    Unavailable(String),
}

fn blocked(reason: Reason, requests: Option<OpenRequests>) -> Opening {
    Opening::Blocked(Blocked { reason, requests })
}

pub fn open(args: &[String]) -> Opening {
    let invocation = instance::wait_for_restart_parent()
        .and_then(|carried| request::parse(args).map(|invocation| (invocation, carried)));
    match invocation {
        Ok((Invocation::Launcher(request), carried)) => open_launcher(request, carried),
        Ok((Invocation::Shortcut(id), _)) => open_shortcut(&id),
        Ok((Invocation::Installer(file), _)) => open_installer(file),
        Ok((Invocation::Monitor, _)) => {
            match open_services(false) {
                Ok((profile, services)) => launch_request::run_monitor(&services, &profile.home),
                Err(error) => launch_request::refuse_monitor(error.into()),
            }
            Opening::Done
        }
        Err(error) => blocked(Reason::Unavailable(error), None),
    }
}

fn open_services(owns_launcher: bool) -> Result<(DesktopProfile, DesktopServices), OpenError> {
    let profile = DesktopProfile::open(owns_launcher)?;
    install_panic_logger(&profile.config);
    let services =
        DesktopServices::open(profile.config.clone()).map_err(OpenError::Unavailable)?;
    services.log_startup();
    Ok((profile, services))
}

fn open_installer(file: Option<String>) -> Opening {
    match open_services(false) {
        Ok((profile, services)) => Opening::Installer(Box::new(Installer {
            home: profile.home,
            services,
            file: file.as_deref().map(crate::pelinstall::validate_file).transpose(),
        })),
        Err(OpenError::Storage(error)) => match paths::launcher_root() {
            Ok(root) => blocked(Reason::Storage { root, error }, None),
            Err(error) => blocked(Reason::Unavailable(error), None),
        },
        Err(OpenError::Unavailable(error)) => blocked(Reason::Unavailable(error), None),
    }
}

fn open_shortcut(id: &str) -> Opening {
    let (root, result) = match open_services(false) {
        Ok((profile, services)) => {
            let result = launch_request::run_shortcut(&services, &profile.home, id);
            (Some(profile.config), result)
        }
        Err(error) => {
            let report = LaunchReport {
                entry: id.into(),
                error: error.into(),
                log: None,
            };
            (None, Err(report))
        }
    };
    match result {
        Ok(()) => {
            if let Some(root) = root {
                pelinstall::clear_report(&root, id);
            }
            Opening::Done
        }
        Err(report) => {
            // Without a usable profile there is nowhere to keep the report; the window shows it.
            if let Some(root) = root {
                maintenance::append_launcher_log(
                    &root,
                    "ERROR",
                    &format!("Atalho {}: {}", report.entry, report.error),
                );
                if let Err(error) = pelinstall::save_report(&root, &report) {
                    eprintln!("Registro do atalho: {error}");
                }
            }
            blocked(Reason::Shortcut(report), None)
        }
    }
}

/// `carried` are requests that the launcher before a restart accepted and did not deliver.
fn open_launcher(request: OpenRequest, carried: Vec<OpenRequest>) -> Opening {
    // The first launch creates the folder that holds the ownership.
    let root = paths::launcher_root()
        .and_then(|root| profile::ensure_regular_directory(&root).map(|()| root));
    let root = match root {
        Ok(root) => root,
        Err(error) => return blocked(Reason::Unavailable(error), None),
    };
    match claim(&root, &request) {
        Ok(Some((owner, recovery))) => {
            // Only the opening made for the game explains why its shortcut failed.
            let report = match &request {
                OpenRequest::ShowGame(id) => pelinstall::report_for(&root, id),
                _ => None,
            };
            let requests = match owner.serve(std::iter::once(request).chain(carried)) {
                Ok(requests) => requests,
                Err(error) => return blocked(Reason::Unavailable(error), None),
            };
            match recovery {
                Ok(Recovery::Undecided(error)) => {
                    paths::pause_migrations(true);
                    blocked(Reason::Reset { root, error }, Some(requests))
                }
                // Not even the state of a reset could be read, so there is nothing to choose.
                Err(error) => blocked(Reason::Unavailable(error), Some(requests)),
                Ok(recovery) => {
                    let cleanup_error = match recovery {
                        Recovery::CleanupFailed(error) => Some(error),
                        _ => None,
                    };
                    let notes = Notes {
                        report,
                        cleanup_error,
                        ..Notes::default()
                    };
                    load(root, requests, notes)
                }
            }
        }
        // Another launcher took the profile between the two processes.
        Ok(None) => match carried
            .iter()
            .try_for_each(|request| instance::hand_over(&root, request))
        {
            Ok(()) => Opening::Done,
            Err(error) => blocked(could_not_open(error), None),
        },
        Err(error) => blocked(could_not_open(error), None),
    }
}

fn could_not_open(error: String) -> Reason {
    Reason::Unavailable(format!("Não foi possível abrir o launcher: {error}"))
}

type Claimed = (LauncherInstance, Result<Recovery, String>);

/// Only the owner advances an interrupted reset. Restoring swaps the folder that holds the lock,
/// so ownership is taken again over the restored one.
fn claim(root: &Path, request: &OpenRequest) -> Result<Option<Claimed>, String> {
    let Some(owner) = LauncherInstance::claim_at(root, request)? else {
        return Ok(None);
    };
    let recovery = maintenance::recover_pending(root);
    if recovery != Ok(Recovery::Restored) {
        return Ok(Some((owner, recovery)));
    }
    drop(owner);
    Ok(LauncherInstance::claim_at(root, request)?.map(|owner| (owner, recovery)))
}

fn load(root: PathBuf, requests: OpenRequests, notes: Notes) -> Opening {
    match open_services(true) {
        Ok((profile, services)) => {
            services.update_pelirun_in_background();
            services.refresh_menu_in_background();
            let updated = services.clone();
            std::thread::spawn(move || updated.finish_launcher_update());
            Opening::Launcher(Box::new(Launcher {
                profile,
                services,
                requests,
                notes,
            }))
        }
        Err(OpenError::Storage(error)) => {
            blocked(Reason::Storage { root, error }, Some(requests))
        }
        Err(OpenError::Unavailable(error)) => {
            blocked(Reason::Unavailable(error), Some(requests))
        }
    }
}

/// Organizes the files that kept the launcher closed. Success needs `restart`.
pub fn retry_storage() -> Result<(), String> {
    paths::organize(true)
}

/// Restores the files of an interrupted reset. Success needs `restart`.
pub fn restore_profile(root: &Path) -> Result<(), String> {
    maintenance::restore_previous(root)
}

/// Continues opening with the new profile instead of the one before the reset. A refusal
/// returns the requests, as the launcher still belongs to this process.
pub fn open_new_profile(
    root: PathBuf,
    requests: OpenRequests,
) -> Result<Opening, (String, OpenRequests)> {
    if let Err(error) = maintenance::keep_new_profile(&root) {
        return Err((error, requests));
    }
    let notes = Notes {
        confirm_profile: true,
        ..Notes::default()
    };
    Ok(load(root, requests, notes))
}

/// Opens the launcher on one game. An open launcher receives the request from the new process.
pub fn show_in_launcher(entry: &str) -> Result<(), String> {
    start_launcher(&["--show-game", entry], "Não foi possível abrir o PeliGames")
}

/// Opens the launcher, or brings the open one forward.
pub fn show_launcher() -> Result<(), String> {
    start_launcher(&["--launcher"], "Não foi possível abrir o PeliGames")
}

/// Starts a library entry as its desktop shortcut does, in a process that outlives this one.
pub fn launch_entry(entry: &str) -> Result<(), String> {
    start_launcher(&["--launch-game", entry], "Não foi possível iniciar")
}

fn start_launcher(args: &[&str], failure: &str) -> Result<(), String> {
    instance::launcher_command()?
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| format!("{failure}: {e}"))
}

fn install_panic_logger(config_dir: &Path) {
    let panic_root = config_dir.to_path_buf();
    let log_path = config_dir.join("logs/native-panic.log");
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        maintenance::append_launcher_log(
            &panic_root,
            "ERROR",
            &format!("Falha crítica (panic): {info}"),
        );
        if let Some(parent) = log_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let bt = std::backtrace::Backtrace::force_capture();
        let entry = format!("{info}\n{bt}\n---\n");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .and_then(|mut file| std::io::Write::write_all(&mut file, entry.as_bytes()));
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::maintenance::interruption_tests::interrupted_reset;

    #[test]
    fn a_profile_reached_through_a_link_is_not_mistaken_for_a_reset() {
        let home = tempfile::tempdir().unwrap();
        let real = home.path().join("dotfiles");
        std::fs::create_dir_all(real.join("PeliGames")).unwrap();
        std::os::unix::fs::symlink(&real, home.path().join(".config")).unwrap();
        let root = home.path().join(".config/PeliGames");
        let (_owner, recovery) = claim(&root, &OpenRequest::Focus).unwrap().unwrap();
        assert!(recovery.unwrap_err().contains("link"));
    }

    #[test]
    fn restoring_a_reset_keeps_the_ownership_of_the_restored_profile() {
        let (home, root, _) = interrupted_reset("claim-restored");
        let (owner, recovery) = claim(&root, &OpenRequest::Focus).unwrap().unwrap();
        assert_eq!(recovery, Ok(Recovery::Restored));
        assert!(root.join("keep.txt").exists());
        let mut requests = owner.serve([OpenRequest::Focus]).unwrap();
        let game = OpenRequest::ShowGame("/games/a.exe".into());
        assert!(claim(&root, &game).unwrap().is_none());
        assert!(requests.received());
        assert!(!requests.received());
        std::fs::remove_dir_all(home).unwrap();
    }
}
