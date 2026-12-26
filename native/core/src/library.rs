use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
pub struct GameInfo {
    pub name: String,
    pub path: String,
    pub app_id: Option<String>,
    pub cover_url: Option<String>,
    pub launcher: String,
}
