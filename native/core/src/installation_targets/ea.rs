//! Games of the EA app. Each one leaves its folder in the registry when its installation ends, and
//! has in it a file with its names and the numbers that open it.
use super::{
    Shortcut, read,
    stores::{self, Registry, StoreGame, folder},
};
use std::path::{Path, PathBuf};

const DATA: &str = "__Installer/installerdata.xml";

pub(super) fn launcher(prefix: &Path) -> Option<PathBuf> {
    stores::launcher(prefix, "ea-app")
}

pub(super) fn games(prefix: &Path, program: &Path, registry: &Registry) -> Vec<StoreGame> {
    let mut games: Vec<StoreGame> = Vec::new();
    for (_, value) in registry.values("Install Dir") {
        let Some(folder) = folder(prefix, &value) else { continue };
        // The 32-bit programs see the same value in another section.
        if games.iter().any(|game| game.folder == folder) {
            continue;
        }
        let file = folder.join(DATA);
        let Some(data) = read(&file, 4 * 1024 * 1024) else { continue };
        let data = text(&data);
        let ids: Vec<_> = elements(&data, "contentID")
            .map(|(_, id)| id)
            .filter(|id| {
                !id.is_empty()
                    && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c))
            })
            .collect();
        let Some(first) = ids.first().cloned() else { continue };
        games.push(StoreGame {
            shortcut: Shortcut {
                file,
                label: title(&data).unwrap_or_else(|| {
                    folder.file_name().unwrap_or_default().to_string_lossy().into_owned()
                }),
                target: Some(program.into()),
                arguments: vec![format!(
                    "origin2://game/launch?offerIds={}&autoDownload=1",
                    ids.join(",")
                )],
                url: None,
                icon: None,
            },
            folder,
            mark: first,
        });
    }
    games
}

/// Older games have it in UTF-16.
fn text(bytes: &[u8]) -> String {
    match bytes {
        [0xff, 0xfe, rest @ ..] => {
            let units: Vec<_> =
                rest.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
            String::from_utf16_lossy(&units)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// The name in English, which is the one that covers are found by.
fn title(data: &str) -> Option<String> {
    let mut names = elements(data, "gameTitle").chain(elements(data, "title"));
    let first = names.next()?;
    let english = |(attributes, _): &(&str, String)| attributes.contains("en_US");
    let name = if english(&first) { first.1 } else { names.find(english).unwrap_or(first).1 };
    // The covers are called without the marks.
    let name: String = name.chars().filter(|c| !"™®©".contains(*c)).take(120).collect();
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

/// The attributes and the text of each `<name>` without elements inside.
fn elements<'a>(data: &'a str, name: &str) -> impl Iterator<Item = (&'a str, String)> + use<'a> {
    let (open, close) = (format!("<{name}"), format!("</{name}>"));
    let mut rest = data;
    std::iter::from_fn(move || {
        loop {
            rest = &rest[rest.find(&open)? + open.len()..];
            if !rest.starts_with(|c: char| c == '>' || c.is_ascii_whitespace()) {
                continue;
            }
            let (attributes, body) = rest.split_once('>')?;
            if attributes.ends_with('/') {
                continue;
            }
            let (value, after) = body.split_once(close.as_str())?;
            rest = after;
            return Some((attributes, plain(value)));
        }
    })
}

fn plain(value: &str) -> String {
    let value = value.trim();
    let value =
        value.strip_prefix("<![CDATA[").and_then(|v| v.strip_suffix("]]>")).unwrap_or(value);
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")]
        .iter()
        .fold(value.to_owned(), |text, (code, character)| text.replace(code, character))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_the_installed_games_by_their_english_name() {
        let root = tempfile_dir();
        let games_folder = root.join("drive_c/Program Files/EA Games");
        let data = r#"<?xml version="1.0"?><DiPManifest version="4.0"><contentIDs>
            <contentID>16115019</contentID><contentID>194814</contentID></contentIDs>
            <gameTitles><gameTitle locale="de_DE">Titel</gameTitle>
            <gameTitle locale="en_US">Plants &amp; Zombies™ 2</gameTitle></gameTitles></DiPManifest>"#;
        fs::create_dir_all(games_folder.join("PvZ/__Installer")).unwrap();
        fs::write(games_folder.join("PvZ").join(DATA), data).unwrap();
        fs::create_dir_all(games_folder.join("Downloading")).unwrap();
        let registry = Registry::of(
            "[Software\\\\EA Games\\\\PvZ] 1\n\"Install Dir\"=\"C:\\\\Program Files\\\\EA Games\\\\PvZ\\\\\"\n\
             [Software\\\\Wow6432Node\\\\EA Games\\\\PvZ] 1\n\"Install Dir\"=\"C:\\\\Program Files\\\\EA Games\\\\PvZ\\\\\"\n\
             [Software\\\\EA Games\\\\Other] 1\n\"Install Dir\"=\"C:\\\\Program Files\\\\EA Games\\\\Downloading\"\n",
        );
        let found = games(&root, Path::new("/ea/EALauncher.exe"), &registry);
        assert_eq!(found.len(), 1);
        let game = &found[0].shortcut;
        assert_eq!(game.label, "Plants & Zombies 2");
        assert_eq!(
            game.arguments,
            ["origin2://game/launch?offerIds=16115019,194814&autoDownload=1"]
        );
        fs::remove_dir_all(root).unwrap();
    }

    fn tempfile_dir() -> PathBuf {
        let root = std::env::temp_dir().join(format!("peligames-ea-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        root.canonicalize().unwrap()
    }
}
