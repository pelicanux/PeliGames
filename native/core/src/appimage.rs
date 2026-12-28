//! The AppImage installed in the user's folders: extracted, so it needs neither root nor FUSE.
//!
//! ```text
//! ~/.local/share/PeliGames/app/        contents of the AppImage, run through AppRun
//! ~/.local/share/PeliGames/peligames   command that the menus and shortcuts call
//! ~/.local/share/PeliGames/icon.svg    icon of the menu entries
//! ~/.local/bin/peligames               link to that command, for the terminal
//! ```
//!
//! The launcher's own data stays in its profile, apart from the program.
mod menu;
mod removal;
#[cfg(test)]
mod tests;

pub use menu::{register, remove_loose_entries};
pub use removal::{Removal, other_instance_running};

use crate::pelinstall;
use std::{
    fs,
    io::ErrorKind,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// The folders an installation uses.
#[derive(Clone, Debug)]
pub struct Layout {
    data: PathBuf,
    bin: PathBuf,
    desktop: Option<PathBuf>,
    /// The launcher's own data, which installing and removing never touch.
    profile: PathBuf,
}

impl Layout {
    pub fn new(data: PathBuf, bin: PathBuf, desktop: Option<PathBuf>, profile: PathBuf) -> Self {
        Self {
            data,
            bin,
            desktop,
            profile,
        }
    }

    /// The folders of the person who opened the launcher.
    pub fn of_user(profile: &Path) -> Result<Self, String> {
        let data = dirs::data_dir().ok_or("Pasta de aplicativos indisponível.")?;
        let bin = dirs::executable_dir()
            .or_else(|| dirs::home_dir().map(|home| home.join(".local/bin")))
            .ok_or("Pasta pessoal indisponível.")?;
        Ok(Self::new(data, bin, dirs::desktop_dir(), profile.into()))
    }

    fn root(&self) -> PathBuf {
        pelinstall::install_root_in(&self.data)
    }

    pub fn command(&self) -> PathBuf {
        command_in(&self.root())
    }

    /// The folder of the installation is removed whole. An unusual XDG setup may put the profile in
    /// it, and then nothing is installed nor removed.
    fn check_profile(&self) -> Result<(), String> {
        if resolved(&self.profile)?.starts_with(resolved(&self.root())?) {
            return Err("As pastas de dados e de configuração do sistema (XDG) se sobrepõem. Operação recusada para preservar seus jogos, contas e configurações.".into());
        }
        Ok(())
    }

    fn applications(&self) -> PathBuf {
        self.data.join("applications")
    }

    fn icon(&self) -> PathBuf {
        self.root().join("icon.svg")
    }
}

/// What starts the copy installed under `root`, whichever its version is.
pub(crate) fn command_in(root: &Path) -> PathBuf {
    root.join("peligames")
}

/// Installs the AppImage file `source`, with its menu entries, and calls `start` with the command
/// of the installed copy. The file is only removed once that copy starts, so a failure can be tried
/// again.
pub fn install(
    source: &Path,
    layout: &Layout,
    icon: &[u8],
    start: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    layout.check_profile()?;
    let root = layout.root();
    let app = extract(source, &root)
        .map_err(|error| format!("Não foi possível extrair o AppImage: {error}"))?;
    let command = layout.command();
    write_command(&app, &root, &command)?;
    link_command(&command, &layout.bin);
    register(layout, icon)?;
    start(&command)?;
    if !source.starts_with(&root) {
        remove_file(source);
    }
    // A test release installed the AppImage file itself here.
    for name in ["PeliGames.AppImage", "PeliGames.AppImage.previous"] {
        remove_file(&layout.bin.join(name));
    }
    Ok(command)
}

/// The command keeps the absolute path: AppRun finds its folder from `$0`, not from a link.
fn write_command(app: &Path, root: &Path, command: &Path) -> Result<(), String> {
    let run = app.join("AppRun").to_string_lossy().replace('\'', r"'\''");
    let folder = root.display().to_string().replace('\n', " ");
    let script = format!(
        "#!/bin/sh\n# PeliGames instalado (AppImage extraído). Apague {folder} para remover.\nexec '{run}' \"$@\"\n"
    );
    peligames_mod_config::write_atomic_bytes(command, script.as_bytes(), 0o755)
}

/// The terminal command is a convenience: it never replaces a file of the user's own.
fn link_command(command: &Path, bin: &Path) {
    if fs::create_dir_all(bin).is_err() {
        return;
    }
    let link = bin.join("peligames");
    let free = match fs::symlink_metadata(&link) {
        Ok(metadata) => metadata.file_type().is_symlink() && fs::remove_file(&link).is_ok(),
        Err(error) => error.kind() == ErrorKind::NotFound,
    };
    if free {
        let _ = symlink(command, &link);
    }
}

/// Extracts `image` with its own runtime, which needs neither FUSE nor other tools, and swaps it in
/// as `root/app`. The version it replaces stays in `root/app.previous`.
pub(crate) fn extract(image: &Path, root: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(root).map_err(|error| error.to_string())?;
    let staging = root.join(format!(".app-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&staging).map_err(|error| error.to_string())?;
    let result = extract_in(&staging, image, root);
    let _ = fs::remove_dir_all(&staging);
    result
}

fn extract_in(staging: &Path, image: &Path, root: &Path) -> Result<PathBuf, String> {
    let mut command = Command::new(image);
    outside_appimage(&mut command);
    let output = command
        .arg("--appimage-extract")
        .current_dir(staging)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .map_err(|error| error.to_string())?;
    let extracted = staging.join("squashfs-root");
    if !output.status.success() || !extracted.join("AppRun").is_file() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    let (app, previous) = (root.join("app"), root.join("app.previous"));
    if fs::symlink_metadata(&previous).is_ok_and(|metadata| metadata.is_dir()) {
        fs::remove_dir_all(&previous).map_err(|error| error.to_string())?;
    }
    // A running version keeps working after its folder is renamed.
    let replaced = app.exists();
    if replaced {
        fs::rename(&app, &previous).map_err(|error| error.to_string())?;
    }
    fs::rename(&extracted, &app).map_err(|error| {
        if replaced {
            let _ = fs::rename(&previous, &app);
        }
        error.to_string()
    })?;
    Ok(app)
}

/// Leaves out the loader variables of the AppImage this process was mounted from.
pub fn outside_appimage(command: &mut Command) {
    for key in ["APPIMAGE", "APPDIR", "LD_LIBRARY_PATH", "LD_PRELOAD"] {
        command.env_remove(key);
    }
}

/// Follows the links of the part of `path` that exists.
fn resolved(path: &Path) -> Result<PathBuf, String> {
    let existing = path
        .ancestors()
        .find(|folder| folder.exists())
        .ok_or("Diretório de instalação inválido.")?;
    let rest = path.strip_prefix(existing).map_err(|error| error.to_string())?;
    let real = existing.canonicalize().map_err(|error| error.to_string())?;
    // Joining nothing would leave a slash at the end.
    Ok(real.join(rest).components().collect())
}

fn remove_file(path: &Path) {
    if is_file(path) {
        let _ = fs::remove_file(path);
    }
}

fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}
