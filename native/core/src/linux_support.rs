//! How well a game works on Linux: what the store of Steam tested and what people told ProtonDB.
use crate::{game_info_cache, paths::layout, store_artwork};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::HashMap,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const CACHE: &str = "linux_support_cache.json";
/// An answer is asked again after this.
const KEEP_SECONDS: u64 = 3 * 24 * 60 * 60;

/// What the people who played the game told, from the best to the worst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    Platinum,
    Gold,
    Silver,
    Bronze,
    Borked,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reports {
    /// Absent while there are too few reports for one.
    pub tier: Option<Tier>,
    /// Of the latest reports only.
    pub trending: Option<Tier>,
    pub total: u64,
}

/// The result of the tests of Valve in one of its devices.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rating {
    Unsupported,
    Playable,
    Verified,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinuxSupport {
    pub app_id: u32,
    /// The game came from another store and was found in Steam by its name.
    pub by_name: bool,
    /// The store has a version made for Linux.
    pub native: bool,
    pub deck: Option<Rating>,
    pub machine: Option<Rating>,
    /// Whether it opens in SteamOS, in any computer.
    pub steamos: Option<bool>,
    pub reports: Option<Reports>,
}

impl LinuxSupport {
    /// The page where people tell how the game went.
    pub fn reports_url(&self) -> String {
        format!("https://www.protondb.com/app/{}", self.app_id)
    }

    fn from_store(item: &Value, by_name: bool) -> Option<Self> {
        if item["success"].as_u64() != Some(1) {
            return None;
        }
        let platforms = &item["platforms"];
        let rating = |key: &str| match platforms[key].as_u64() {
            Some(1) => Some(Rating::Unsupported),
            Some(2) => Some(Rating::Playable),
            Some(3) => Some(Rating::Verified),
            _ => None,
        };
        Some(Self {
            app_id: u32::try_from(item["appid"].as_u64()?).ok()?,
            by_name,
            native: platforms["steamos_linux"] == true,
            deck: rating("steam_deck_compat_category"),
            machine: rating("steam_machine_compat_category"),
            steamos: rating("steam_os_compat_category").map(|rating| rating != Rating::Unsupported),
            reports: None,
        })
    }
}

fn read<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}

impl Reports {
    fn read(answer: &Value) -> Option<Self> {
        let total = answer["total"].as_u64().filter(|total| *total > 0)?;
        Some(Self { tier: read(&answer["tier"]), trending: read(&answer["trendingTier"]), total })
    }
}

/// `None` in `support` is a game that Steam does not have.
#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    checked: u64,
    support: Option<LinuxSupport>,
}

type Cache = HashMap<String, Entry>;

