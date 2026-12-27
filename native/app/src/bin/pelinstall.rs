//! Pelinstall: the "Open with" entry for Windows installers. It carries no launcher code of
//! its own; it starts the PeliGames binary beside it in the installer module
//! (`peligames --install [FILE]`), which opens only the installation assistant.
use std::{
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, ExitCode},
};

/// Names of the PeliGames binary: the packaged ones and the development build.
const LAUNCHERS: [&str; 3] = ["peligames", "PeliGames", "peligames-native"];

/// The PeliGames binary in the same folder as this one.
fn launcher() -> Result<PathBuf, String> {
    let current = std::env::current_exe().map_err(|e| format!("Pelinstall: {e}"))?;
    let current = current.canonicalize().unwrap_or(current);
    let folder = current
        .parent()
        .ok_or("Pelinstall: pasta do programa indisponível.")?;
    LAUNCHERS
        .iter()
        .map(|name| folder.join(name))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            format!(
                "Pelinstall: o PeliGames não foi encontrado em {}.",
                folder.display()
            )
        })
}

/// No argument asks for a file, one file opens the assistant for it; options pass unchanged.
fn arguments(args: Vec<String>) -> Vec<String> {
    match args.as_slice() {
        [] => vec!["--install".into()],
        [file] if !file.starts_with('-') => vec!["--install".into(), file.clone()],
        _ => args,
    }
}

fn main() -> ExitCode {
    let error = match launcher() {
        // Replaces this process: the assistant keeps this PID and environment.
        Ok(launcher) => {
            let error = Command::new(launcher)
                .args(arguments(std::env::args().skip(1).collect()))
                .exec();
            format!("Pelinstall: {error}")
        }
        Err(error) => error,
    };
    eprintln!("{error}");
    ExitCode::FAILURE
}

#[cfg(test)]
mod tests {
    use super::arguments;

    #[test]
    fn files_open_the_assistant_and_flags_pass_through() {
        let owned =
            |items: &[&str]| -> Vec<String> { items.iter().map(|item| item.to_string()).collect() };
        assert_eq!(arguments(vec![]), owned(&["--install"]));
        assert_eq!(
            arguments(owned(&["/jogos/setup.exe"])),
            owned(&["--install", "/jogos/setup.exe"])
        );
        assert_eq!(
            arguments(owned(&["--launch-game", "/x"])),
            owned(&["--launch-game", "/x"])
        );
    }
}
