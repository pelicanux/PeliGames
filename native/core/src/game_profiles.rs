//! Game profiles: a private overlay/reflink prefix for a game installed inside a launcher prefix.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileKind {
    #[default]
    Overlay,
    Reflink,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameProfile {
    pub kind: ProfileKind,
    /// The launcher's prefix the profile mirrors.
    pub base: String,
    /// `<launcher folder>/profiles/<id>`: everything belonging to this profile.
    pub root: String,
    /// Copied overlays expose the merged prefix beside the installation metadata.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flat_copy: bool,
}

impl GameProfile {
    /// The profile's Wine prefix (the merged view for an overlay).
    pub fn prefix(&self) -> PathBuf {
        if self.flat_copy {
            Path::new(&self.root)
                .ancestors()
                .nth(3)
                .unwrap_or(Path::new(&self.root))
                .to_path_buf()
        } else {
            self.mount_prefix()
        }
    }

    pub fn mount_prefix(&self) -> PathBuf {
        Path::new(&self.root).join("prefix")
    }

    /// Translates a path inside the base prefix to the profile's prefix view.
    pub fn translate(&self, path: &str) -> String {
        match Path::new(path).strip_prefix(&self.base) {
            Ok(rest) => self.prefix().join(rest).to_string_lossy().into_owned(),
            Err(_) => path.to_string(),
        }
    }
}

pub fn validate_flat_copy(profile: &GameProfile) -> Result<(), String> {
    if profile.flat_copy {
        let root = Path::new(&profile.root);
        let expected = profile.prefix().join(".peligames-overlay/profiles");
        if profile.kind != ProfileKind::Overlay
            || root.parent() != Some(expected.as_path())
            || root
                .file_name()
                .and_then(|s| s.to_str())
                .is_none_or(|s| uuid::Uuid::parse_str(s).is_err())
        {
            return Err("Estrutura da cópia overlay inválida.".into());
        }
    }
    Ok(())
}

fn helper(name: &str) -> Option<PathBuf> {
    ["/usr/bin", "/bin", "/usr/local/bin"]
        .iter()
        .map(|p| Path::new(p).join(name))
        .find(|p| p.is_file())
}

pub fn overlay_available() -> bool {
    fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/fuse")
        .is_ok()
        && helper("fuse-overlayfs").is_some()
        && helper("fusermount3").is_some()
}

/// Copy-on-write copies (reflinks) work on Btrfs, XFS and bcachefs.
pub fn reflink_available(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::ffi::OsStrExt;
        let Ok(name) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        let mut info: libc::statfs = unsafe { std::mem::zeroed() };
        if unsafe { libc::statfs(name.as_ptr(), &mut info) } != 0 {
            return false;
        }
        const BTRFS: i64 = 0x9123_683E;
        const XFS: i64 = 0x5846_5342;
        const BCACHEFS: i64 = 0xCA45_1A4E;
        [BTRFS, XFS, BCACHEFS].contains(&(info.f_type as i64))
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
        false
    }
}

pub fn mounted(path: &Path) -> bool {
    // mountinfo escapes whitespace and backslashes in mountpoint names.
    let escaped = path
        .to_string_lossy()
        .replace('\\', "\\134")
        .replace(' ', "\\040")
        .replace('\t', "\\011")
        .replace('\n', "\\012");
    fs::read_to_string("/proc/self/mountinfo")
        .unwrap_or_default()
        .lines()
        .any(|line| line.split_whitespace().nth(4) == Some(escaped.as_str()))
}

pub fn unmount(path: &Path) -> Result<(), String> {
    if !mounted(path) {
        return Ok(());
    }
    let output = Command::new(helper("fusermount3").ok_or("fusermount3 ausente.")?)
        .arg("-u")
        .arg(path)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Feche o jogo e os programas desse perfil antes: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(())
}

