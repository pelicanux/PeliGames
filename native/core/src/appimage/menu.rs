//! Menu entries of the installed AppImage. One that was only opened never adds itself.
use super::{Layout, remove_file};
use crate::desktop_shortcuts::{desktop_value, exec_arg};
use std::{fs, path::Path};

struct Entry {
    file: &'static str,
    name: &'static str,
    arguments: &'static str,
    /// How the program identifies its windows; desktops need it to give them the icon.
    window: &'static str,
    extra: &'static str,
}

/// The same entries as the system packages, under names of their own. Links belong to the add-ons
/// that open them, which register their own handlers.
const ENTRIES: [Entry; 2] = [
    Entry {
        file: "peligames-appimage.desktop",
        name: "PeliGames",
        arguments: "",
        window: "PeliGames",
        extra: "",
    },
    Entry {
        file: "pelinstall-appimage.desktop",
        name: "Pelinstall",
        arguments: " --install %f",
        window: "pelinstall",
        extra: "MimeType=application/x-ms-dos-executable;application/x-msdownload;application/x-msi;\n",
    },
];

/// Writes the menu entries that start the installed command.
pub fn register(layout: &Layout, icon: &[u8]) -> Result<(), String> {
    let (applications, icon_file) = (layout.applications(), layout.icon());
    replace(&icon_file, icon)?;
    let command = exec_arg(&layout.command().to_string_lossy())?;
    let icon_file = desktop_value(&icon_file.to_string_lossy());
    for entry in &ENTRIES {
        let text = format!(
            "[Desktop Entry]\nVersion=1.0\nType=Application\nName={}\nComment=Instalando jogos na base da humilhação\nExec={command}{}\nIcon={icon_file}\nTerminal=false\nCategories=Game;\nStartupWMClass={}\n{}",
            entry.name, entry.arguments, entry.window, entry.extra,
        );
        replace(&applications.join(entry.file), text.as_bytes())?;
    }
    remove_old_icons(layout);
    Ok(())
}

/// Versions up to 0.5.5 kept the icon in a folder of its own, beside the installation. Nothing
/// uses it once the entries point at the new one. Files of the user's own keep the folder.
fn remove_old_icons(layout: &Layout) {
    let folder = layout.data.join("peligames");
    if !fs::symlink_metadata(&folder).is_ok_and(|metadata| metadata.is_dir()) {
        return;
    }
    for name in ["appimage-icon.svg", "appimage-icon.png"] {
        remove_file(&folder.join(name));
    }
    let _ = fs::remove_dir(&folder);
}

/// Desktops watch these folders, so a file that is already right stays untouched.
fn replace(path: &Path, content: &[u8]) -> Result<(), String> {
    if fs::read(path).is_ok_and(|current| current == content) {
        return Ok(());
    }
    peligames_mod_config::write_atomic_bytes(path, content, 0o644)
}

/// Removes the entries that an earlier version created for an AppImage that was only opened.
pub fn remove_loose_entries(layout: &Layout) {
    let Ok(installed) = exec_arg(&layout.command().to_string_lossy()) else {
        return;
    };
    for entry in &ENTRIES {
        let path = layout.applications().join(entry.file);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let starts_installed = text
            .lines()
            .filter_map(|line| line.strip_prefix("Exec="))
            .any(|exec| exec.starts_with(&installed));
        if !starts_installed {
            let _ = fs::remove_file(&path);
        }
    }
}
