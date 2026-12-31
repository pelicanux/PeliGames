//! The dock as it is written. Older launchers refuse the whole file when they do not know the
//! light icon or the trophy room, so both go beside the others.
use super::{App, Entry, LauncherIcon, Position, Preferences};
use serde::{Deserialize, Serialize};

const TROPHIES: Entry = Entry::App(App::Trophies);

/// The place of the trophy room among the entries, if it is pinned.
#[derive(Serialize, Deserialize)]
struct Trophies {
    at: Option<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Stored {
    position: Position,
    locked: bool,
    hover_expand: bool,
    launcher_icon: LauncherIcon,
    #[serde(default)]
    light_icon: bool,
    icon_size: u8,
    entries: Vec<Entry>,
    /// `None` in a dock from before the room, which gets it beside the Add-on Hub.
    #[serde(default)]
    trophies: Option<Trophies>,
    layout_version: u8,
}

impl Default for Stored {
    fn default() -> Self {
        Preferences::default().into()
    }
}

impl From<Preferences> for Stored {
    fn from(dock: Preferences) -> Self {
        let light_icon = dock.launcher_icon == LauncherIcon::PeliGamesLight;
        let mut entries = dock.entries;
        let at = entries.iter().position(|entry| *entry == TROPHIES);
        entries.retain(|entry| *entry != TROPHIES);
        Self {
            position: dock.position,
            locked: dock.locked,
            hover_expand: dock.hover_expand,
            launcher_icon: if light_icon { LauncherIcon::PeliGames } else { dock.launcher_icon },
            light_icon,
            icon_size: dock.icon_size,
            entries,
            trophies: Some(Trophies { at }),
            layout_version: dock.layout_version,
        }
    }
}

impl From<Stored> for Preferences {
    fn from(stored: Stored) -> Self {
        let mut entries = stored.entries;
        entries.retain(|entry| *entry != TROPHIES);
        let hub = || entries.iter().position(|entry| *entry == Entry::App(App::Hub));
        let at = stored.trophies.map_or_else(|| hub().map(|hub| hub + 1), |trophies| trophies.at);
        if let Some(at) = at {
            entries.insert(at.min(entries.len()), TROPHIES);
        }
        Self {
            position: stored.position,
            locked: stored.locked,
            hover_expand: stored.hover_expand,
            launcher_icon: match stored.launcher_icon {
                LauncherIcon::PeliGames if stored.light_icon => LauncherIcon::PeliGamesLight,
                icon => icon,
            },
            icon_size: stored.icon_size,
            entries,
            layout_version: stored.layout_version,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn read(value: Value) -> Preferences {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_dock_that_had_the_community_goes_on_without_it() {
        let old = json!({ "entries": [{ "app": "library" }, { "app": "matrix" }], "social": { "at": 1 } });
        assert_eq!(read(old).entries, [App::Library, App::Matrix].map(Entry::App));
        assert_eq!(read(json!({})), Preferences::default());
    }

    #[test]
    fn the_light_icon_is_kept_where_older_launchers_do_not_look() {
        let dock =
            Preferences { launcher_icon: LauncherIcon::PeliGamesLight, ..Default::default() };
        let written = serde_json::to_value(&dock).unwrap();
        assert_eq!(written["launcher_icon"], json!(LauncherIcon::PeliGames));
        assert_eq!(read(written), dock);
    }

    #[test]
    fn the_trophy_room_comes_once_and_stays_where_the_person_left_it() {
        let hub = json!({ "app": "hub" });
        let old = json!({ "entries": [hub, { "app": "matrix" }] });
        let mut dock = read(old);
        assert_eq!(dock.entries, [App::Hub, App::Trophies, App::Matrix].map(Entry::App));
        let written = serde_json::to_value(&dock).unwrap();
        assert_eq!(written["entries"], json!([hub, { "app": "matrix" }]), "older launchers read it");
        assert_eq!(read(written), dock);
        dock.entries.retain(|entry| *entry != TROPHIES);
        assert_eq!(read(serde_json::to_value(&dock).unwrap()), dock);
    }
}
