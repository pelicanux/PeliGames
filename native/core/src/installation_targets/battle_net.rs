//! Games the Windows Battle.net installed in a prefix, from the record its agent keeps: a
//! shortcut exists only for those the person asked one for.
use super::{Shortcut, child, installed_executable_score, read};
use crate::{battle_net, game_installation::is_helper_name};
use std::{
    fs,
    path::{Path, PathBuf},
};

const RECORD: &str = "drive_c/ProgramData/Battle.net/Agent/product.db";
const PROGRAM: &str = "drive_c/Program Files (x86)/Battle.net/Battle.net.exe";

/// Leaves out the games that one of the `known` shortcuts opens.
pub fn battle_net_games(prefix: &Path, known: &[Shortcut]) -> Vec<Shortcut> {
    let program = prefix.join(PROGRAM);
    if !program.is_file() {
        return Vec::new();
    }
    let record = prefix.join(RECORD);
    let mut games = Vec::new();
    for install in installs(&read(&record, 16 * 1024 * 1024).unwrap_or_default()) {
        let Some(folder) = folder(prefix, &install.path) else { continue };
        let code = battle_net::launch_code(&install.product);
        let opens = |shortcut: &Shortcut| {
            shortcut.icon.as_ref().is_some_and(|icon| icon.starts_with(&folder))
                || code.is_some_and(|code| shortcut.arguments.iter().any(|argument| argument.contains(&format!("launch {code}"))))
        };
        if known.iter().any(opens) {
            continue;
        }
        let label = battle_net::title(&install.product).map(str::to_owned).unwrap_or_else(|| {
            folder.file_name().unwrap_or_default().to_string_lossy().into_owned()
        });
        let arguments = match code {
            Some(code) => vec![format!("--exec=launch {code}")],
            // The page of the game, as its own launcher does: the person presses Play there.
            None => vec![
                format!("--game={}", install.uid),
                format!("--gamepath={}", install.path),
                format!("--productcode={}", install.product),
            ],
        };
        games.push(Shortcut {
            // The record has no file for each game.
            file: record.join(&install.product),
            icon: main_program(&folder, &label),
            label,
            target: Some(program.clone()),
            arguments,
            url: None,
        });
    }
    games
}

fn main_program(folder: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
                && !is_helper_name(path)
                && !path.to_string_lossy().ends_with("Error.exe")
        })
        .max_by_key(|path| {
            let size = fs::metadata(path).map_or(0, |meta| meta.len());
            (installed_executable_score(path, name, 0, None), size)
        })
}

/// The folder that Windows calls `value`, on any of the drives of the prefix.
fn folder(prefix: &Path, value: &str) -> Option<PathBuf> {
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

struct Install {
    uid: String,
    product: String,
    path: String,
}

/// The games that can be played already, of a record in Protocol Buffers.
fn installs(record: &[u8]) -> Vec<Install> {
    messages(record, 1)
        .filter_map(|install| {
            let text = |message, number| {
                String::from_utf8(messages(message, number).next()?.to_vec()).ok()
            };
            let product = text(install, 2)?;
            // The launcher and its agent are in the record too.
            if !battle_net::is_product(&product) || ["agent", "bna"].contains(&product.as_str()) {
                return None;
            }
            let state = messages(messages(install, 4).next()?, 1).next()?;
            let playable = fields(state).any(|field| matches!(field, (2, Field::Number(1))));
            playable.then_some(())?;
            Some(Install {
                uid: text(install, 1).filter(|uid| battle_net::is_product(uid))?,
                path: text(messages(install, 3).next()?, 1)?,
                product,
            })
        })
        .collect()
}

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
    Other,
}

fn messages(message: &[u8], wanted: u64) -> impl Iterator<Item = &[u8]> {
    fields(message).filter_map(move |(number, field)| match field {
        Field::Bytes(bytes) if number == wanted => Some(bytes),
        _ => None,
    })
}

/// The numbered fields of a message, up to the first that is damaged.
fn fields(mut rest: &[u8]) -> impl Iterator<Item = (u64, Field<'_>)> {
    std::iter::from_fn(move || {
        let key = varint(&mut rest)?;
        let field = match key & 7 {
            0 => Field::Number(varint(&mut rest)?),
            1 => rest.split_off(..8).map(|_| Field::Other)?,
            2 => {
                let size = usize::try_from(varint(&mut rest)?).ok()?;
                Field::Bytes(rest.split_off(..size)?)
            }
            5 => rest.split_off(..4).map(|_| Field::Other)?,
            _ => return None,
        };
        Some((key >> 3, field))
    })
}

