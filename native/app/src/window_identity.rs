//! What tells the desktop which menu entry, and so which name and icon, a window belongs to.
//!
//! It becomes the Wayland `app_id` and the X11 `WM_CLASS`. Desktops look for the `.desktop` file
//! with this exact name; some only compare it with `StartupWMClass`, so the entries declare both.

/// The launcher, its notices and its auxiliary windows: `PeliGames.desktop`.
pub const LAUNCHER: &str = "PeliGames";
/// The process, as system monitors show it. At most 15 letters.
pub const PROCESS: &std::ffi::CStr = c"PeliGames";
/// The installation assistant: `pelinstall.desktop`.
pub const INSTALLER: &str = "pelinstall";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_belong_to_the_packaged_menu_entries() {
        let folder =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/linux");
        for (identity, name) in [(LAUNCHER, "PeliGames"), (INSTALLER, "Pelinstall")] {
            let entry = std::fs::read_to_string(folder.join(format!("{identity}.desktop"))).unwrap();
            assert!(entry.lines().any(|line| line == format!("Name={name}")));
            assert!(entry.lines().any(|line| line == format!("StartupWMClass={identity}")));
        }
    }
}
