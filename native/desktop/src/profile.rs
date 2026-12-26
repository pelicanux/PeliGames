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

fn ensure_regular_directory(path: &Path) -> Result<(), String> {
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

impl DesktopProfile {
    /// Opens the standard `~/.config/PeliGames` profile and runs pending reset
    /// recovery and storage layout migration before GPUI starts worker threads.
    pub fn open() -> Result<Self, String> {
        let home = dirs::home_dir().ok_or("Home directory unavailable")?;
        let config = peligames_core::paths::launcher_root()?;
        ensure_regular_directory(&config)?;
        crate::maintenance::recover_pending(&config)?;
        if let Err(error) = peligames_core::paths::initialize() {
            eprintln!("Migração PeliGames: {error}");
        }
        for error in peligames_core::paths::migrate_scattered_data() {
            eprintln!("Migração de dados: {error}");
        }
        if let Err(error) = peligames_core::paths::organize(false) {
            eprintln!("Organização de dados: {error}");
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
        let profile = DesktopProfile::open().unwrap();
        assert_eq!(profile.config, expected);
        assert_eq!(profile.library_sources.peligames_config, expected);
        assert_eq!(profile.library_sources.home, profile.home);
        assert!(profile.config.is_dir());
    }
}
