//! The last answer of the origin, kept so that a screen opens knowing it without a network.
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const LIMIT: u64 = 64 * 1024;
/// A screen that opens does not ask again before this many seconds.
const VALIDITY: u64 = 6 * 60 * 60;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    /// When the origin answered, in seconds since 1970.
    pub checked: u64,
    /// The newest version of each component, by a name that the add-on chooses.
    pub latest: BTreeMap<String, String>,
}

pub(super) fn now() -> u64 {
    let elapsed = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed.unwrap_or_default().as_secs()
}

impl Versions {
    /// An answer that has just arrived.
    pub fn answered(latest: impl IntoIterator<Item = (String, String)>) -> Self {
        Self {
            checked: now(),
            latest: latest.into_iter().collect(),
        }
    }

    /// `None` when the origin was never asked or the file is not usable: asking again solves it.
    pub fn read(file: &Path) -> Option<Self> {
        if fs::metadata(file).ok()?.len() > LIMIT {
            return None;
        }
        serde_json::from_slice(&fs::read(file).ok()?).ok()
    }

    /// Replaces the file only when the new one is complete.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let temporary = file.with_extension(format!("{}.tmp", std::process::id()));
        let saved = serde_json::to_vec_pretty(self)
            .map_err(io::Error::from)
            .and_then(|text| fs::write(&temporary, text))
            .and_then(|()| fs::rename(&temporary, file));
        if saved.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        saved
    }

    /// Recent enough for a screen that opens. A date in the future means a changed clock.
    pub fn is_recent(&self) -> bool {
        now()
            .checked_sub(self.checked)
            .is_some_and(|age| age < VALIDITY)
    }
}
