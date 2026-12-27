//! Standard desktop profile initialization in `~/.config/PeliGames`.
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Resolved standard home, configuration directory (`~/.config/PeliGames`),
/// and library discovery sources for the native host.
pub struct DesktopProfile {
    pub home: PathBuf,
    pub config: PathBuf,
    pub library_sources: crate::library::Sources,
}

pub(crate) fn ensure_regular_directory(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => Ok(()),
        Ok(_) => Err(format!(
            "A pasta de configuração não é um diretório regular: {}",
            path.display()
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(path).map_err(|e| e.to_string())
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Why the profile cannot be used yet.
#[derive(Debug)]
pub enum OpenError {
    /// The files keep their previous layout; nothing may be loaded over them.
    Storage(String),
    Unavailable(String),
}

impl From<OpenError> for String {
    fn from(error: OpenError) -> Self {
        match error {
            OpenError::Storage(error) | OpenError::Unavailable(error) => error,
        }
    }
}

impl DesktopProfile {
    /// Opens the standard `~/.config/PeliGames` profile and runs the storage layout
    /// migration before GPUI starts worker threads. Only the launcher that owns the
    /// profile may recover an interrupted reset, so others leave both copies untouched.
    pub fn open(owns_launcher: bool) -> Result<Self, OpenError> {
        use OpenError::{Storage, Unavailable};
        let home = dirs::home_dir().ok_or(Unavailable("Home directory unavailable".into()))?;
        let config = peligames_core::paths::launcher_root().map_err(Unavailable)?;
        ensure_regular_directory(&config).map_err(Unavailable)?;
        let interrupted = !owns_launcher
            && crate::maintenance::reset_pending(&config).map_err(Unavailable)?;
        peligames_core::paths::pause_migrations(interrupted);
        if let Err(error) = peligames_core::paths::initialize() {
            eprintln!("Migração PeliGames: {error}");
        }
        for error in peligames_core::paths::migrate_scattered_data() {
            eprintln!("Migração de dados: {error}");
        }
        if let Err(error) = peligames_core::paths::organize(owns_launcher) {
            eprintln!("Organização de dados: {error}");
            return Err(Storage(error));
        }
        let library_sources = crate::library::Sources {
            home: home.clone(),
            peligames_config: config.clone(),
        };
        Ok(Self {
            home,
            config,
            library_sources,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_uses_launcher_root_and_shares_peligames_config_source() {
        let expected = peligames_core::paths::launcher_root().unwrap();
        let profile = DesktopProfile::open(true).unwrap();
        assert_eq!(profile.config, expected);
        assert_eq!(profile.library_sources.peligames_config, expected);
        assert_eq!(profile.library_sources.home, profile.home);
        assert!(profile.config.is_dir());
    }
}
