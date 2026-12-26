//! Installation path and runner validation shared by both desktop hosts.
use serde::Deserialize;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
    process::Command,
};
pub fn absolute(value: &str) -> Result<PathBuf, String> {
    let value = value.trim();
    let path = if let Some(rest) = value.strip_prefix("~/") {
        dirs::home_dir()
            .ok_or("Pasta pessoal indisponível.")?
            .join(rest)
    } else {
        PathBuf::from(value)
    };
    if !path.is_absolute() {
        return Err("Use caminhos absolutos para o destino, o executável e o Proton.".into());
    }
    Ok(path)
}

pub fn executable_file(path: &Path) -> bool {
    #[cfg(unix)]
    {
        path.is_file()
            && fs::metadata(path)
                .map(|m| m.permissions().mode() & 0o111 != 0)
                .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

pub fn wine_server(runner: &Path) -> Option<PathBuf> {
    let bin = if runner.is_file() {
        runner.parent()?.to_path_buf()
    } else {
        runner.join("bin")
    };
    ["wineserver", "wineserver64"]
        .into_iter()
        .map(|name| bin.join(name))
        .find(|path| executable_file(path))
}

pub fn native_wine(runner: &Path) -> Option<PathBuf> {
    if runner.is_file() {
        let name = runner.file_name()?.to_str()?;
        return (["wine", "wine64", "wine-stable", "wine-staging"].contains(&name)
            && executable_file(runner)
            && wine_server(runner).is_some())
        .then(|| runner.to_path_buf());
    }
    let wine = runner.join("bin/wine");
    (!runner.join("proton").is_file() && executable_file(&wine) && wine_server(runner).is_some())
        .then_some(wine)
}

pub fn validate_proton(value: &str) -> Result<PathBuf, String> {
    let migrated = crate::paths::migrated_runner_path(value);
    let value = migrated.as_str();
    let path = absolute(value)?;
    // Preserve a system command's symlink path: its sibling wineserver is often
    // in /usr/bin while the real Wine executable lives under /usr/lib.
    if path.is_file() && native_wine(&path).is_some() {
        return Ok(path);
    }
    let proton = path
        .canonicalize()
        .map_err(|e| format!("Proton não encontrado: {e}"))?;
    if !executable_file(&proton.join("proton")) && native_wine(&proton).is_none() {
        return Err("A versão selecionada não contém um executável Proton ou Wine.".into());
    }
    Ok(proton)
}

pub const WINDOWS_INSTALLER_EXTENSIONS: &[&str] = &["exe", "msi", "bat", "cmd"];
pub const WINDOWS_PROGRAM_EXTENSIONS: &[&str] = &["exe", "bat", "cmd"];

fn matches_extension(path: &Path, extension: &str) -> bool {
    path.extension().is_some_and(|value| value.eq_ignore_ascii_case(extension))
}

pub fn validate_executable(value: &str) -> Result<PathBuf, String> {
    let executable = absolute(value)?
        .canonicalize()
        .map_err(|e| format!("Arquivo Windows não encontrado: {e}"))?;
    let invalid = || "Selecione um arquivo Windows válido (.exe, .msi, .bat ou .cmd).".to_string();
    if !executable.is_file() ||
        !WINDOWS_INSTALLER_EXTENSIONS.iter().any(|extension| matches_extension(&executable, extension))
    {
        return Err(invalid());
    }
    let mut header = Vec::new();
    File::open(&executable)
        .and_then(|file| file.take(4096).read_to_end(&mut header))
        .map_err(|e| format!("Não foi possível ler o arquivo Windows: {e}"))?;
    let valid = if matches_extension(&executable, "exe") {
        header.starts_with(b"MZ")
    } else if matches_extension(&executable, "msi") {
        header.starts_with(&[0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1])
    } else {
        header.iter().all(|&byte| !byte.is_ascii_control() || matches!(byte, b'\t' | b'\r' | b'\n'))
            && header.iter().any(|byte| !byte.is_ascii_whitespace())
    };
    if !valid {
        return Err(invalid());
    }
    Ok(executable)
}

pub fn validate_windows_program(value: &str) -> Result<PathBuf, String> {
    let executable = validate_executable(value)?;
    if !WINDOWS_PROGRAM_EXTENSIONS.iter().any(|extension| matches_extension(&executable, extension)) {
        return Err("Selecione um programa Windows (.exe, .bat ou .cmd). Para .msi, use Instalar.".into());
    }
    Ok(executable)
}

/// Route package and script files through the matching Wine program.
pub(crate) fn append_windows_file(command: &mut Command, executable: &Path) {
    if matches_extension(executable, "msi") {
        command.args(["msiexec", "/i"]);
    } else if matches_extension(executable, "bat") || matches_extension(executable, "cmd") {
        command.args(["start.exe", "/wait", "/unix"]);
    }
    command.arg(executable);
}

#[derive(Clone, Deserialize)]
pub struct InstallationRequest {
    pub name: String,
    pub directory: String,
    pub executable: String,
    pub proton: String,
    #[serde(default)]
    pub cover_url: Option<String>,
}

/// Validates the same input used by the existing registration/installer hosts.
/// This stage is read-only: checking a draft never creates a prefix or claims a folder.
#[derive(Debug)]
pub struct ValidatedInstallation {
    pub name: String,
    pub directory: PathBuf,
    pub executable: PathBuf,
    pub proton: PathBuf,
}
pub fn validate_add(request: &InstallationRequest) -> Result<ValidatedInstallation, String> {
    let name = request.name.trim();
    if name.is_empty() {
        return Err("Confirme o nome do jogo ou programa.".into());
    }
    let executable = validate_windows_program(&request.executable)?;
    let proton = validate_proton(&request.proton)?;
    let directory = absolute(&request.directory)?;
    crate::installation_layout::check_new_destination(&directory)?;
    Ok(ValidatedInstallation {
        name: name.into(),
        directory,
        executable,
        proton,
    })
}
#[cfg(test)]
mod validation_tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "peligames-install-validation-{}",
                uuid::Uuid::new_v4()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn rejects_renamed_non_windows_files_and_accepts_real_signatures() {
        let f = Fixture::new();
        let exe = f.0.join("Game.exe");
        fs::write(&exe, b"not a PE").unwrap();
        assert!(validate_executable(exe.to_str().unwrap()).is_err());
        fs::write(&exe, b"MZfixture").unwrap();
        assert_eq!(validate_executable(exe.to_str().unwrap()).unwrap(), exe);
        let msi = f.0.join("Setup.msi");
        fs::write(&msi, [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1]).unwrap();
        assert!(validate_executable(msi.to_str().unwrap()).is_ok());
    }
    #[cfg(unix)]
    #[test]
    fn validates_draft_without_creating_or_claiming_its_prefix() {
        let f = Fixture::new();
        let exe = f.0.join("Game.exe");
        fs::write(&exe, b"MZfixture").unwrap();
        let runner = f.0.join("Proton");
        fs::create_dir_all(&runner).unwrap();
        let proton = runner.join("proton");
        fs::write(&proton, b"fixture").unwrap();
        fs::set_permissions(&proton, fs::Permissions::from_mode(0o755)).unwrap();
        let destination = f.0.join("Game prefix");
        let request = InstallationRequest {
            name: " Game ".into(),
            directory: destination.to_string_lossy().into(),
            executable: exe.to_string_lossy().into(),
            proton: runner.to_string_lossy().into(),
            cover_url: None,
        };
        let validated = validate_add(&request).unwrap();
        assert_eq!(validated.name, "Game");
        assert_eq!(validated.executable, exe);
        assert_eq!(validated.proton, runner);
        assert_eq!(validated.directory, destination);
        assert!(!destination.exists());
        fs::create_dir_all(&destination).unwrap();
        fs::write(destination.join("save.dat"), b"preserve").unwrap();
        assert!(validate_add(&request).is_err());
        assert!(
            !destination
                .join(crate::installation_layout::OWNED_MARKER)
                .exists()
        );
    }
}

pub fn wine_environment(command: &mut std::process::Command, runner: &Path, prefix: &Path) {
    let prefix = if prefix.join("pfx/system.reg").is_file() {
        prefix.join("pfx")
    } else {
        prefix.to_path_buf()
    };
    let wine = native_wine(runner).unwrap_or_else(|| runner.join("bin/wine"));
    command
        .env("WINEPREFIX", prefix)
        .env("WINE", &wine)
        .env(
            "WINESERVER",
            wine_server(runner).unwrap_or_else(|| runner.join("bin/wineserver")),
        )
        .env_remove("PROTONPATH")
        .env_remove("PROTON_VERB")
        .env_remove("STEAM_COMPAT_DATA_PATH");
    let mut paths = vec![wine.parent().unwrap_or(runner).to_path_buf()];
    if let Some(path) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&path));
    }
    if let Ok(path) = std::env::join_paths(paths) {
        command.env("PATH", path);
    }
}

pub fn runner_backend_with(
    value: &str,
    fallback: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<PathBuf, String> {
    let runner = validate_proton(value)?;
    if let Some(wine) = native_wine(&runner) {
        Ok(wine)
    } else {
        fallback()
    }
}
