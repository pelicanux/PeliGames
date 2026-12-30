//! PeliGames as a program of the Steam library, with its own artwork, so that a console opens it
//! from there in full screen. Steam only reads its shortcuts when it starts.
mod binary;
#[cfg(test)]
mod tests;

use crate::{
    external_settings::{steam_accounts, steam_processes, steam_setup},
    launch_profiles::atomic_write,
    steam_installation,
};
use binary::{Entries, Value, get, set, text};
use std::{
    fs,
    io::ErrorKind,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
};

/// What the launcher is asked for when Steam opens it.
pub const FULL_SCREEN: &str = "--full-screen";
const NAME: &str = "PeliGames";
const LIST: &str = "shortcuts";

/// The vertical cover, also shown by the launcher.
pub const COVER: &[u8] = include_bytes!("../../assets/steam/capsule.jpg");
const ICON: &str = "_icon";
/// What Steam shows: what goes in the name of the file after the program, its kind and itself.
const ARTWORK: [(&str, &str, &[u8]); 5] = [
    ("p", "jpg", COVER),
    ("", "jpg", include_bytes!("../../assets/steam/header.jpg")),
    ("_hero", "jpg", include_bytes!("../../assets/steam/hero.jpg")),
    ("_logo", "png", include_bytes!("../../assets/steam/logo.png")),
    (ICON, "png", include_bytes!("../../assets/steam/icon.png")),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// There is no Steam where somebody signed in.
    NoSteam,
    /// Only the one of Flatpak, which cannot open programs from outside.
    OnlyFlatpak,
    Absent,
    Added,
    /// It opens a PeliGames that is somewhere else.
    Outdated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Status {
    pub presence: Presence,
    /// Steam has to close and open again to take a change.
    pub steam_open: bool,
}

fn signed_in(home: &Path, flatpak: bool) -> bool {
    let login = |root: PathBuf| root.join("config/loginusers.vdf").is_file();
    steam_installation::roots(home, flatpak).into_iter().any(login)
}

/// The folder of the account in use.
fn account(home: &Path) -> Result<PathBuf, String> {
    let settings =
        steam_accounts::manual_account_configs(steam_installation::roots(home, false))?.remove(0);
    settings.parent().map(Path::to_path_buf).ok_or_else(|| "Conta Steam inválida.".into())
}

fn read(path: &Path) -> Result<Entries, String> {
    match fs::read(path) {
        Ok(bytes) if bytes.is_empty() => Ok(Vec::new()),
        Ok(bytes) => binary::parse(&bytes),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.to_string()),
    }
}

/// The shortcuts of the file, which is created with its list when it has none.
fn list(file: &mut Entries) -> Result<&mut Entries, String> {
    if get(file, LIST).is_none() {
        set(file, LIST, Value::Map(Vec::new()));
    }
    let same = |key: &[u8]| key.eq_ignore_ascii_case(LIST.as_bytes());
    match file.iter_mut().find(|(key, _)| same(key)) {
        Some((_, Value::Map(list))) => Ok(list),
        _ => Err("A lista de atalhos da Steam é inválida.".into()),
    }
}

fn quoted(command: &Path) -> Vec<u8> {
    [b"\"", command.as_os_str().as_bytes(), b"\""].concat()
}

/// Whether it opens the launcher, from wherever it is, and not one of its games.
fn is_launcher(shortcut: &Entries) -> bool {
    let field = |name| match get(shortcut, name) {
        Some(Value::Text(value)) => String::from_utf8_lossy(value).into_owned(),
        _ => String::new(),
    };
    let program = field("Exe");
    let program = Path::new(program.trim().trim_matches('"')).file_name().unwrap_or_default();
    let options = field("LaunchOptions");
    program.to_string_lossy().to_lowercase().starts_with("peligames")
        && matches!(options.trim(), "" | FULL_SCREEN)
}

fn launchers(list: &Entries) -> impl Iterator<Item = &Entries> {
    list.iter().filter_map(|(_, value)| match value {
        Value::Map(shortcut) if is_launcher(shortcut) => Some(shortcut),
        _ => None,
    })
}

fn identifier(shortcut: &Entries) -> Option<u32> {
    match get(shortcut, "appid") {
        Some(Value::Number(id)) if *id != 0 => Some(*id),
        _ => None,
    }
}

