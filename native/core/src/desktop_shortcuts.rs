//! Desktop shortcuts (`.desktop`) that start library games: written, found, rewritten and
//! removed only when they belong to one exact library entry.
use std::{
    collections::BTreeSet,
    fs,
    io::{ErrorKind, Read, Seek, SeekFrom, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

const SHORTCUT_LIMIT: u64 = 65536;

/// Standard per-user shortcut folders of `home`, never the whole home directory.
pub fn directories(home: &Path) -> Vec<PathBuf> {
    ["Applications", ".local/share/applications", "Desktop"]
        .map(|folder| home.join(folder))
        .into()
}

// Desktop entries may be rewritten by a desktop editor with unquoted arguments.
fn desktop_exec_args(command: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut token = String::new();
    let mut quoted = false;
    let mut escaped = false;
    let mut started = false;
    for ch in command.chars() {
        if escaped {
            token.push(ch);
            escaped = false;
            started = true;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
            started = true;
        } else if ch.is_whitespace() && !quoted {
            if started {
                args.push(token.replace("%%", "%"));
                token.clear();
                started = false;
            }
        } else {
            token.push(ch);
            started = true;
        }
    }
    if escaped || quoted {
        return None;
    }
    if started {
        args.push(token.replace("%%", "%"));
    }
    Some(args)
}

/// What the system adds to the path of a program that was replaced while it is open.
pub const REPLACED: &str = " (deleted)";
/// The games of the native Battle.net client, whose own shortcuts open the same game.
const OPENBATTLENET: &str = "external:Battle.net:native::";

/// Whether this command starts the library entry.
fn opens_entry(args: &[String], entry: &str) -> bool {
    let [program, action, target] = args else {
        return false;
    };
    let Some(name) = Path::new(program).file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if name == "openbattlenet" {
        return action == "--play" && entry.strip_prefix(OPENBATTLENET) == Some(target);
    }
    let name = name.strip_suffix(REPLACED).unwrap_or(name);
    let own = matches!(
        name,
        "peligames" | "pelinstall" | "PeliGames" | "Pelinstall" | "peligames-native"
    ) || (name.to_ascii_lowercase().starts_with("peligames") && name.ends_with(".AppImage"));
    own && action == "--launch-game" && target == entry
}

fn shortcut_matches_text(text: &str, entry: &str) -> bool {
    let mut section = false;
    text.lines().map(str::trim).any(|line| {
        if line.starts_with('[') {
            section = line == "[Desktop Entry]";
        }
        // Entry values escape backslashes once more than the command line itself.
        section
            && line
                .strip_prefix("Exec=")
                .and_then(|command| desktop_exec_args(&command.replace(r"\\", r"\")))
                .is_some_and(|args| opens_entry(&args, entry))
    })
}

fn read_shortcut(file: &Path) -> Result<Option<String>, String> {
    if file.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
        return Ok(None);
    }
    let metadata = match fs::symlink_metadata(file) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if !metadata.is_file() || metadata.len() > SHORTCUT_LIMIT {
        return Ok(None);
    }
    let opened = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(file)
        .map_err(|e| e.to_string())?;
    let mut text = String::new();
    if let Err(error) = opened.take(SHORTCUT_LIMIT + 1).read_to_string(&mut text) {
        if error.kind() == ErrorKind::InvalidData {
            return Ok(None);
        }
        return Err(error.to_string());
    }
    Ok((text.len() as u64 <= SHORTCUT_LIMIT).then_some(text))
}

fn shortcut_icon(text: &str) -> Option<PathBuf> {
    let mut desktop_entry = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            desktop_entry = line == "[Desktop Entry]";
        } else if desktop_entry && let Some(value) = line.strip_prefix("Icon=") {
            // These are file paths, not icon theme identifiers.
            let value = value.replace(r"\\", r"\");
            let path = PathBuf::from(value);
            return path.is_absolute().then_some(path);
        }
    }
    None
}

fn shortcut_files(directories: &[PathBuf]) -> Result<BTreeSet<PathBuf>, String> {
    let mut files = BTreeSet::new();
    for directory in directories {
        let resolved = match directory.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        };
        for file in fs::read_dir(resolved).map_err(|e| e.to_string())? {
            let path = file.map_err(|e| e.to_string())?.path();
            if path.extension().is_some_and(|ext| ext == "desktop") {
                files.insert(path);
            }
        }
    }
    Ok(files)
}

/// Shortcuts deleted by `remove_at`.
#[derive(Debug, Default)]
pub struct Removed {
    pub count: usize,
    pub icons: BTreeSet<PathBuf>,
}

pub fn remove_at(directories: &[PathBuf], entries: &BTreeSet<String>) -> Result<Removed, String> {
    let mut removed = Removed::default();
    for path in shortcut_files(directories)? {
        if let Some(text) = read_shortcut(&path)?
            && entries
                .iter()
                .any(|entry| shortcut_matches_text(&text, entry))
        {
            fs::remove_file(&path).map_err(|error| error.to_string())?;
            removed.count += 1;
            removed.icons.extend(shortcut_icon(&text));
        }
    }
    Ok(removed)
}

/// Shortcuts that start exactly this library entry.
pub fn find_at(directories: &[PathBuf], entry: &str) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    for path in shortcut_files(directories)? {
        if read_shortcut(&path)?.is_some_and(|text| shortcut_matches_text(&text, entry)) {
            found.push(path);
        }
    }
    Ok(found)
}

/// Rewrites the shortcuts of this library entry where they are, keeping their files.
pub fn update_at(
    directories: &[PathBuf],
    entry: &str,
    name: &str,
    launcher: &Path,
    icon: &str,
) -> Result<usize, String> {
    let text = shortcut_text(name, entry, launcher, icon)?;
    let mut updated = 0;
    for path in find_at(directories, entry)? {
        let mut file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path)
            .map_err(|e| e.to_string())?;
        // The file may have changed since it was listed; only this entry's is replaced.
        let mut current = String::new();
        Read::by_ref(&mut file)
            .take(SHORTCUT_LIMIT + 1)
            .read_to_string(&mut current)
            .map_err(|e| e.to_string())?;
        if current.len() as u64 > SHORTCUT_LIMIT || !shortcut_matches_text(&current, entry) {
            continue;
        }
        file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        file.set_len(text.len() as u64).map_err(|e| e.to_string())?;
        updated += 1;
    }
    Ok(updated)
}

