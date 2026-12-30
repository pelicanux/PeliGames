//! Last play and total playtime of every library, read-only from each
//! launcher's own records: Steam (localconfig.vdf), Heroic (timestamp.json),
//! Lutris (pga.db) and the launcher's own playtime.json.
use crate::playtime::Record;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Keys: `Steam:<appid>`, `Heroic:<native|flatpak>:<appName>`,
/// `Lutris:<native|flatpak>:<id>`, `Epic Games:<native|flatpak>:<id>`, and `PeliGames:<entry path>`.
pub type Activity = BTreeMap<String, Record>;

pub fn merge(activity: &mut Activity, key: String, record: Record) {
    if record.last_played == 0 && record.minutes == 0 {
        return;
    }
    let item = activity.entry(key).or_default();
    item.last_played = item.last_played.max(record.last_played);
    item.minutes = item.minutes.max(record.minutes);
}

/// Tokens of a text VDF file: quoted strings and braces.
fn vdf_tokens(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'{' | b'}' => {
                tokens.push(&text[i..i + 1]);
                i += 1;
            }
            b'"' => {
                let start = i + 1;
                i = start;
                while i < bytes.len() && bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                tokens.push(&text[start..i.min(bytes.len())]);
                i += 1;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    tokens
}

/// `LastPlayed` (unix seconds) and `Playtime` (minutes) of every block under an `apps` block.
fn steam_records(text: &str) -> BTreeMap<String, Record> {
    let mut result = BTreeMap::<String, Record>::new();
    let mut path: Vec<&str> = Vec::new();
    let mut pending: Option<&str> = None;
    for token in vdf_tokens(text) {
        match token {
            "{" => path.push(pending.take().unwrap_or_default()),
            "}" => {
                path.pop();
                pending = None;
            }
            value => match pending.take() {
                None => pending = Some(value),
                Some(key) => {
                    let [.., apps, id] = path.as_slice() else {
                        continue;
                    };
                    if !apps.eq_ignore_ascii_case("apps")
                        || id.is_empty()
                        || !id.bytes().all(|b| b.is_ascii_digit())
                    {
                        continue;
                    }
                    let number = value.parse::<u64>().unwrap_or(0);
                    let item = result.entry(id.to_string()).or_default();
                    if key.eq_ignore_ascii_case("LastPlayed") {
                        item.last_played = item.last_played.max(number);
                    }
                    if key.eq_ignore_ascii_case("Playtime") {
                        item.minutes = item.minutes.max(number);
                    }
                }
            },
        }
    }
    result.retain(|_, record| record.last_played > 0 || record.minutes > 0);
    result
}

/// Where the Steam may keep its data, from the home of the person.
pub const STEAM_ROOTS: [&str; 4] = [
    ".local/share/Steam",
    ".steam/steam",
    ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ".var/app/com.valvesoftware.Steam/data/Steam",
];

fn steam(home: &Path, activity: &mut Activity) {
    for root in STEAM_ROOTS {
        let Ok(users) = fs::read_dir(home.join(root).join("userdata")) else {
            continue;
        };
        for user in users.flatten() {
            let Ok(text) = fs::read_to_string(user.path().join("config/localconfig.vdf")) else {
                continue;
            };
            for (id, record) in steam_records(&text) {
                merge(activity, format!("Steam:{id}"), record);
            }
        }
    }
}

/// Unix seconds of an ISO 8601 UTC date (`2026-10-14T01:02:37.545Z`).
fn iso_seconds(value: &str) -> Option<u64> {
    let number = |range: std::ops::Range<usize>| value.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let (hour, minute, second) = (
        number(11..13).unwrap_or(0),
        number(14..16).unwrap_or(0),
        number(17..19).unwrap_or(0),
    );
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hour * 3_600 + minute * 60 + second).ok()
}

