//! Folders a Flatpak reaches through the desktop's document portal.
//!
//! The sandbox sees them under `/run/user/<uid>/doc/<id>/`, and that is the path its processes and
//! files name. The portal publishes the real location in an extended attribute.
use std::{
    ffi::{CStr, CString, OsString},
    os::unix::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

const HOST_PATH: &CStr = c"user.document-portal.host-path";

/// Holds `<uid>/doc`, where the portal is mounted.
pub(crate) fn runtime_directories() -> PathBuf {
    if cfg!(test) {
        std::env::temp_dir().join(format!("peligames-test-portal-{}", std::process::id()))
    } else {
        PathBuf::from("/run/user")
    }
}

/// The real location of a path inside the portal; `None` for any other path.
pub(crate) fn host_path(path: &Path) -> Option<PathBuf> {
    let inside = path.strip_prefix(runtime_directories()).ok()?;
    if inside.components().nth(1)?.as_os_str() != "doc" {
        return None;
    }
    let target = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut value = vec![0u8; libc::PATH_MAX as usize];
    // SAFETY: both names end in NUL and `value` is writable for the length given.
    let size = unsafe {
        libc::getxattr(
            target.as_ptr(),
            HOST_PATH.as_ptr(),
            value.as_mut_ptr().cast(),
            value.len(),
        )
    };
    value.truncate(usize::try_from(size).ok()?);
    while value.last() == Some(&0) {
        value.pop();
    }
    let host = PathBuf::from(OsString::from_vec(value));
    (host.is_absolute() && host.exists()).then_some(host)
}

/// A folder shared the way the portal does it, removed with the value.
#[cfg(test)]
pub(crate) struct Shared(PathBuf);

#[cfg(test)]
impl Shared {
    pub(crate) fn new(host: &Path) -> Self {
        let shared = runtime_directories()
            .join("1000/doc")
            .join(uuid::Uuid::new_v4().to_string())
            .join(host.file_name().unwrap());
        std::fs::create_dir_all(&shared).unwrap();
        let target = CString::new(shared.as_os_str().as_bytes()).unwrap();
        let value = host.as_os_str().as_bytes();
        // SAFETY: both names end in NUL and `value` is readable for the length given.
        let status = unsafe {
            libc::setxattr(
                target.as_ptr(),
                HOST_PATH.as_ptr(),
                value.as_ptr().cast(),
                value.len(),
                0,
            )
        };
        assert_eq!(status, 0, "{}", std::io::Error::last_os_error());
        Self(shared)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }
}

#[cfg(test)]
impl Drop for Shared {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.0.parent().unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_inside_the_portal_resolve_to_the_host() {
        let host = std::env::temp_dir().join(format!("peligames-portal-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&host).unwrap();
        let shared = Shared::new(&host);
        assert_eq!(host_path(shared.path()), Some(host.clone()));
        assert_eq!(host_path(&host), None);
        assert_eq!(host_path(&shared.path().join("missing")), None);
        std::fs::remove_dir(&host).unwrap();
        assert_eq!(host_path(shared.path()), None);
    }
}