pub fn referenced_icons(directories: &[PathBuf]) -> Result<BTreeSet<PathBuf>, String> {
    let mut icons = BTreeSet::new();
    for path in shortcut_files(directories)? {
        if let Some(text) = read_shortcut(&path)? {
            icons.extend(shortcut_icon(&text));
        }
    }
    Ok(icons)
}

pub(crate) fn desktop_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

pub(crate) fn exec_arg(value: &str) -> Result<String, String> {
    if value.contains(['\0', '\n', '\r']) {
        return Err("Caminho inválido para o atalho.".into());
    }
    let mut quoted = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => quoted.push_str("\\\\\\\\"),
            '"' | '`' | '$' => {
                quoted.push_str("\\\\");
                quoted.push(ch);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(ch),
        }
    }
    quoted.push('"');
    Ok(quoted)
}

fn shortcut_text(name: &str, entry: &str, launcher: &Path, icon: &str) -> Result<String, String> {
    Ok(format!(
        "[Desktop Entry]\nVersion=1.0\nType=Application\nName={}\nComment=Executar com PeliGames\nExec={} --launch-game {}\nTerminal=false\nIcon={}\nCategories=Game;\n",
        desktop_value(name),
        exec_arg(&launcher.to_string_lossy())?,
        exec_arg(entry)?,
        desktop_value(icon),
    ))
}

/// Writes an XDG `.desktop` game launch shortcut file inside `directory`.
pub fn write_at(
    directory: &Path,
    name: &str,
    entry: &str,
    launcher: &Path,
    icon: &str,
) -> Result<PathBuf, String> {
    let text = shortcut_text(name, entry, launcher, icon)?;
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let path = directory.join(format!("peligames-{}.desktop", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| e.to_string())?;
    file.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    file.set_permissions(fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_of_one_entry_are_updated_and_removed_without_touching_others() {
        let root =
            std::env::temp_dir().join(format!("peligames-shortcuts-{}", uuid::Uuid::new_v4()));
        let desktop = root.join("Desktop");
        let write = |entry: &str| {
            write_at(&desktop, "Jogo", entry, Path::new("/old/peligames"), "icon").unwrap()
        };
        let entry = r#"peligames:one "$quoted" \ 100%"#;
        let own = write(entry);
        let other = write("peligames:two");
        let foreign = desktop.join("foreign.desktop");
        fs::write(
            &foreign,
            "[Desktop Entry]\nExec=other --launch-game peligames:one\n",
        )
        .unwrap();
        let link = desktop.join("link.desktop");
        std::os::unix::fs::symlink(&own, &link).unwrap();
        let directories = [desktop.clone(), root.join("missing")];

        assert_eq!(
            find_at(&directories, entry).unwrap(),
            std::slice::from_ref(&own)
        );
        let updated = update_at(
            &directories,
            entry,
            "Novo",
            Path::new("/new/peligames"),
            "new",
        );
        assert_eq!(updated, Ok(1));
        let text = fs::read_to_string(&own).unwrap();
        assert!(text.contains("Name=Novo\n") && text.contains("\"/new/peligames\""));
        assert!(!text.contains("/old/"));
        assert_eq!(
            find_at(&directories, entry).unwrap(),
            std::slice::from_ref(&own)
        );
        assert!(
            fs::read_to_string(&other)
                .unwrap()
                .contains("/old/peligames")
        );

        let removed = remove_at(&directories, &BTreeSet::from([entry.to_owned()])).unwrap();
        assert_eq!(removed.count, 1);
        assert!(!own.exists() && other.is_file() && foreign.is_file());
        assert!(fs::symlink_metadata(link).is_ok());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_shortcut_rewritten_by_a_desktop_editor_still_belongs_to_its_entry() {
        let text = "[Desktop Entry]\nExec=/opt/PeliGames/peligames --launch-game peligames:one\n";
        assert!(shortcut_matches_text(text, "peligames:one"));
        assert!(!shortcut_matches_text(text, "peligames:on"));
        assert!(!shortcut_matches_text(
            "[Desktop Action x]\nExec=peligames --launch-game peligames:one\n",
            "peligames:one"
        ));
        // Made while the launcher was being updated.
        let text = "[Desktop Entry]\nExec=\"/opt/peligames (deleted)\" --launch-game \"peligames:one\"\n";
        assert!(shortcut_matches_text(text, "peligames:one"));
    }

    #[test]
    fn the_shortcut_of_the_native_battle_net_counts_for_its_game() {
        let text = "[Desktop Entry]\nExec=/usr/bin/openbattlenet --play osi\n";
        assert!(shortcut_matches_text(text, "external:Battle.net:native::osi"));
        assert!(!shortcut_matches_text(text, "external:Battle.net:native::w3"));
        assert!(!shortcut_matches_text(text, "osi"));
    }
}