fn heroic_records(text: &str) -> BTreeMap<String, Record> {
    let Ok(serde_json::Value::Object(games)) = serde_json::from_str(text) else {
        return BTreeMap::new();
    };
    games
        .into_iter()
        .filter_map(|(id, game)| {
            let last_played = game
                .get("lastPlayed")
                .and_then(|v| v.as_str())
                .and_then(iso_seconds)
                .unwrap_or(0);
            let minutes = game
                .get("totalPlayed")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0)
                .max(0.0) as u64;
            Some((
                id,
                Record {
                    last_played,
                    minutes,
                },
            ))
        })
        .collect()
}

fn heroic(home: &Path, activity: &mut Activity) {
    for (root, kind) in [
        (".config/heroic", "native"),
        (
            ".var/app/com.heroicgameslauncher.hgl/config/heroic",
            "flatpak",
        ),
    ] {
        let Ok(text) = fs::read_to_string(home.join(root).join("store/timestamp.json")) else {
            continue;
        };
        for (id, record) in heroic_records(&text) {
            merge(activity, format!("Heroic:{kind}:{id}"), record);
        }
    }
}

/// Lutris keeps `lastplayed` in unix seconds and `playtime` in hours.
fn lutris_records(db: &Path) -> rusqlite::Result<Vec<(String, Record)>> {
    use rusqlite::{Connection, OpenFlags, types::Value};
    let connection = Connection::open_with_flags(
        db,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    connection.busy_timeout(std::time::Duration::from_secs(1))?;
    connection.pragma_update(None, "query_only", true)?;
    let number = |value: Value| match value {
        Value::Integer(number) => number as f64,
        Value::Real(number) => number,
        Value::Text(text) => text.trim().parse().unwrap_or(0.0),
        _ => 0.0,
    };
    let mut query = connection.prepare("SELECT id, lastplayed, playtime FROM games LIMIT 5000")?;
    let rows = query.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?.to_string(),
            Record {
                last_played: number(row.get(1)?).max(0.0) as u64,
                minutes: (number(row.get(2)?).max(0.0) * 60.0).round() as u64,
            },
        ))
    })?;
    Ok(rows.flatten().collect())
}

fn lutris(home: &Path, activity: &mut Activity) {
    for (db, kind) in [
        (".local/share/lutris/pga.db", "native"),
        (".var/app/net.lutris.Lutris/data/lutris/pga.db", "flatpak"),
    ] {
        let path: PathBuf = home.join(db);
        if !path.is_file() {
            continue;
        }
        for (id, record) in lutris_records(&path).unwrap_or_default() {
            merge(activity, format!("Lutris:{kind}:{id}"), record);
        }
    }
}