fn load(root: &Path) -> Cache {
    std::fs::read(layout::join(root, CACHE))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(root: &Path, key: String, entry: Entry, generation: u64) {
    let current = game_info_cache::lock_generation();
    if *current != generation {
        return;
    }
    let mut cache = load(root);
    cache.insert(key, entry);
    let path = layout::join(root, CACHE);
    if let (Some(folder), Ok(bytes)) = (path.parent(), serde_json::to_vec(&cache)) {
        let _ = std::fs::create_dir_all(folder);
        let _ = std::fs::write(path, bytes);
    }
}

/// The game by its number in Steam or, without one, by its name. `Ok(None)` when Steam does not
/// have it. An old answer is better than none while there is no connection.
pub async fn fetch(
    root: &Path,
    app_id: Option<u32>,
    name: &str,
) -> Result<Option<LinuxSupport>, String> {
    let key = app_id.map_or_else(|| store_artwork::search_query(name).to_lowercase(), |id| id.to_string());
    let (known, generation) = {
        let generation = game_info_cache::lock_generation();
        (load(root).remove(&key), *generation)
    };
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
    if let Some(entry) = known.as_ref().filter(|entry| fresh(entry, now)) {
        return Ok(entry.support.clone());
    }
    match ask(app_id, name).await {
        Some((support, complete)) => {
            if complete {
                let entry = Entry { checked: now, support: support.clone() };
                save(root, key, entry, generation);
            }
            Ok(support)
        }
        None => known.map(|entry| entry.support).ok_or("The store did not answer".into()),
    }
}

fn fresh(entry: &Entry, now: u64) -> bool {
    now.checked_sub(entry.checked).is_some_and(|age| age < KEEP_SECONDS)
}

/// Whether everyone answered comes along: what is missing is asked again the next time.
async fn ask(app_id: Option<u32>, name: &str) -> Option<(Option<LinuxSupport>, bool)> {
    let id = match app_id {
        Some(id) => id,
        None => match store_artwork::steam_id_of(name).await? {
            Some(id) => id,
            None => return Some((None, true)),
        },
    };
    let ids = [id];
    let (items, reports) = tokio::join!(store_artwork::steam_items(&ids), ask_reports(id));
    let item = items?.into_iter().next();
    let support = item.and_then(|item| LinuxSupport::from_store(&item, app_id.is_none()));
    let complete = reports.is_some();
    let reports = reports.flatten();
    Some((support.map(|support| LinuxSupport { reports, ..support }), complete))
}

/// `Some(None)` is a game that nobody told about.
async fn ask_reports(id: u32) -> Option<Option<Reports>> {
    let url = format!("https://www.protondb.com/api/v1/reports/summaries/{id}.json");
    let answer = store_artwork::client().get(url).send().await.ok()?;
    if answer.status() == reqwest::StatusCode::NOT_FOUND {
        return Some(None);
    }
    let answer = answer.error_for_status().ok()?.json::<Value>().await.ok()?;
    Some(Reports::read(&answer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn game() -> Value {
        json!({"success": 1, "appid": 10, "platforms": {
            "windows": true, "steamos_linux": true, "steam_deck_compat_category": 3,
            "steam_os_compat_category": 2, "steam_machine_compat_category": 0,
        }})
    }

    #[test]
    fn the_store_tells_the_tests_and_the_version_for_linux() {
        let support = LinuxSupport::from_store(&game(), false).unwrap();
        assert!(support.native);
        assert_eq!(support.deck, Some(Rating::Verified));
        assert_eq!(support.steamos, Some(true));
        assert_eq!(support.machine, None, "not tested yet");
        assert_eq!(support.reports_url(), "https://www.protondb.com/app/10");
        assert!(LinuxSupport::from_store(&json!({"success": 8, "appid": 10}), false).is_none());
    }

    #[test]
    fn few_reports_have_no_tier_and_none_is_not_a_report() {
        let pending = json!({"tier": "pending", "trendingTier": "gold", "total": 2});
        let expected = Reports { tier: None, trending: Some(Tier::Gold), total: 2 };
        assert_eq!(Reports::read(&pending), Some(expected));
        assert_eq!(Reports::read(&json!({"tier": "gold", "total": 0})), None);
    }

    #[test]
    fn an_answer_is_kept_for_some_days_and_goes_away_with_the_others() {
        let root =
            std::env::temp_dir().join(format!("peligames-linux-support-{}", std::process::id()));
        let generation = *game_info_cache::lock_generation();
        let support = LinuxSupport::from_store(&game(), false);
        let entry = Entry { checked: 1_000, support: support.clone() };
        save(&root, "10".into(), entry, generation);
        let kept = load(&root).remove("10").unwrap();
        assert_eq!(kept.support, support);
        assert!(fresh(&kept, 1_000 + KEEP_SECONDS - 1) && !fresh(&kept, 1_000 + KEEP_SECONDS));
        assert!(!fresh(&kept, 10), "a clock that went back");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[tokio::test]
    #[ignore = "asks the internet"]
    async fn steam_and_protondb_still_answer() {
        let root =
            std::env::temp_dir().join(format!("peligames-linux-live-{}", std::process::id()));
        let by_number = fetch(&root, Some(892970), "Valheim").await.unwrap().unwrap();
        assert!(by_number.native && by_number.deck.is_some() && by_number.reports.is_some());
        let by_name = fetch(&root, None, "Baldur's Gate 3").await.unwrap().unwrap();
        assert!(by_name.by_name && by_name.app_id == 1086940);
        assert_eq!(fetch(&root, None, "A game that nobody made 42").await, Ok(None));
        let dash = fetch(&root, None, "The Witcher 3: Wild Hunt — Remastered").await.unwrap();
        assert_eq!(dash.map(|support| support.app_id), Some(292030));
        assert_eq!(load(&root).len(), 4);
        std::fs::remove_dir_all(root).unwrap();
    }
}