/// The number Steam gives to a program that has none, from what it opens and its name.
fn new_identifier(command: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in command.iter().chain(NAME.as_bytes()) {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc | 0x8000_0000
}

pub fn status(home: &Path, command: &Path) -> Result<Status, String> {
    let presence = if signed_in(home, false) {
        let mut file = read(&account(home)?.join("shortcuts.vdf"))?;
        match launchers(list(&mut file)?).next() {
            Some(shortcut) if opens(shortcut, command) => Presence::Added,
            Some(_) => Presence::Outdated,
            None => Presence::Absent,
        }
    } else if signed_in(home, true) {
        Presence::OnlyFlatpak
    } else {
        Presence::NoSteam
    };
    let steam_open = !steam_processes::clients(Path::new("/proc"), false)?.is_empty();
    Ok(Status { presence, steam_open })
}

fn opens(shortcut: &Entries, command: &Path) -> bool {
    get(shortcut, "Exe") == Some(&text(quoted(command)))
        && get(shortcut, "LaunchOptions") == Some(&text(FULL_SCREEN))
}

/// Adds the launcher, or corrects what is there, and opens Steam again if it was open.
pub fn add(home: &Path, command: &Path) -> Result<(), String> {
    let account = account(home)?;
    steam_setup::while_closed(false, || write_added(&account, command)).map(drop)
}

pub fn remove(home: &Path) -> Result<(), String> {
    let account = account(home)?;
    steam_setup::while_closed(false, || write_removed(&account)).map(drop)
}

fn write_added(account: &Path, command: &Path) -> Result<(), String> {
    let path = account.join("shortcuts.vdf");
    let mut file = read(&path)?;
    let list = list(&mut file)?;
    let program = quoted(command);
    let id =
        launchers(list).next().and_then(identifier).unwrap_or_else(|| new_identifier(&program));

    let grid = account.join("grid");
    fs::create_dir_all(&grid).map_err(|error| error.to_string())?;
    // Another picture with the same name and a different extension could win.
    remove_artwork(&grid, id)?;
    for (place, kind, picture) in ARTWORK {
        atomic_write(&grid.join(format!("{id}{place}.{kind}")), picture, 0o644)?;
    }
    let icon = grid.join(format!("{id}{ICON}.png"));

    let place = list.iter_mut().find_map(|(_, value)| match value {
        Value::Map(shortcut) if is_launcher(shortcut) => Some(shortcut),
        _ => None,
    });
    let shortcut = match place {
        Some(shortcut) => shortcut,
        None => {
            let next = list.len().to_string().into_bytes();
            list.push((next, Value::Map(blank())));
            match list.last_mut() {
                Some((_, Value::Map(shortcut))) => shortcut,
                _ => return Err("A lista de atalhos da Steam é inválida.".into()),
            }
        }
    };
    set(shortcut, "appid", Value::Number(id));
    set(shortcut, "Exe", text(&program));
    let folder = command.parent().unwrap_or(Path::new("/"));
    set(shortcut, "StartDir", text(quoted(folder)));
    set(shortcut, "icon", text(icon.as_os_str().as_bytes()));
    set(shortcut, "LaunchOptions", text(FULL_SCREEN));
    save(&path, &file)
}

/// The fields Steam writes for a program it was given, in its order.
fn blank() -> Entries {
    let mut fields: Entries =
        vec![(b"appid".to_vec(), Value::Number(0)), (b"AppName".to_vec(), text(NAME))];
    let mut add = |names: &[&str], value: Value| {
        fields.extend(names.iter().map(|name| (name.as_bytes().to_vec(), value.clone())));
    };
    add(&["Exe", "StartDir", "icon", "ShortcutPath", "LaunchOptions"], text(""));
    add(&["IsHidden"], Value::Number(0));
    add(&["AllowDesktopConfig", "AllowOverlay"], Value::Number(1));
    add(&["OpenVR", "Devkit"], Value::Number(0));
    add(&["DevkitGameID"], text(""));
    add(&["DevkitOverrideAppID", "LastPlayTime"], Value::Number(0));
    add(&["FlatpakAppID"], text(""));
    add(&["tags"], Value::Map(Vec::new()));
    fields
}

fn write_removed(account: &Path) -> Result<(), String> {
    let path = account.join("shortcuts.vdf");
    let mut file = read(&path)?;
    let list = list(&mut file)?;
    let ids: Vec<u32> = launchers(list).filter_map(identifier).collect();
    list.retain(|(_, value)| !matches!(value, Value::Map(shortcut) if is_launcher(shortcut)));
    for (index, (name, _)) in list.iter_mut().enumerate() {
        *name = index.to_string().into_bytes();
    }
    save(&path, &file)?;
    for id in ids {
        remove_artwork(&account.join("grid"), id)?;
    }
    Ok(())
}

/// Steam may have kept pictures chosen by the person for the same places.
fn remove_artwork(grid: &Path, id: u32) -> Result<(), String> {
    for (place, _, _) in ARTWORK {
        for kind in ["png", "jpg"] {
            match fs::remove_file(grid.join(format!("{id}{place}.{kind}"))) {
                Err(error) if error.kind() != ErrorKind::NotFound => return Err(error.to_string()),
                _ => {}
            }
        }
    }
    Ok(())
}

/// The previous file stays beside the new one.
fn save(path: &Path, file: &Entries) -> Result<(), String> {
    if let Ok(before) = fs::read(path) {
        atomic_write(&path.with_file_name("shortcuts.vdf.peligames-backup"), &before, 0o644)?;
    }
    atomic_write(path, &binary::write(file), 0o644)
}
