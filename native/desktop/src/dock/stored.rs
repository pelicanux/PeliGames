//! The dock as it is written. Launchers that do not know the community refuse the whole file when
//! it is among the entries, so its place goes beside them, and so does the light icon.
use super::{App, Entry, Group, LauncherIcon, Position, Preferences};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Place {
    /// Written by a launcher that did not have it.
    #[default]
    Unknown,
    Unpinned,
    At(usize),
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
    #[serde(default)]
    social: Place,
    layout_version: u8,
}

impl Default for Stored {
    fn default() -> Self {
        Preferences::default().into()
    }
}

/// First in its group, or before the other ways to talk, or at the end.
fn first_place(entries: &[Entry]) -> usize {
    let group = entries.iter().position(|entry| *entry == Entry::Group(Group::Community));
    let talk = [Entry::App(App::Discord), Entry::App(App::Matrix)];
    group
        .map(|group| group + 1)
        .or_else(|| entries.iter().position(|entry| talk.contains(entry)))
        .unwrap_or(entries.len())
}

impl From<Preferences> for Stored {
    fn from(dock: Preferences) -> Self {
        let mut entries = dock.entries;
        let social = entries.iter().position(|entry| *entry == Entry::App(App::Social));
        entries.retain(|entry| *entry != Entry::App(App::Social));
        let light_icon = dock.launcher_icon == LauncherIcon::PeliGamesLight;
        Self {
            position: dock.position,
            locked: dock.locked,
            hover_expand: dock.hover_expand,
            launcher_icon: if light_icon { LauncherIcon::PeliGames } else { dock.launcher_icon },
            light_icon,
            icon_size: dock.icon_size,
            entries,
            social: social.map_or(Place::Unpinned, Place::At),
            layout_version: dock.layout_version,
        }
    }
}

impl From<Stored> for Preferences {
    fn from(stored: Stored) -> Self {
        let mut entries = stored.entries;
        let place = match stored.social {
            Place::Unknown => Some(first_place(&entries)),
            Place::Unpinned => None,
            Place::At(place) => Some(place.min(entries.len())),
        };
        if let Some(place) = place {
            entries.insert(place, Entry::App(App::Social));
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
    fn a_dock_from_before_the_community_receives_it() {
        let mut old = serde_json::to_value(Preferences::default()).unwrap();
        old.as_object_mut().unwrap().remove("social");
        assert_eq!(read(old), Preferences::default());
        let arranged = json!({ "entries": [{ "app": "library" }, { "app": "matrix" }] });
        let places = [App::Library, App::Social, App::Matrix].map(Entry::App);
        assert_eq!(read(arranged).entries, places);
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
    fn its_place_is_kept_away_from_the_entries() {
        let mut dock = Preferences::default();
        dock.place(App::Social, 1);
        let written = serde_json::to_value(&dock).unwrap();
        assert!(!written["entries"].to_string().contains("social"));
        assert_eq!(read(written), dock);
        dock.entries.retain(|entry| *entry != Entry::App(App::Social));
        assert_eq!(read(serde_json::to_value(&dock).unwrap()), dock, "it was taken out");
    }
}
