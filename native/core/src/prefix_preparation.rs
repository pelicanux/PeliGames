//! Creates or updates a Wine prefix with the chosen runner, as installing and repairing need.
use crate::{
    execution::ExecutionPaths,
    installation_validation::{native_wine, wine_environment},
    prefix_processes::{self, Ended},
    umu_manager,
};
use std::{
    fs::File,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

pub(crate) const CANCELLED: &str = "Instalação cancelada pelo usuário.";

pub(crate) fn check_cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Acquire) {
        Err(CANCELLED.into())
    } else {
        Ok(())
    }
}

pub(crate) fn initialized(prefix: &Path) -> bool {
    prefix.join("system.reg").is_file() && prefix.join("drive_c").is_dir()
}

/// The runner over `prefix`, still without a program: its own Wine, or UMU for a Proton.
pub(crate) fn runner_command(
    paths: &ExecutionPaths,
    proton: &Path,
    prefix: &Path,
    logs: &Path,
    cancel: &AtomicBool,
) -> Result<Command, String> {
    let wine = native_wine(proton);
    let mut command = match wine.as_deref() {
        Some(wine) => Command::new(wine),
        None => {
            let umu = umu_manager::resolve(&paths.umu_runners, &paths.home, &|| {
                cancel.load(Ordering::Acquire)
            });
            check_cancelled(cancel)?;
            Command::new(umu?)
        }
    };
    command
        .env("WINEPREFIX", prefix)
        .env("PROTONPATH", proton)
        .env("GAMEID", "umu-default")
        .env("STORE", "none")
        .env("PROTON_VERB", "waitforexitandrun")
        .env("PROTON_LOG", "0")
        .env("PROTON_LOG_DIR", logs)
        .env_remove("UMU_NO_PROTON")
        .env_remove("UMU_NO_RUNTIME")
        .stdin(Stdio::null());
    if wine.is_some() {
        wine_environment(&mut command, proton, prefix);
    }
    Ok(command)
}

/// Starts a new log that says what ran and receives everything the program prints.
pub(crate) fn log_to(
    command: &mut Command,
    log: &Path,
    name: &str,
    proton: &Path,
    prefix: &Path,
    program: &Path,
) -> Result<(), String> {
    let mut file = File::create(log).map_err(|e| e.to_string())?;
    writeln!(
        file,
        "PeliGames: {name}\nProton: {}\nPrefix: {}\nInstaller: {}",
        proton.display(),
        prefix.display(),
        program.display()
    )
    .map_err(|e| e.to_string())?;
    let errors = file.try_clone().map_err(|e| e.to_string())?;
    command.stdout(file).stderr(errors);
    Ok(())
}

/// Runs `wineboot -u`. Its end already means that the prefix is ready, so the Wine services
/// it leaves for a moment are not waited for.
pub(crate) fn update(
    paths: &ExecutionPaths,
    proton: &Path,
    prefix: &Path,
    log: &Path,
    name: &str,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let program = Path::new("wineboot.exe");
    let logs = log.parent().ok_or("Pasta de logs inválida.")?;
    let mut command = runner_command(paths, proton, prefix, logs, cancel)?;
    command.args(["wineboot", "-u"]).current_dir(prefix);
    log_to(&mut command, log, name, proton, prefix, program)?;
    match prefix_processes::run(command, prefix, program, false, cancel)? {
        Ended::Cancelled => Err(CANCELLED.into()),
        Ended::Exited(status) if status.success() => Ok(()),
        Ended::Exited(status) => Err(format!(
            "Proton encerrou com código {:?}. Log: {}",
            status.code(),
            log.display()
        )),
    }
}
