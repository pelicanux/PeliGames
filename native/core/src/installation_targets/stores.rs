//! Games that the launchers of the stores installed in a prefix, from the records each one keeps:
//! they may have no shortcut.
use super::{Shortcut, battle_net, child, ea, epic, read, reg_string, ubisoft};
use std::path::{Path, PathBuf};

pub struct StoreGame {
    /// How it is opened. Its file is the identity of the game: it stays the same while the game is
    /// installed.
    pub shortcut: Shortcut,
    pub folder: PathBuf,
    /// What a Windows shortcut of the same game has in its address or arguments.
    pub(super) mark: String,
}

impl StoreGame {
    /// Whether a shortcut that somebody asked the launcher for opens this game.
    pub fn is_opened_by(&self, shortcut: &Shortcut) -> bool {
        let inside = |path: &Option<PathBuf>| {
            path.as_ref().is_some_and(|path| path.starts_with(&self.folder))
        };
        let marked = |text: &String| !self.mark.is_empty() && text.contains(&self.mark);
        inside(&shortcut.icon)
            || inside(&shortcut.target)
            || shortcut.url.as_ref().is_some_and(marked)
            || shortcut.arguments.iter().any(marked)
    }
}

/// The games of every store that has its launcher in `prefix`.
pub fn store_games(prefix: &Path) -> Vec<StoreGame> {
    let mut games = epic::games(prefix);
    games.extend(battle_net::games(prefix));
    let (ea, ubisoft) = (ea::launcher(prefix), ubisoft::launcher(prefix));
    if ea.is_some() || ubisoft.is_some() {
        let registry = Registry::read(prefix);
        games.extend(ea.into_iter().flat_map(|program| ea::games(prefix, &program, &registry)));
        let of_ubisoft = |program: PathBuf| ubisoft::games(prefix, &program, &registry);
        games.extend(ubisoft.into_iter().flat_map(of_ubisoft));
    }
    games
}

/// The program of the launcher `id`, as its recipe finds it.
pub(super) fn launcher(prefix: &Path, id: &str) -> Option<PathBuf> {
    crate::game_installation::find_launcher_recipe(id).ok()?.executable.find(prefix)
}

/// The registry of the whole computer, as Wine keeps it in the prefix.
pub(super) struct Registry(String);

impl Registry {
    fn read(prefix: &Path) -> Self {
        let bytes = read(&prefix.join("system.reg"), 64 * 1024 * 1024).unwrap_or_default();
        Self(String::from_utf8_lossy(&bytes).into_owned())
    }

    #[cfg(test)]
    pub(super) fn of(text: &str) -> Self {
        Self(text.into())
    }

    /// The sections that have a value called `name`, ignoring case, and what it says.
    pub(super) fn values(&self, name: &str) -> impl Iterator<Item = (&str, String)> {
        let mut section = "";
        self.0.lines().filter_map(move |line| {
            if let Some(rest) = line.strip_prefix('[') {
                section = rest.split_once(']').map_or("", |(name, _)| name);
                return None;
            }
            let (key, value) = line.split_once('=')?;
            let key = key.trim().trim_matches('"');
            key.eq_ignore_ascii_case(name).then(|| Some((section, reg_string(value)?)))?
        })
    }
}

/// The folder that Windows calls `value`, on any of the drives of the prefix.
pub(super) fn folder(prefix: &Path, value: &str) -> Option<PathBuf> {
    let value = value.replace('\\', "/");
    let (drive, rest) = value.split_once(":/")?;
    if drive.len() != 1 || !drive.as_bytes()[0].is_ascii_alphabetic() || rest.contains('\0') {
        return None;
    }
    let mut path = match drive.to_ascii_lowercase().as_str() {
        "c" => prefix.join("drive_c"),
        drive => prefix.join(format!("dosdevices/{drive}:")),
    };
    let parts = || rest.split('/').filter(|part| !part.is_empty() && *part != ".");
    // Never a whole drive.
    parts().next()?;
    for part in parts() {
        path = child(&path, part)?;
    }
    let path = path.canonicalize().ok()?;
    path.is_dir().then_some(path)
}
