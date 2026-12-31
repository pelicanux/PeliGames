//! The likely title of a game from the path of its program, installer or folder.
use crate::executable_strings::Strings;
use std::path::Path;

/// Tell nothing about the game: the folder above may.
const INNER_FOLDERS: &[&str] = &[
    "bin", "bin32", "bin64", "binaries", "win32", "win64", "x64", "x86", "windows", "game",
    "release", "retail", "build", "dist", "app", "system", "engine", "program",
];
/// Hold many games: the title is not in them nor above.
const SHARED_FOLDERS: &[&str] = &[
    "games",
    "jogos",
    "common",
    "downloads",
    "desktop",
    "documents",
    "documentos",
    "home",
    "program files",
    "program files (x86)",
    "drive_c",
    "área de trabalho",
    "peligames",
];
const NOISE: &[&str] = &[
    "setup",
    "install",
    "installer",
    "instalador",
    "launcher",
    "win",
    "win32",
    "win64",
    "windows",
    "x64",
    "x86",
    "64bit",
    "32bit",
    "shipping",
    "gog",
    "repack",
    "portable",
];

/// Tell where a copy of the game came from, after its name.
const ORIGINS: &[&str] = &[
    "steam", "generic", "steamrip", "fitgirl", "dodi", "elamigos", "crack", "cracked",
];
/// The same, but only before one of the others: a game may end with them.
const PATCHES: &[&str] = &["fix", "repair", "online"];

/// Name the tool that made the program, not the game.
const TOOLS: &[&str] = &[
    "bootstrappackagedgame",
    "unreal",
    "ue4",
    "ue5",
    "unity",
    "godot",
    "electron",
    "nw.js",
    "nwjs",
    "chromium",
    "inno setup",
    "nullsoft",
    "nsis",
    "installshield",
    "windows installer",
    "microsoft windows",
    "7-zip sfx",
    "winrar sfx",
    "game",
    "rpg_rt",
    "created with",
    "todo:",
];

/// The name that the program tells, when it is the one of a game. Otherwise an installer is named
/// after the game more often than its folder; a program, the opposite.
pub fn from_path(path: &Path, installer: bool) -> String {
    let told = Strings::read(path).and_then(|strings| told(&strings.get("ProductName")?));
    let own = clean(&path.file_stem().unwrap_or_default().to_string_lossy());
    let own = Some(own).filter(|title| !title.is_empty());
    let title = match installer {
        true => told.or(own).or_else(|| from_folders(path)),
        false => {
            // A single word is often the name of the project inside the studio.
            let codename = told.as_ref().is_some_and(|title| !title.contains(' '));
            let folder = from_folders(path);
            match codename {
                true => folder.or(told),
                false => told.or(folder),
            }
            .or(own)
        }
    };
    title.unwrap_or_default()
}

/// Whether the file installs a game instead of being one.
pub fn is_installer(path: &Path) -> bool {
    let extension = path.extension().unwrap_or_default();
    if extension.eq_ignore_ascii_case("msi") {
        return true;
    }
    if !extension.eq_ignore_ascii_case("exe") {
        return false;
    }
    let name = path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if tells_installation(&name) {
        return true;
    }
    Strings::read(path).is_some_and(|strings| {
        [
            "FileDescription",
            "ProductName",
            "InternalName",
            "OriginalFilename",
            "Comments",
        ]
        .iter()
        .filter_map(|name| strings.get(name))
        .any(|text| tells_installation(&text))
    })
}

fn tells_installation(text: &str) -> bool {
    let text = text.to_lowercase();
    let tells = |word: &str| {
        let spots = text.match_indices(word);
        // `uninstall` is not it.
        spots.into_iter().any(|(at, _)| !text[..at].ends_with("un"))
    };
    ["setup", "install", "instalador"].into_iter().any(tells)
}

/// `Hollow Knight™ Setup 1.5` becomes `Hollow Knight`.
fn told(name: &str) -> Option<String> {
    let name = name.replace(['™', '®', '©'], "");
    let extra = |word: &&str| {
        let word = word.trim_matches(['-', '(', ')', ',']);
        word.is_empty() || is_version(word) || NOISE.contains(&word.to_lowercase().as_str())
    };
    let mut words: Vec<&str> = name.split_whitespace().collect();
    while words.last().is_some_and(extra) {
        words.pop();
    }
    let title = words.join(" ");
    let lower = title.to_lowercase();
    let useful = title.chars().any(char::is_alphabetic)
        && title.chars().count() <= 80
        && !TOOLS.iter().any(|tool| match tool.len() {
            0..=4 => lower == *tool,
            _ => lower.starts_with(tool),
        });
    useful.then_some(title)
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
            || home
                .as_deref()
                .is_some_and(|home| folder == Path::new(home))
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
    for part in visible
        .split([' ', '_', '-'])
        .filter(|part| !is_version(part))
    {
        for word in part.split('.').filter(|word| !word.is_empty()) {
            if word
                .strip_prefix(['v', 'V'])
                .is_some_and(|rest| starts_with_digit(rest))
            {
                return words.join(" ");
            }
            if !NOISE.contains(&word.to_lowercase().as_str()) {
                words.push(spaced(word));
            }
        }
    }
    without_origin(&mut words);
    words.join(" ")
}

