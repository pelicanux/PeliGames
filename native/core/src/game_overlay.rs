//! The in-game overlay carried by the launcher, installed only for games that turn it on.
//! Each payload has its own folder, so a command written before an update keeps opening.
mod session;
mod shortcut;
mod support;
pub use session::{Level, Outcome, Session, last_session};
pub use shortcut::{shortcut_label, shortcut_taken};
use shortcut::{PREFERENCES, read_preferences};
pub use support::{Unavailable, check_game, limits_unfocused_fps, reaches_launcher};

pub(crate) use crate::release_features::OVERLAY_RUNNER as RUNNER;
use crate::{advanced_settings::AdvancedSettings, paths, release_features};
use peligames_mod_config::write_atomic_bytes;
use sha2::{Digest, Sha256};
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

static INSTALL: Mutex<()> = Mutex::new(());

/// The runner loads both libraries from its own folder.
struct Payload<'a> {
    files: [(&'static str, &'a [u8]); 3],
    version: OnceLock<String>,
}
#[cfg(any(not(test), feature = "game-overlay"))]
static EMBEDDED: Payload<'static> = Payload {
    files: [
        (RUNNER, include_bytes!(env!("PELIGAMES_OVERLAY_RUNNER"))),
        (
            "libpeligames_game_overlay.so",
            include_bytes!(env!("PELIGAMES_OVERLAY_RENDERER")),
        ),
        (
            "libpeligames_overlay_audit.so",
            include_bytes!(env!("PELIGAMES_OVERLAY_AUDIT")),
        ),
    ],
    version: OnceLock::new(),
};

/// The tests of this crate follow a game command without compiling the real overlay.
#[cfg(all(test, not(feature = "game-overlay")))]
static EMBEDDED: Payload<'static> = tests::PAYLOAD;

/// Whether this build carries the overlay and publishes it. Add-on services do not carry it.
pub fn bundled() -> bool {
    release_features::enabled() && EMBEDDED.complete()
}

/// An installed overlay, ready to go into a game command.
#[derive(Debug, PartialEq)]
pub struct Overlay {
    pub runner: PathBuf,
    /// Folder with the shortcut and the logs that the runner uses.
    pub root: PathBuf,
}

/// Whether a game that never got its own choice still has the overlay on, because an older
/// version kept that choice beside the wrapper script of an add-on.
pub fn inherited(settings: &AdvancedSettings, root: &Path) -> bool {
    settings.overlay_enabled.is_none()
        && settings
            .wrappers
            .iter()
            .filter(|wrapper| wrapper.enabled && wrapper.arguments.is_empty())
            .filter_map(|wrapper| {
                peligames_addon_kit::launch::legacy_profile(root, Path::new(&wrapper.program))
                    .ok()
                    .flatten()
            })
            .any(|(_, saved)| saved["enabled"] == true && saved["overlay_enabled"] == true)
}

/// Installs the overlay under the launcher folder `root` for a game that uses it. Without a
/// payload there is nothing to install, and the game opens without the overlay.
pub fn prepare(settings: &AdvancedSettings, root: &Path) -> Result<Option<Overlay>, String> {
    if settings.overlay_enabled != Some(true) || !bundled() {
        return Ok(None);
    }
    EMBEDDED.install_native(root).map(Some)
}

/// Same for Flatpak Steam, which only reads its own data and never the launcher folder: the
/// files and the shortcut go beside its PeliRun, in `sandbox`.
pub fn prepare_sandboxed(
    settings: &AdvancedSettings,
    root: &Path,
    sandbox: &Path,
) -> Result<Option<Overlay>, String> {
    if settings.overlay_enabled != Some(true) || !bundled() {
        return Ok(None);
    }
    EMBEDDED.install_sandboxed(root, sandbox).map(Some)
}

impl Payload<'_> {
    fn complete(&self) -> bool {
        self.files.iter().all(|(_, bytes)| bytes.len() >= 64)
    }

    fn version(&self) -> &str {
        self.version.get_or_init(|| {
            let mut digest = Sha256::new();
            for (name, bytes) in self.files {
                digest.update(name);
                digest.update((bytes.len() as u64).to_le_bytes());
                digest.update(bytes);
            }
            format!("{:x}", digest.finalize())
        })
    }

    fn install_native(&self, root: &Path) -> Result<Overlay, String> {
        let component = paths::layout::join(root, "Overlay");
        private_directory(&component)?;
        Ok(Overlay {
            runner: self.install(&component.join("overlay"))?,
            root: root.to_path_buf(),
        })
    }

    fn install_sandboxed(&self, root: &Path, sandbox: &Path) -> Result<Overlay, String> {
        let runner = self.install(&sandbox.join("overlay"))?;
        mirror_preferences(root, sandbox)?;
        Ok(Overlay {
            runner,
            root: sandbox.to_path_buf(),
        })
    }

    /// Returns the runner, after repairing whatever is missing or was changed.
    fn install(&self, folder: &Path) -> Result<PathBuf, String> {
        if !self.complete() {
            return Err("O overlay interno exige a edição Linux x86_64 do PeliGames.".into());
        }
        // LD_PRELOAD and LD_AUDIT separate their entries with both characters.
        if folder
            .to_string_lossy()
            .chars()
            .any(|c| c.is_whitespace() || c == ':')
        {
            return Err("O carregamento do overlay exige que a pasta de configuração do PeliGames não contenha espaços ou dois-pontos.".into());
        }
        let _guard = INSTALL.lock().map_err(|e| e.to_string())?;
        private_directory(folder)?;
        let label = format!("peligames-{}", env!("CARGO_PKG_VERSION"));
        let directory = paths::names::allocate(folder, &label, self.version())?;
        private_directory(&directory)?;
        for (name, bytes) in self.files {
            let path = directory.join(name);
            if !intact(&path, bytes) {
                write_atomic_bytes(&path, bytes, 0o700)?;
            }
        }
        Ok(directory.join(RUNNER))
    }
}

fn own(meta: &fs::Metadata) -> bool {
    meta.uid() == unsafe { libc::geteuid() } && meta.mode() & 0o077 == 0
}

fn intact(path: &Path, bytes: &[u8]) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| {
        m.is_file() && own(&m) && m.mode() & 0o100 != 0 && m.len() == bytes.len() as u64
    }) && fs::read(path).is_ok_and(|existing| existing == bytes)
}

/// Creates the folder, or accepts an existing one. Links and shared folders are refused: the
/// game loads code from here.
fn private_directory(path: &Path) -> Result<(), String> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
        .map_err(|e| e.to_string())?;
    let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_dir() || !own(&meta) {
        return Err("Pasta do overlay sem permissões privadas.".into());
    }
    Ok(())
}

fn mirror_preferences(root: &Path, sandbox: &Path) -> Result<(), String> {
    let target = paths::layout::join(sandbox, PREFERENCES);
    match read_preferences(root)? {
        Some(bytes) => write_atomic_bytes(&target, &bytes, 0o600),
        None => match fs::remove_file(&target) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
    }
}

/// Held by the tests that install into the launcher folder, which the whole test process shares.
#[cfg(test)]
pub(crate) static LAUNCHER_FOLDER: Mutex<()> = Mutex::new(());

#[cfg(test)]
#[path = "game_overlay/tests.rs"]
mod tests;