/// Makes the profile's prefix usable: mounts an overlay that is not mounted
/// or whose previous fuse-overlayfs endpoint ended.
pub fn ensure_ready(profile: &GameProfile) -> Result<(), String> {
    validate_flat_copy(profile)?;
    let prefix = profile.mount_prefix();
    match profile.kind {
        ProfileKind::Reflink => {
            if prefix.join("drive_c").is_dir() {
                Ok(())
            } else {
                Err(format!("Perfil reflink sem prefixo: {}", prefix.display()))
            }
        }
        ProfileKind::Overlay => {
            if mounted(&prefix) {
                if fs::read_dir(&prefix).is_ok() {
                    return expose_copy_prefix(profile);
                }
                unmount(&prefix)?;
            }
            mount(profile)
        }
    }
}

pub fn mount(profile: &GameProfile) -> Result<(), String> {
    validate_flat_copy(profile)?;
    if !overlay_available() {
        return Err(
            "Perfis overlay precisam de fuse-overlayfs, fusermount3 e acesso a /dev/fuse.".into(),
        );
    }
    let root = Path::new(&profile.root);
    let (upper, work, prefix) = (
        root.join("upper"),
        root.join("work"),
        profile.mount_prefix(),
    );
    for path in [&upper, &work, &prefix] {
        fs::create_dir_all(path).map_err(|e| e.to_string())?;
    }
    for path in [Path::new(&profile.base), &upper, &work, &prefix] {
        if path
            .to_string_lossy()
            .chars()
            .any(|c| [':', ',', '\\', '\n'].contains(&c))
        {
            return Err(
                "O caminho do perfil contém caracteres incompatíveis com o overlay (: , \\)."
                    .into(),
            );
        }
    }
    let options = format!(
        "lowerdir={},upperdir={},workdir={}",
        profile.base,
        upper.display(),
        work.display()
    );
    let output = Command::new(helper("fuse-overlayfs").ok_or("fuse-overlayfs ausente.")?)
        .args(["-o", &options])
        .arg(&prefix)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() || !mounted(&prefix) {
        return Err(format!(
            "Não foi possível montar o perfil: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    expose_copy_prefix(profile)
}

fn expose_copy_prefix(profile: &GameProfile) -> Result<(), String> {
    if !profile.flat_copy {
        return Ok(());
    }
    validate_flat_copy(profile)?;
    let marker = Path::new(&profile.root).join("exposed");
    if marker.is_file() {
        return Ok(());
    }
    let destination = profile.prefix();
    let relative = Path::new(&profile.root)
        .strip_prefix(&destination)
        .map_err(|e| e.to_string())?
        .join("prefix");
    for entry in fs::read_dir(profile.mount_prefix()).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if [
            "installation.json",
            "copy.json",
            "logs",
            "profiles",
            ".peligames",
            ".peligames-overlay",
            ".peligames-prefix",
        ]
        .iter()
        .any(|skip| name == *skip)
        {
            continue;
        }
        let target = destination.join(&name);
        match fs::symlink_metadata(&target) {
            Ok(_) => continue,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_dir() {
            std::os::unix::fs::symlink(relative.join(&name), &target).map_err(|e| e.to_string())?;
        } else if kind.is_symlink() {
            let link = fs::read_link(entry.path()).map_err(|e| e.to_string())?;
            let link = link
                .strip_prefix(&profile.base)
                .map(|p| destination.join(p))
                .unwrap_or(link);
            std::os::unix::fs::symlink(link, &target).map_err(|e| e.to_string())?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target).map_err(|e| e.to_string())?;
        }
    }
    fs::write(marker, b"PeliGames\n").map_err(|e| e.to_string())
}

/// Creates a flat overlay copy profile whose merged view is exposed in `destination`.
pub fn create_copy_overlay(base: &Path, destination: &Path) -> Result<GameProfile, String> {
    if !base.join("drive_c").is_dir() {
        return Err("O prefixo original não foi encontrado.".into());
    }
    let label = destination
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "copia".into());
    let root = crate::paths::names::unique_directory(
        &destination.join(".peligames-overlay/profiles"),
        &label,
    )?;
    let profile = GameProfile {
        kind: ProfileKind::Overlay,
        base: base.to_string_lossy().into_owned(),
        root: root.to_string_lossy().into_owned(),
        flat_copy: true,
    };
    if let Err(error) = mount(&profile) {
        remove(&profile)?;
        return Err(error);
    }
    Ok(profile)
}

/// Creates a profile of `base` under `profiles/<name>` using `kind` (`Overlay` or `Reflink`).
pub fn create(
    base: &Path,
    profiles: &Path,
    kind: ProfileKind,
    name: &str,
) -> Result<GameProfile, String> {
    if !base.join("drive_c").is_dir() {
        return Err("O prefixo do launcher não foi encontrado.".into());
    }
    let root = crate::paths::names::unique_directory(profiles, name)?;
    let profile = GameProfile {
        kind,
        base: base.to_string_lossy().into_owned(),
        root: root.to_string_lossy().into_owned(),
        flat_copy: false,
    };
    let result = match kind {
        ProfileKind::Overlay => mount(&profile),
        ProfileKind::Reflink => {
            if !reflink_available(base) || !reflink_available(profiles) {
                Err("Reflink exige o prefixo e os perfis num disco Btrfs, XFS ou bcachefs.".into())
            } else {
                fs::create_dir_all(&root).map_err(|e| e.to_string()).and_then(|_| {
                    let output = Command::new("cp")
                        .args(["-a", "--reflink=always"])
                        .arg(base)
                        .arg(profile.prefix())
                        .output()
                        .map_err(|e| e.to_string())?;
                    if output.status.success() {
                        Ok(())
                    } else {
                        Err(format!(
                            "Não foi possível criar o perfil reflink: {}",
                            String::from_utf8_lossy(&output.stderr).trim()
                        ))
                    }
                })
            }
        }
    };
    if let Err(error) = result {
        let _ = remove(&profile);
        return Err(error);
    }
    Ok(profile)
}

/// Deletes only this profile's changes or copy; the base launcher prefix stays untouched.
pub fn remove(profile: &GameProfile) -> Result<(), String> {
    validate_flat_copy(profile)?;
    let root = Path::new(&profile.root);
    let named = root
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| crate::paths::names::valid(n) || uuid::Uuid::parse_str(n).is_ok());
    if !named
        || root.parent().and_then(|p| p.file_name()).is_none_or(|n| n != "profiles")
        || root.starts_with(&profile.base)
    {
        return Err("Pasta de perfil inválida.".into());
    }
    if profile.kind == ProfileKind::Overlay {
        unmount(&profile.mount_prefix())?;
    }
    match fs::symlink_metadata(root) {
        Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {
            fs::remove_dir_all(root).map_err(|e| e.to_string())
        }
        Ok(_) => Err("Pasta de perfil inválida.".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_deletes_only_validated_profile_directory_inside_profiles_folder() {
        let base = std::env::temp_dir().join(format!(
            "peligames-profile-remove-{}",
            uuid::Uuid::new_v4()
        ));
        let launcher_prefix = base.join("launcher/prefix");
        let profile_root = base.join("launcher/profiles/my-game");
        fs::create_dir_all(&launcher_prefix).unwrap();
        fs::create_dir_all(profile_root.join("prefix")).unwrap();
        fs::write(launcher_prefix.join("keep.txt"), b"keep").unwrap();

        let profile = GameProfile {
            kind: ProfileKind::Reflink,
            base: launcher_prefix.to_string_lossy().into_owned(),
            root: profile_root.to_string_lossy().into_owned(),
            flat_copy: false,
        };
        remove(&profile).unwrap();
        assert!(!profile_root.exists());
        assert!(launcher_prefix.join("keep.txt").is_file());

        let unsafe_profile = GameProfile {
            kind: ProfileKind::Reflink,
            base: launcher_prefix.to_string_lossy().into_owned(),
            root: launcher_prefix.to_string_lossy().into_owned(),
            flat_copy: false,
        };
        assert!(remove(&unsafe_profile).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}
