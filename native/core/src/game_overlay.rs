//! The in-game overlay carried by the launcher, installed only for games that turn it on.
//! Each payload has its own folder, so a command written before an update keeps opening.
mod session;
mod support;
pub use session::{Level, Session, last_session};
pub use support::{check_game, limits_unfocused_fps, reaches_launcher};

pub(crate) use crate::release_features::OVERLAY_RUNNER as RUNNER;
use crate::{advanced_settings::AdvancedSettings, paths, release_features};
use peligames_mod_config::write_atomic_bytes;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

const MISSING: &str = "O overlay interno exige a edição Linux x86_64 do PeliGames.";
const PREFERENCES: &str = "frame-overlay.json";
const PREFERENCES_LIMIT: u64 = 65536;
const DEFAULT_SHORTCUT: &str = "F8";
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
            return Err(MISSING.into());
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

fn read_preferences(root: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match fs::File::open(paths::layout::join(root, PREFERENCES)) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(PREFERENCES_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > PREFERENCES_LIMIT {
        return Err("Preferências do overlay grandes demais.".into());
    }
    Ok(Some(bytes))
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

/// The key that opens the panel inside the game, as people read it.
pub fn shortcut_label(root: &Path) -> String {
    let saved = read_preferences(root)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value["shortcut"].as_str().map(str::to_owned))
        .filter(|shortcut| !shortcut.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SHORTCUT.into());
    saved
        .split('+')
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "control_l" | "control_r" => "Ctrl".into(),
            "shift_l" | "shift_r" => "Shift".into(),
            "alt_l" | "alt_r" => "Alt".into(),
            "super_l" | "super_r" => "Super".into(),
            _ if part.chars().count() == 1 => part.to_uppercase(),
            _ => part.replace('_', " "),
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg(test)]
#[path = "game_overlay/tests.rs"]
mod tests;
