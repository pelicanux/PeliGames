//! Removes an AppImage, installed or only opened, and what points at it. The launcher's data
//! and the games stay.
use super::{Layout, is_file, outside_appimage};
use crate::{
    desktop_shortcuts::exec_arg, maintenance::journal::validate_ancestors, pelinstall,
};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const SHORTCUT_LIMIT: u64 = 65536;

/// Waits for the launcher to close before removing it, then checks every path again: a leftover
/// is reported instead of being taken for success. The paths are arguments, never shell source.
const CLEANUP: &str = r#"
parent="$1"; shift
attempts=0
while kill -0 "$parent" 2>/dev/null; do
  attempts=$((attempts + 1))
  [ "$attempts" -lt 120 ] || exit 1
  sleep 1
done
for target do
  /bin/rm -rf -- "$target" || exit 1
done
for target do
  if [ -e "$target" ] || [ -L "$target" ]; then
    printf 'Remoção incompleta: %s\n' "$target" >&2
    exit 1
  fi
done
"#;

/// Everything a removal deletes, as shown to the person who confirms it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removal(Vec<PathBuf>);

impl Removal {
    /// What this launcher would remove. Packages of the system belong to their own manager.
    pub fn of_this_launcher(layout: &Layout) -> Result<Self, String> {
        if pelinstall::running_installed() {
            Self::installed(layout)
        } else if let Some(image) = pelinstall::running_appimage() {
            Self::loose(layout, &image)
        } else {
            Err("Esta instalação deve ser removida pelo gerenciador de pacotes do sistema.".into())
        }
    }

    pub(super) fn installed(layout: &Layout) -> Result<Self, String> {
        layout.check_profile()?;
        let (data, bin) = (system_folder(&layout.data)?, system_folder(&layout.bin)?);
        let real = Layout {
            data,
            bin,
            ..layout.clone()
        };
        let commands = [layout.command(), real.command()];
        let mut paths = vec![real.root(), real.icon()];
        paths.extend(shortcuts(&real, &commands)?);
        paths.extend(
            ["peligames", "pelinstall"]
                .map(|name| real.bin.join(name))
                .into_iter()
                .filter(|link| fs::read_link(link).is_ok_and(|target| commands.contains(&target))),
        );
        Self::checked(paths)
    }

    pub(super) fn loose(layout: &Layout, image: &Path) -> Result<Self, String> {
        let (Some(folder), Some(name)) = (image.parent(), image.file_name()) else {
            return Err("O AppImage atual não é um arquivo regular.".into());
        };
        let file = system_folder(folder)?.join(name);
        if !is_file(&file) {
            return Err("O AppImage atual não é um arquivo regular.".into());
        }
        let real = Layout {
            data: system_folder(&layout.data)?,
            ..layout.clone()
        };
        let mut paths = shortcuts(&real, &[image.to_owned(), file.clone()])?;
        paths.push(file);
        Self::checked(paths)
    }

    fn checked(mut paths: Vec<PathBuf>) -> Result<Self, String> {
        paths.retain(|path| fs::symlink_metadata(path).is_ok());
        for path in &paths {
            validate_ancestors(path)?;
        }
        paths.sort();
        paths.dedup();
        Ok(Self(paths))
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.0
    }

    /// Leaves a helper that removes everything as soon as the process `parent` ends. Failures go
    /// to `log`.
    pub fn start(&self, parent: u32, log: File) -> Result<(), String> {
        self.command(parent)
            .stderr(log)
            .spawn()
            .map(drop)
            .map_err(|error| format!("Não foi possível iniciar a limpeza: {error}"))
    }

    pub(super) fn command(&self, parent: u32) -> Command {
        let mut command = Command::new("/bin/sh");
        outside_appimage(&mut command);
        command
            .args(["-c", CLEANUP, "peligames-maintenance"])
            .arg(parent.to_string())
            .args(&self.0)
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        command
    }
}

/// Resolves a folder of the system once, so a home reached through a link is accepted. Links
/// below it are removed, never followed.
fn system_folder(folder: &Path) -> Result<PathBuf, String> {
    if !folder.is_absolute() || folder == Path::new("/") {
        return Err("Diretório de manutenção inválido.".into());
    }
    if folder.exists() {
        folder.canonicalize().map_err(|error| error.to_string())
    } else {
        Ok(folder.to_owned())
    }
}

/// Menu entries and shortcuts, including those of games, that start exactly one of `commands`.
/// A package of the system or another AppImage keeps its own.
fn shortcuts(layout: &Layout, commands: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let commands = commands
        .iter()
        .map(|command| exec_arg(&command.to_string_lossy()))
        .collect::<Result<Vec<_>, _>>()?;
    let mut folders = vec![layout.applications()];
    if let Some(desktop) = &layout.desktop {
        folders.push(system_folder(desktop)?);
    }
    Ok(folders
        .iter()
        .filter_map(|folder| fs::read_dir(folder).ok())
        .flat_map(|files| files.flatten().map(|file| file.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "desktop"))
        .filter(|path| starts_one_of(path, &commands))
        .collect())
}

fn starts_one_of(shortcut: &Path, commands: &[String]) -> bool {
    let regular = fs::symlink_metadata(shortcut)
        .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= SHORTCUT_LIMIT);
    regular
        && fs::read_to_string(shortcut).is_ok_and(|text| {
            text.lines()
                .filter_map(|line| line.strip_prefix("Exec="))
                .filter_map(|exec| commands.iter().find_map(|command| exec.strip_prefix(command)))
                .any(|arguments| arguments.is_empty() || arguments.starts_with(' '))
        })
}

/// Whether another process of this program, such as Pelinstall or a game session, still runs.
pub fn other_instance_running() -> Result<bool, String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let processes = fs::read_dir("/proc").map_err(|error| error.to_string())?;
    Ok(processes
        .flatten()
        .filter(|process| {
            let id = process.file_name().to_string_lossy().parse::<u32>();
            id.is_ok_and(|id| id != std::process::id())
        })
        .any(|process| fs::read_link(process.path().join("exe")).is_ok_and(|exe| exe == executable)))
}
