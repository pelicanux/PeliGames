//! Replaces the running launcher with a downloaded package and starts the new one.
use super::{download::Downloaded, policy};
use crate::pelinstall;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// How the running launcher was installed, which decides the package that updates it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Installation {
    /// AppImage extracted in `app/`, under this folder.
    Extracted(PathBuf),
    /// Loose AppImage file.
    AppImage(PathBuf),
    /// Package of the system, or a binary that no package owns.
    Package {
        format: &'static str,
        executable: PathBuf,
    },
}

impl Installation {
    /// Must run before the update: a replaced executable no longer has a usable path.
    pub fn detect() -> Result<Self, String> {
        if pelinstall::running_installed() {
            return pelinstall::install_root().map(Self::Extracted);
        }
        if let Some(image) = pelinstall::running_appimage() {
            return Ok(Self::AppImage(image));
        }
        let os_release = fs::read_to_string("/etc/os-release").unwrap_or_default();
        Ok(Self::Package {
            format: policy::system_format(&os_release, is_file),
            executable: std::env::current_exe().map_err(|error| format!("apply|{error}"))?,
        })
    }

    pub fn format(&self) -> &'static str {
        match self {
            Self::Extracted(_) | Self::AppImage(_) => ".appimage",
            Self::Package { format, .. } => format,
        }
    }

    pub fn is_appimage(&self) -> bool {
        !matches!(self, Self::Package { .. })
    }

    /// Installs the package and calls `start` with the command of the new version. An AppImage
    /// that does not start gives its place back to the previous one.
    pub fn update(
        &self,
        package: &Downloaded,
        start: &dyn Fn(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        let name = package.path.to_string_lossy();
        if !policy::package_matches_format(&name, self.format()) {
            return Err("manualInstall".into());
        }
        package.verify()?;
        match self {
            Self::Extracted(root) => replace_extracted(root, &package.path, start),
            Self::AppImage(image) => replace_file(image, &package.path, start),
            Self::Package { format, executable } => {
                let plan = policy::installer_plan(format, is_file).ok_or("manualInstall")?;
                install_package("/usr/bin/pkexec", plan, &package.path)?;
                start(executable).map_err(|error| format!("restartFailed|{error}"))
            }
        }
    }

    /// The updated launcher opened: the AppImage it replaced is no longer needed.
    pub fn discard_previous(&self) -> std::io::Result<()> {
        let (previous, folder) = match self {
            Self::Extracted(root) => (root.join("app.previous"), true),
            Self::AppImage(image) => (backup_of(image), false),
            Self::Package { .. } => return Ok(()),
        };
        match fs::symlink_metadata(&previous) {
            Ok(metadata) if folder && metadata.is_dir() => fs::remove_dir_all(previous),
            Ok(metadata) if !folder && metadata.is_file() => fs::remove_file(previous),
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }
}

fn is_file(path: &str) -> bool {
    Path::new(path).is_file()
}

fn apply_error(error: impl std::fmt::Display) -> String {
    format!("apply|{error}")
}

/// Only the package manager runs as administrator.
fn install_package(
    authorizer: &str,
    (manager, arguments): policy::InstallerPlan,
    package: &Path,
) -> Result<(), String> {
    let status = Command::new(authorizer)
        .arg(manager)
        .args(arguments)
        .arg(package)
        .stdin(Stdio::null())
        .status()
        .map_err(|error| format!("pkexecFailed|{error}"))?;
    policy::installation_result(status.code())
}

fn backup_of(image: &Path) -> PathBuf {
    image.with_extension("AppImage.previous")
}

/// The file keeps its name, so shortcuts to it keep working.
fn replace_file(
    image: &Path,
    package: &Path,
    start: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let staged = image.with_file_name(format!(
        ".peligames-update-{}.AppImage",
        uuid::Uuid::new_v4()
    ));
    let backup = backup_of(image);
    let replaced = fs::copy(package, &staged)
        .and_then(|_| fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)))
        .and_then(|()| fs::copy(image, &backup))
        .and_then(|_| fs::rename(&staged, image));
    if let Err(error) = replaced {
        let _ = fs::remove_file(&staged);
        return Err(apply_error(error));
    }
    start(image).map_err(|error| match fs::rename(&backup, image) {
        Ok(()) => apply_error(error),
        Err(restore) => apply_error(format!("{error}; {restore}")),
    })
}