fn without_origin(words: &mut Vec<String>) {
    let mut found = false;
    while words.len() > 1 {
        let last = words[words.len() - 1].replace(' ', "").to_lowercase();
        let origin = ORIGINS.contains(&last.as_str());
        if !origin && !(found && PATCHES.contains(&last.as_str())) {
            break;
        }
        found = true;
        words.pop();
    }
}

fn starts_with_digit(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_digit())
}

/// `1.10` and `v2.0.1b`, but not the `2` of a sequel.
fn is_version(part: &str) -> bool {
    let number = part.trim_start_matches(['v', 'V']);
    starts_with_digit(number) && number.contains('.')
}

/// `HollowKnight2` becomes `Hollow Knight 2`; `iRacing`, `McRae` and `bg3` stay.
fn spaced(word: &str) -> String {
    let mut text = String::with_capacity(word.len() + 2);
    let mut small = 0;
    let mut number = false;
    for c in word.chars() {
        let starts_number = c.is_ascii_digit() && small >= 3;
        if (c.is_uppercase() && (small >= 2 || number)) || starts_number {
            text.push(' ');
        }
        number = starts_number || (number && c.is_ascii_digit());
        small = if c.is_lowercase() { small + 1 } else { 0 };
        text.push(c);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title of a program at `path` inside a folder of its own, which tells `texts`.
    fn told_by(path: &str, texts: &[(&str, &str)]) -> (String, bool) {
        let root = std::env::temp_dir().join(format!("peligames-title-{}", uuid::Uuid::new_v4()));
        let path = root.join("Games").join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            crate::executable_strings::fixture::program_with(texts),
        )
        .unwrap();
        let installer = is_installer(&path);
        let title = from_path(&path, installer);
        std::fs::remove_dir_all(root).unwrap();
        (title, installer)
    }

    #[test]
    fn the_program_tells_its_own_name() {
        let name = |path, name| told_by(path, &[("CompanyName", "Studio"), ("ProductName", name)]);
        assert_eq!(
            name("bg3/bin/bg3.exe", "Baldur's Gate 3"),
            ("Baldur's Gate 3".into(), false)
        );
        assert_eq!(
            name("ER/Game/er.exe", "ELDEN RING™ "),
            ("ELDEN RING".into(), false)
        );
        assert_eq!(name("a.exe", "Celeste"), ("Celeste".into(), false));
        // Neither a codename nor the engine says more than the folder.
        for inside in [
            "Phoenix",
            "Unreal Engine",
            "BootstrapPackagedGame",
            "Unity",
            "1.0",
            "",
        ] {
            assert_eq!(
                name("Black Myth Wukong/b1.exe", inside).0,
                "Black Myth Wukong",
                "{inside}"
            );
        }
    }

    #[test]
    fn an_installer_is_recognized_by_its_name_or_by_what_it_tells() {
        let inside = [
            ("FileDescription", "Hollow Knight Setup"),
            ("ProductName", "Hollow Knight Setup 1.5"),
        ];
        assert_eq!(
            told_by("x/file.exe", &inside),
            ("Hollow Knight".into(), true)
        );
        assert!(told_by("setup_hades_1.38.exe", &[]).1);
        assert!(is_installer(Path::new("/data/Game.msi")));
        assert!(!is_installer(Path::new("/data/start.bat")));
        assert!(!told_by("Hades/Hades.exe", &[("FileDescription", "Hades")]).1);
        assert!(!told_by("Hades/uninstall.exe", &[]).1);
    }

    fn title(path: &str, installer: bool) -> String {
        from_path(Path::new(path), installer)
    }

    #[test]
    fn installers_are_named_after_the_game() {
        assert_eq!(
            title("/data/x/setup_elden_ring_1.10_(64bit)_(70000).exe", true),
            "elden ring"
        );
        assert_eq!(
            title("/data/x/HollowKnight-v1.5.78-Setup.exe", true),
            "Hollow Knight"
        );
        assert_eq!(title("/data/x/Hades.v1.38.exe", true), "Hades");
        assert_eq!(title("/data/x/Portal 2/setup.exe", true), "Portal 2");
    }

    #[test]
    fn programs_are_named_after_the_folder_of_the_game() {
        assert_eq!(
            title("/data/Games/Baldurs Gate 3/bin/bg3.exe", false),
            "Baldurs Gate 3"
        );
        assert_eq!(
            title("/data/Games/ELDEN RING/Game/eldenring.exe", false),
            "ELDEN RING"
        );
    }

    #[test]
    fn where_a_copy_came_from_is_not_in_the_title() {
        for (folder, name) in [
            ("ClairObscurExpedition33_Fix_Repair_Steam_Generic", "Clair Obscur Expedition 33"),
            ("The-Witcher-3-WH-Remastered-SteamRIP", "The Witcher 3 WH Remastered"),
            ("Left4Dead2", "Left 4 Dead 2"),
            ("Phone Repair", "Phone Repair"),
            ("Steam", "Steam"),
        ] {
            assert_eq!(title(&format!("/data/Games/{folder}/a.exe"), false), name);
        }
    }

    #[test]
    fn folders_with_many_games_and_disks_do_not_name_them() {
        assert_eq!(title("/data/Games/Celeste.exe", false), "Celeste");
        assert_eq!(title("/mnt/Disk/Celeste.exe", false), "Celeste");
        assert_eq!(
            title("/run/media/someone/Disk/Celeste.exe", false),
            "Celeste"
        );
        assert_eq!(title("/Celeste.exe", false), "Celeste");
        assert_eq!(title("/data/Games/setup.exe", true), "");
    }
}