pub fn epic_records(
    journal: &serde_json::Value,
    last: &serde_json::Value,
) -> BTreeMap<String, Record> {
    let mut records = BTreeMap::<String, Record>::new();
    for user in journal
        .as_object()
        .into_iter()
        .flat_map(|users| users.values())
    {
        for (id, sessions) in user.as_object().into_iter().flat_map(|games| games.iter()) {
            let mut intervals = Vec::new();
            let mut last_played = 0;
            for session in sessions.as_array().into_iter().flatten() {
                let Some(start) = session["start"].as_str().and_then(iso_seconds) else {
                    continue;
                };
                last_played = last_played.max(start);
                // An unfinished session is not extrapolated while the launcher is closed.
                if let Some(end) = session["end"]
                    .as_str()
                    .and_then(iso_seconds)
                    .filter(|end| *end >= start)
                {
                    intervals.push((start, end));
                }
            }
            intervals.sort_unstable();
            let mut seconds: u64 = 0;
            let mut previous_end = 0;
            for (start, end) in intervals {
                seconds = seconds.saturating_add(end.saturating_sub(start.max(previous_end)));
                previous_end = previous_end.max(end);
            }
            // Different Epic accounts are kept separate: report the largest local total.
            let record = records.entry(id.clone()).or_default();
            record.minutes = record.minutes.max(seconds / 60);
            record.last_played = record.last_played.max(last_played);
        }
    }
    for user in last
        .as_object()
        .into_iter()
        .flat_map(|users| users.values())
    {
        for (id, value) in user.as_object().into_iter().flat_map(|games| games.iter()) {
            if let Some(at) = value.as_str().and_then(iso_seconds) {
                let record = records.entry(id.clone()).or_default();
                record.last_played = record.last_played.max(at);
            }
        }
    }
    records
}
fn epic(home: &Path, activity: &mut Activity) {
    let games = crate::external_launchers::epic(home);
    for root in crate::external_launchers::epic_roots(home) {
        let journal = fs::read_to_string(root.path.join("playtime/journal.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_default();
        let last = fs::read_to_string(root.path.join("last-played.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .unwrap_or_default();
        let records = epic_records(&journal, &last);
        let scope = if root.flatpak { "flatpak" } else { "native" };
        for game in games.iter().filter(|game| game.flatpak == root.flatpak) {
            let Some(id) = game.app_id.as_deref() else {
                continue;
            };
            let Ok((_, _, artifact)) = crate::external_launchers::epic_parts(id) else {
                continue;
            };
            if let Some(record) = records.get(artifact) {
                merge(activity, format!("Epic Games:{scope}:{id}"), *record);
            }
        }
    }
}

pub fn read_at(home: &Path, playtime: &Path) -> Activity {
    let mut activity = Activity::new();
    steam(home, &mut activity);
    heroic(home, &mut activity);
    lutris(home, &mut activity);
    epic(home, &mut activity);
    for (path, record) in crate::playtime::read_at(playtime) {
        merge(&mut activity, format!("PeliGames:{path}"), record);
    }
    activity
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn epic_does_not_duplicate_intervals_or_extrapolate_unfinished_sessions() {
        let journal = serde_json::json!({"accountA":{"game":[
            {"start":"2026-10-16T10:00:00Z","end":"2026-10-16T10:02:00Z"},
            {"start":"2026-10-16T10:01:00Z","end":"2026-10-16T10:03:00Z"},
            {"start":"2026-10-16T10:05:00Z"},
            {"start":"2026-10-16T10:08:00Z","end":"2026-10-16T10:07:00Z"}
        ]},"accountB":{"game":[{"start":"2026-10-16T10:00:00Z","end":"2026-10-16T10:01:00Z"}]}});
        let last = serde_json::json!({"accountA":{"game":"2026-10-16T11:00:00.123Z"}});
        let records = epic_records(&journal, &last);
        assert_eq!(records["game"].minutes, 3);
        assert_eq!(
            records["game"].last_played,
            iso_seconds("2026-10-16T11:00:00Z").unwrap()
        );
    }
    #[test]
    fn steam_reads_apps_blocks_only() {
        let text = r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" {
            "240" { "LastPlayed" "1788099175" "Playtime" "599" "cloud" { "last_sync_state" "synchronized" } }
            "480" { "LastPlayed"		"1781835908" }
            "999" { "badge" "1" }
        } } } } "friends" { "LastPlayed" "5" } }"#;
        let records = steam_records(text);
        assert_eq!(
            records["240"],
            Record {
                last_played: 1_788_099_175,
                minutes: 599
            }
        );
        assert_eq!(
            records["480"],
            Record {
                last_played: 1_781_835_908,
                minutes: 0
            }
        );
        assert_eq!(records.len(), 2);
    }
    #[test]
    fn heroic_dates_become_unix_seconds() {
        assert_eq!(iso_seconds("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(iso_seconds("2026-10-14T01:02:37.545Z"), Some(1_791_939_757));
        assert_eq!(iso_seconds(""), None);
        let records = heroic_records(
            r#"{"a":{"firstPlayed":"","lastPlayed":"2000-03-01T00:00:00Z","totalPlayed":1145},"b":{"lastPlayed":""}}"#,
        );
        assert_eq!(
            records["a"],
            Record {
                last_played: 951_868_800,
                minutes: 1145
            }
        );
        assert_eq!(records["b"], Record::default());
    }
}
