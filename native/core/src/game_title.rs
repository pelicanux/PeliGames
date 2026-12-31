//! The likely title of a game from the path of its program, installer or folder.
use std::path::Path;

/// Tell nothing about the game: the folder above may.
const INNER_FOLDERS: &[&str] = &[
    "bin", "bin32", "bin64", "binaries", "win32", "win64", "x64", "x86", "windows", "game",
    "release", "retail", "build", "dist", "app", "system", "engine", "program",
];
/// Hold many games: the title is not in them nor above.
const SHARED_FOLDERS: &[&str] = &[
    "games", "jogos", "common", "downloads", "desktop", "documents", "documentos", "home",
    "program files", "program files (x86)", "drive_c", "área de trabalho", "peligames",
];
const NOISE: &[&str] = &[
    "setup", "install", "installer", "instalador", "launcher", "win", "win32", "win64", "windows",
    "x64", "x86", "64bit", "32bit", "shipping", "gog", "repack", "portable",
];

/// An installer is named after the game more often than its folder; a program, the opposite.
pub fn from_path(path: &Path, installer: bool) -> String {
    let own = clean(&path.file_stem().unwrap_or_default().to_string_lossy());
    let own = Some(own).filter(|title| !title.is_empty());
    let title = match installer {
        true => own.or_else(|| from_folders(path)),
        false => from_folders(path).or(own),
    };
    title.unwrap_or_default()
}

pub fn from_folder(path: &Path) -> String {
    clean(&path.file_name().unwrap_or_default().to_string_lossy())
}

fn from_folders(path: &Path) -> Option<String> {
    let home = std::env::var_os("HOME");
    for folder in path.ancestors().skip(1) {
        let name = folder.file_name()?.to_string_lossy().to_lowercase();
        let disk = folder.parent().is_none_or(|above| {
            above.parent().is_none()
                || above == Path::new("/mnt")
                || above == Path::new("/media")
                || above.parent() == Some(Path::new("/run/media"))
                || above.parent() == Some(Path::new("/media"))
        });
        if disk
            || home.as_deref().is_some_and(|home| folder == Path::new(home))
            || SHARED_FOLDERS.contains(&name.as_str())
        {
            return None;
        }
        if !INNER_FOLDERS.contains(&name.as_str()) {
            return Some(from_folder(folder)).filter(|title| !title.is_empty());
        }
    }
    None
}

/// `setup_elden_ring_1.10_(64bit)` becomes `elden ring`.
fn clean(name: &str) -> String {
    let mut depth = 0_usize;
    let visible: String = name
        .chars()
        .map(|c| match c {
            '(' | '[' => {
                depth += 1;
                ' '
            }
            ')' | ']' => {
                depth = depth.saturating_sub(1);
                ' '
            }
            _ if depth > 0 => ' ',
            _ => c,
        })
        .collect();
    let mut words = Vec::new();
    for part in visible.split([' ', '_', '-']).filter(|part| !is_version(part)) {
        for word in part.split('.').filter(|word| !word.is_empty()) {
            if word.strip_prefix(['v', 'V']).is_some_and(|rest| starts_with_digit(rest)) {
                return words.join(" ");
            }
            if !NOISE.contains(&word.to_lowercase().as_str()) {
                words.push(spaced(word));
            }
        }
    }
    words.join(" ")
}

fn starts_with_digit(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
}

/// `1.10` and `v2.0.1b`, but not the `2` of a sequel.
fn is_version(part: &str) -> bool {
    let number = part.trim_start_matches(['v', 'V']);
    starts_with_digit(number) && number.contains('.')
}

/// `HollowKnight` becomes `Hollow Knight`; `iRacing` and `McRae` stay.
fn spaced(word: &str) -> String {
    let mut text = String::with_capacity(word.len() + 2);
    let mut small = 0;
    for c in word.chars() {
        if c.is_uppercase() && small >= 2 {
            text.push(' ');
        }
        small = if c.is_lowercase() { small + 1 } else { 0 };
        text.push(c);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn title(path: &str, installer: bool) -> String {
        from_path(Path::new(path), installer)
    }

    #[test]
    fn installers_are_named_after_the_game() {
        assert_eq!(title("/data/x/setup_elden_ring_1.10_(64bit)_(70000).exe", true), "elden ring");
        assert_eq!(title("/data/x/HollowKnight-v1.5.78-Setup.exe", true), "Hollow Knight");
        assert_eq!(title("/data/x/Hades.v1.38.exe", true), "Hades");
        assert_eq!(title("/data/x/Portal 2/setup.exe", true), "Portal 2");
    }

    #[test]
    fn programs_are_named_after_the_folder_of_the_game() {
        assert_eq!(title("/data/Games/Baldurs Gate 3/bin/bg3.exe", false), "Baldurs Gate 3");
        assert_eq!(
            title("/data/Games/ELDEN RING/Game/eldenring.exe", false),
            "ELDEN RING"
        );
    }

    #[test]
    fn folders_with_many_games_and_disks_do_not_name_them() {
        assert_eq!(title("/data/Games/Celeste.exe", false), "Celeste");
        assert_eq!(title("/mnt/Disk/Celeste.exe", false), "Celeste");
        assert_eq!(title("/run/media/someone/Disk/Celeste.exe", false), "Celeste");
        assert_eq!(title("/Celeste.exe", false), "Celeste");
        assert_eq!(title("/data/Games/setup.exe", true), "");
    }
}
