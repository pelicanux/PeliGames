//! Stable per-game view state stored with the native desktop preferences.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkspaceSnapshot {
    pub opened: Vec<String>,
    pub selected: String,
}
