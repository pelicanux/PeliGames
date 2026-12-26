//! Read only the old launcher's artwork keys during native library import.
//! No browser runtime, account settings, cookies or credentials are imported.
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
#[derive(Default)]
pub struct SavedArtwork {
    custom: BTreeMap<String, String>,
    automatic: BTreeMap<String, String>,
}
impl SavedArtwork {
    pub fn read(database: &Path) -> Self {
        let mut result = Self::default();
        if !database.is_file() {
            return result;
        }
        let Ok(mut url) = reqwest::Url::from_file_path(database) else {
            return result;
        };
        // Immutable URI does not open/write SHM, journal or WAL in the original.
        // This is the last checkpointed snapshot, never a live-browser sync.
        url.set_query(Some("mode=ro&immutable=1"));
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_URI
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let Ok(conn) = rusqlite::Connection::open_with_flags(url.as_str(), flags) else {
            return result;
        };
        let Ok(mut statement)=conn.prepare("SELECT key,value FROM ItemTable WHERE key IN ('custom_covers','automatic_cover_fallbacks_v1') AND length(value)<=2097152") else{return result;};
        let Ok(mut rows) = statement.query([]) else {
            return result;
        };
        while let Ok(Some(row)) = rows.next() {
            let Ok(key) = row.get::<_, String>(0) else {
                continue;
            };
            let Ok(value) = row.get_ref(1) else {
                continue;
            };
            let text = match value {
                rusqlite::types::ValueRef::Text(v) => String::from_utf8(v.to_vec()).ok(),
                rusqlite::types::ValueRef::Blob(v) if v.get(1) == Some(&0) && v.len() % 2 == 0 => {
                    String::from_utf16(
                        &v.chunks_exact(2)
                            .map(|p| u16::from_le_bytes([p[0], p[1]]))
                            .collect::<Vec<_>>(),
                    )
                    .ok()
                }
                rusqlite::types::ValueRef::Blob(v) => String::from_utf8(v.to_vec()).ok(),
                _ => None,
            };
            let Some(map) =
                text.and_then(|v| serde_json::from_str::<BTreeMap<String, String>>(&v).ok())
            else {
                continue;
            };
            if key == "custom_covers" {
                result.custom = map;
            } else {
                result.automatic = map;
            }
        }
        result
    }
    pub fn cover_for(
        &self,
        game: &crate::library::GameInfo,
        original_config: &Path,
    ) -> Option<String> {
        let view = if game.launcher == "PeliGames" {
            "own"
        } else {
            "all"
        };
        let scoped = format!("{view}:{}:{}", game.launcher, game.path);
        // An explicit scoped empty value resets a legacy shared custom cover.
        let custom = self
            .custom
            .get(&scoped)
            .or_else(|| self.custom.get(&game.path))
            .filter(|v| !v.is_empty());
        let identity = if game.launcher == "Steam" && game.app_id.is_some() {
            format!("Steam:{}", game.app_id.as_deref().unwrap())
        } else {
            format!("{}:{}", game.launcher, game.path)
        };
        let value = custom.or_else(|| self.automatic.get(&identity))?;
        resolve_cover(value, original_config)
    }
    pub fn automatic_for(
        &self,
        game: &crate::library::GameInfo,
        original_config: &Path,
    ) -> Option<String> {
        let identity = if game.launcher == "Steam" && game.app_id.is_some() {
            format!("Steam:{}", game.app_id.as_deref().unwrap())
        } else {
            format!("{}:{}", game.launcher, game.path)
        };
        resolve_cover(self.automatic.get(&identity)?, original_config)
    }
}
fn resolve_cover(value: &str, original_config: &Path) -> Option<String> {
    if value.starts_with("https://") {
        return Some(value.to_owned());
    }
    let path = local_path(value)?;
    let canonical = path.canonicalize().ok()?;
    // The old manual-import command always kept images in managed covers.
    let in_covers = [
        original_config.join("cache/covers"),
        original_config.join("covers"),
    ]
    .iter()
    .filter_map(|p| p.canonicalize().ok())
    .any(|root| canonical.starts_with(root));
    (in_covers && canonical.is_file()).then(|| canonical.to_string_lossy().into_owned())
}
fn local_path(value: &str) -> Option<PathBuf> {
    if let Some(path) = value.strip_prefix("asset://localhost/") {
        return Some(PathBuf::from(urlencoding::decode(path).ok()?.into_owned()));
    }
    if value.starts_with("file:") {
        return crate::artwork::local_path(value);
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn artwork_import_reads_only_checkpointed_maps_without_modifying_source() {
        let root =
            std::env::temp_dir().join(format!("peligames-artwork-import-{}", std::process::id()));
        std::fs::create_dir_all(root.join("cache/covers")).unwrap();
        let image = root.join("cache/covers/saved cover.jpg");
        std::fs::write(&image, b"fixture").unwrap();
        let db = root.join("fixture.localstorage");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute(
            "CREATE TABLE ItemTable (key TEXT PRIMARY KEY,value BLOB)",
            [],
        )
        .unwrap();
        let raw=serde_json::json!({"own:PeliGames:peligames:fixture":format!("asset://localhost/{}",urlencoding::encode(image.to_str().unwrap()))}).to_string();
        let bytes: Vec<u8> = raw.encode_utf16().flat_map(u16::to_le_bytes).collect();
        conn.execute(
            "INSERT INTO ItemTable VALUES (?1,?2)",
            rusqlite::params!["custom_covers", bytes],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO ItemTable VALUES (?1,?2)",
            rusqlite::params!["unrelated-setting", "not artwork"],
        )
        .unwrap();
        drop(conn);
        let before = std::fs::read(&db).unwrap();
        let saved = SavedArtwork::read(&db);
        let game = crate::library::GameInfo {
            name: "Game".into(),
            path: "peligames:fixture".into(),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        };
        assert_eq!(saved.cover_for(&game, &root).as_deref(), image.to_str());
        assert_eq!(std::fs::read(&db).unwrap(), before);
        assert!(!db.with_extension("localstorage-wal").exists());
        assert!(!db.with_extension("localstorage-shm").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn scoped_reset_does_not_reapply_old_custom_or_unmanaged_paths() {
        let game = crate::library::GameInfo {
            name: "Game".into(),
            path: "peligames:fixture".into(),
            app_id: None,
            cover_url: None,
            launcher: "PeliGames".into(),
        };
        let mut saved = SavedArtwork::default();
        saved.custom.insert(
            game.path.clone(),
            "https://cdn2.steamgriddb.com/legacy.jpg".into(),
        );
        saved
            .custom
            .insert("own:PeliGames:peligames:fixture".into(), String::new());
        assert!(saved.cover_for(&game, Path::new("/fixture")).is_none());
        saved.custom.insert(
            "own:PeliGames:peligames:fixture".into(),
            "file:///etc/passwd".into(),
        );
        assert!(saved.cover_for(&game, Path::new("/fixture")).is_none());
    }
}
