//! What the add-on remembers between uses.
use serde::{Deserialize, Serialize};
use std::{fs, io::ErrorKind, path::Path};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub style: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: "casual".into(),
        }
    }
}

impl Settings {
    /// A damaged file is reported instead of being replaced by the defaults.
    pub fn load(folder: &Path) -> Result<Self, String> {
        match fs::read(folder.join("settings.json")) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error.to_string()),
        }
    }

    pub fn save(&self, folder: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|error| error.to_string())?;
        // Written beside the file first, so that an interruption never leaves half of it.
        let unfinished = folder.join("settings.json.tmp");
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(&unfinished, bytes))
            .and_then(|()| fs::rename(&unfinished, folder.join("settings.json")))
            .map_err(|error| error.to_string())
    }
}
