//! What a `native-launch` integration may know, and choose, about how the selected game opens.
//! Unlike the rest of the contract, unknown fields are ignored: a package built today keeps
//! opening when a newer launcher tells it more.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

/// Whether the game opens through the integration, and the integration's own settings for it.
/// An action asks for a change by answering `{"launch":{"selection":{"enabled":…,"data":{…}}}}`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Selection {
    pub enabled: bool,
    pub data: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Launch {
    /// The launcher can save a selection for this game.
    pub supported: bool,
    /// What was last saved for this game; turning it off keeps the settings.
    pub selection: Option<Selection>,
    /// Folder of the game's executable, to read. Writing there needs `game-files`.
    pub directory: Option<PathBuf>,
    pub flatpak: bool,
    pub gamescope: bool,
    pub monitoring: bool,
    /// Launch options turned on for this game, by identifier.
    pub options: Vec<String>,
    /// Names of the other integrations of the same category turned on for this game.
    /// Turning this one on turns them off.
    pub competing: Vec<String>,
    pub executable: Executable,
    pub graphics_devices: Vec<GraphicsDevice>,
    pub steam_libraries: Vec<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Executable {
    /// 32 or 64, when the file tells.
    pub bits: Option<u8>,
    pub windows: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GraphicsDevice {
    pub name: String,
    pub pci_address: String,
}

#[cfg(test)]
mod tests {
    use super::super::Context;
    use super::*;
    use serde_json::json;

    #[test]
    fn a_context_without_launch_facts_is_the_one_older_packages_accept() {
        let plain = serde_json::to_value(Context::default()).unwrap();
        assert!(plain.get("launch").is_none());
        assert!(plain.get("running").is_none());
        let old = json!({"language":"en","directory":null,"native_game":false});
        assert!(serde_json::from_value::<Context>(old).unwrap().launch.is_none());
    }

    #[test]
    fn launch_facts_survive_the_trip_and_ignore_what_a_newer_launcher_adds() {
        let launch = Launch {
            supported: true,
            selection: Some(Selection {
                enabled: true,
                data: json!({"multiplier": 2}),
            }),
            directory: Some("/games/with space".into()),
            competing: vec!["Other".into()],
            executable: Executable {
                bits: Some(64),
                windows: true,
            },
            ..Default::default()
        };
        let mut value = serde_json::to_value(Context {
            launch: Some(launch.clone()),
            ..Default::default()
        })
        .unwrap();
        value["launch"]["from_the_future"] = json!(true);
        value["launch"]["executable"]["also_new"] = json!(1);
        let read: Context = serde_json::from_value(value).unwrap();
        assert_eq!(read.launch, Some(launch));

        let empty: Context =
            serde_json::from_value(json!({"language":"en","directory":null,"native_game":false,"launch":{}}))
                .unwrap();
        assert_eq!(empty.launch, Some(Launch::default()));
    }
}