fn varint(rest: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for shift in (0..64).step_by(7) {
        let byte = *rest.split_off_first()?;
        value |= u64::from(byte & 127) << shift;
        if byte & 128 == 0 {
            return Some(value);
        }
    }
    None
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn message(number: u8, bytes: &[u8]) -> Vec<u8> {
        let mut out = vec![number << 3 | 2, bytes.len() as u8 & 127 | 128, (bytes.len() >> 7) as u8];
        out.extend(bytes);
        out
    }

    fn install(uid: &str, product: &str, path: &str, playable: u8) -> Vec<u8> {
        let state = message(1, &[8, 1, 16, playable]);
        let settings = message(1, path.as_bytes());
        message(
            1,
            &[
                message(1, uid.as_bytes()),
                message(2, product.as_bytes()),
                message(3, &settings),
                message(4, &state),
            ]
            .concat(),
        )
    }

    pub(crate) fn fixture(prefix: &Path) {
        let program = |path: PathBuf| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "MZ").unwrap();
        };
        program(prefix.join(PROGRAM));
        for path in ["Diablo IV/Diablo IV.exe", "Diablo IV/BlizzardError.exe", "Overwatch/Overwatch.exe", "Hearthstone/Hearthstone.exe"] {
            program(prefix.join("drive_c/Program Files (x86)").join(path));
        }
        program(prefix.join("games/Warcraft II/Warcraft II.exe"));
        fs::create_dir_all(prefix.join("dosdevices")).unwrap();
        std::os::unix::fs::symlink("../games", prefix.join("dosdevices/d:")).unwrap();
        let record = [
            install("battle.net", "bna", "C:/Program Files (x86)/Battle.net", 1),
            install("fenris", "fenris", "C:/program files (x86)/Diablo IV", 1),
            install("prometheus", "pro", "C:/Program Files (x86)/Overwatch", 0),
            install("hs_beta", "hsb", "C:/Program Files (x86)/Hearthstone", 1),
            install("w2r", "w2r", "D:\\Warcraft II", 1),
            install("s2", "s2", "C:/Program Files (x86)/Removed", 1),
            install("osi", "osi", "Z:/", 1),
        ];
        fs::create_dir_all(prefix.join(RECORD).parent().unwrap()).unwrap();
        fs::write(prefix.join(RECORD), record.concat()).unwrap();
    }

    #[test]
    fn finds_the_games_that_can_be_played_and_have_no_shortcut() {
        let prefix = std::env::temp_dir().join(format!("peligames-bnet-{}", uuid::Uuid::new_v4()));
        assert!(battle_net_games(&prefix, &[]).is_empty());
        fixture(&prefix);
        let shortcut = Shortcut {
            file: prefix.join("Hearthstone.lnk"),
            label: "Hearthstone".into(),
            target: Some(prefix.join(PROGRAM)),
            arguments: vec!["--exec=launch WTCG".into()],
            url: None,
            icon: None,
        };
        let games = battle_net_games(&prefix, &[shortcut]);
        let labels: Vec<_> = games.iter().map(|game| game.label.as_str()).collect();
        assert_eq!(labels, ["Diablo IV", "Warcraft II: Remastered"]);
        assert_eq!(games[0].arguments, ["--exec=launch Fen"]);
        assert!(games[0].icon.as_ref().unwrap().ends_with("Diablo IV/Diablo IV.exe"));
        assert_eq!(games[1].arguments, ["--game=w2r", "--gamepath=D:\\Warcraft II", "--productcode=w2r"]);
        assert_ne!(games[0].file, games[1].file);

        // A record cut in the middle keeps what was read.
        let record = fs::read(prefix.join(RECORD)).unwrap();
        for size in 0..record.len() {
            fs::write(prefix.join(RECORD), &record[..size]).unwrap();
            assert!(battle_net_games(&prefix, &[]).len() <= 3);
        }
        fs::remove_dir_all(prefix).unwrap();
    }
}