/// Swaps `root/app`, keeping the previous version until the new one opens. The command beside
/// it is the same for every version.
fn replace_extracted(
    root: &Path,
    package: &Path,
    start: &dyn Fn(&Path) -> Result<(), String>,
) -> Result<(), String> {
    extract(package, root).map_err(apply_error)?;
    start(&root.join("peligames")).map_err(|error| match restore_extracted(root) {
        Ok(()) => apply_error(error),
        Err(restore) => apply_error(format!("{error}; {restore}")),
    })
}

/// Uses the runtime inside the AppImage, which needs neither FUSE nor other tools.
fn extract(package: &Path, root: &Path) -> Result<(), String> {
    let staging = root.join(format!(".app-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&staging).map_err(|error| error.to_string())?;
    let result = extract_in(&staging, package, root);
    let _ = fs::remove_dir_all(&staging);
    result
}

fn extract_in(staging: &Path, package: &Path, root: &Path) -> Result<(), String> {
    let output = Command::new(package)
        .arg("--appimage-extract")
        .current_dir(staging)
        .env_remove("APPIMAGE")
        .env_remove("APPDIR")
        .env_remove("LD_LIBRARY_PATH")
        .env_remove("LD_PRELOAD")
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
    fs::rename(&app, &previous).map_err(|error| error.to_string())?;
    fs::rename(&extracted, &app).map_err(|error| {
        let _ = fs::rename(&previous, &app);
        error.to_string()
    })
}

fn restore_extracted(root: &Path) -> std::io::Result<()> {
    let app = root.join("app");
    fs::remove_dir_all(&app)?;
    fs::rename(root.join("app.previous"), app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher_updates::test_support::Folder;
    use sha2::{Digest, Sha256};

    fn package(folder: &Folder, name: &str, content: &str) -> Downloaded {
        let path = folder.join(name);
        fs::write(&path, content).unwrap();
        Downloaded {
            path,
            sha256: format!("{:x}", Sha256::digest(content.as_bytes())),
        }
    }

    fn read(path: impl AsRef<Path>) -> String {
        fs::read_to_string(path).unwrap()
    }

    fn not_started(_: &Path) -> Result<(), String> {
        panic!("a launcher that was not updated must not be started")
    }

    #[test]
    fn a_loose_appimage_is_replaced_in_place_and_its_backup_removed_later() {
        let folder = Folder::new("loose");
        let image = folder.join("My launcher.AppImage");
        fs::write(&image, "old").unwrap();
        let update = package(&folder, "PeliGames-x86_64.AppImage", "new");
        let installation = Installation::AppImage(image.clone());
        installation
            .update(&update, &|command| {
                assert_eq!(command, image);
                assert_eq!(read(command), "new");
                Ok(())
            })
            .unwrap();
        let backup = folder.join("My launcher.AppImage.previous");
        assert_eq!(read(&backup), "old");
        assert_eq!(
            fs::metadata(&image).unwrap().permissions().mode() & 0o777,
            0o755
        );
        installation.discard_previous().unwrap();
        assert!(!backup.exists());
        installation.discard_previous().unwrap();
        assert_eq!(read(&image), "new");
        assert_eq!(fs::read_dir(&*folder).unwrap().count(), 2);
    }

    #[test]
    fn an_appimage_that_does_not_start_gives_its_place_back() {
        let folder = Folder::new("rollback");
        let image = folder.join("PeliGames.AppImage");
        fs::write(&image, "old").unwrap();
        let update = package(&folder, "PeliGames-x86_64.AppImage", "new");
        let error = Installation::AppImage(image.clone())
            .update(&update, &|_| Err("no launcher".into()))
            .unwrap_err();
        assert_eq!(error, "apply|no launcher");
        assert_eq!(read(&image), "old");
        assert!(!folder.join("PeliGames.AppImage.previous").exists());
    }

    #[test]
    fn a_changed_or_unsuitable_package_is_not_installed() {
        let folder = Folder::new("changed");
        let image = folder.join("PeliGames.AppImage");
        fs::write(&image, "old").unwrap();
        let installation = Installation::AppImage(image.clone());
        let update = package(&folder, "PeliGames-x86_64.AppImage", "new");
        fs::write(&update.path, "tampered").unwrap();
        assert_eq!(
            installation.update(&update, &not_started).unwrap_err(),
            "checksum"
        );
        let other = package(&folder, "PeliGames_0.6.1_amd64.deb", "new");
        assert_eq!(
            installation.update(&other, &not_started).unwrap_err(),
            "manualInstall"
        );
        fs::remove_file(&update.path).unwrap();
        let missing = installation.update(&update, &not_started).unwrap_err();
        assert!(missing.starts_with("download|open package"), "{missing}");
        assert_eq!(read(&image), "old");
    }

    /// An AppImage whose runtime only knows how to extract itself.
    fn extractable(folder: &Folder, script: &str) -> Downloaded {
        let draft = folder.join("draft");
        let content = format!("#!/bin/sh\n{script}\n");
        fs::write(&draft, &content).unwrap();
        let path = folder.join("PeliGames-x86_64.AppImage");
        // Written by another process: a test starting a program meanwhile would inherit a
        // descriptor of ours, and the script would be refused as "Text file busy".
        let installed = Command::new("install")
            .args(["-m", "755"])
            .args([&draft, &path])
            .status()
            .unwrap();
        assert!(installed.success());
        Downloaded {
            path,
            sha256: format!("{:x}", Sha256::digest(content.as_bytes())),
        }
    }

    const EXTRACT: &str =
        "[ \"$1\" = --appimage-extract ] && mkdir squashfs-root && echo new > squashfs-root/AppRun";

    fn installed(folder: &Folder) -> PathBuf {
        let root = folder.join("installed");
        fs::create_dir_all(root.join("app")).unwrap();
        fs::write(root.join("app/AppRun"), "old").unwrap();
        root
    }

    #[test]
    fn an_extracted_appimage_swaps_its_folder_and_keeps_the_previous_one() {
        let folder = Folder::new("extracted");
        let root = installed(&folder);
        let update = extractable(&folder, EXTRACT);
        let installation = Installation::Extracted(root.clone());
        installation
            .update(&update, &|command| {
                assert_eq!(command, root.join("peligames"));
                Ok(())
            })
            .unwrap();
        assert_eq!(read(root.join("app/AppRun")), "new\n");
        assert_eq!(read(root.join("app.previous/AppRun")), "old");
        installation.discard_previous().unwrap();
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    }

    #[test]
    fn an_extraction_or_start_that_fails_keeps_the_installed_version() {
        let folder = Folder::new("extract-fails");
        let root = installed(&folder);
        let installation = Installation::Extracted(root.clone());
        let broken = extractable(&folder, "echo broken >&2; exit 1");
        let error = installation.update(&broken, &not_started).unwrap_err();
        assert_eq!(error, "apply|broken");
        let update = extractable(&folder, EXTRACT);
        let error = installation
            .update(&update, &|_| Err("no launcher".into()))
            .unwrap_err();
        assert_eq!(error, "apply|no launcher");
        assert_eq!(read(root.join("app/AppRun")), "old");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    }

    /// `env` stands in for `pkexec` and a shell for the package manager.
    fn run(script: &'static [&'static str], package: &Path) -> Result<(), String> {
        install_package("/usr/bin/env", ("/bin/sh", script), package)
    }

    #[test]
    fn the_package_manager_receives_the_file_and_its_result_is_told_apart() {
        let folder = Folder::new("manager");
        let update = package(&folder, "PeliGames_0.6.1_amd64.deb", "new");
        run(&["-c", "test \"$(cat \"$0\")\" = new"], &update.path).unwrap();
        let failed = |script| run(script, &update.path).unwrap_err();
        assert_eq!(failed(&["-c", "exit 126"]), "authCancelled");
        assert_eq!(failed(&["-c", "exit 127"]), "pkexecFailed");
        assert_eq!(failed(&["-c", "exit 100"]), "packageInstallFailed");
        assert_eq!(failed(&["-c", "kill -9 $$"]), "packageInstallFailed");
        let missing = install_package("/nonexistent/pkexec", ("/bin/sh", &[]), &update.path);
        assert!(missing.unwrap_err().starts_with("pkexecFailed|"));
        assert!(update.path.is_file());
    }

    #[test]
    fn a_system_without_a_known_format_leaves_the_installation_to_the_user() {
        let folder = Folder::new("unknown-system");
        let update = package(&folder, "PeliGames_0.6.1_amd64.deb", "new");
        let installation = Installation::Package {
            format: "",
            executable: folder.join("peligames"),
        };
        assert!(!installation.is_appimage());
        assert_eq!(
            installation.update(&update, &not_started).unwrap_err(),
            "manualInstall"
        );
        installation.discard_previous().unwrap();
    }
}
