//! NotificationCenter's bounded persistent state, independent of GUI events.
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub id: String,
    pub target: String,
    pub version: String,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub room_id: Option<String>,
    #[serde(default)]
    pub event_id: Option<String>,
    #[serde(default)]
    pub action: Option<String>,
    pub unread: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Store {
    pub items: Vec<Notice>,
    pub seen: Vec<String>,
}
impl Store {
    pub fn read(root: &Path) -> Result<Self, String> {
        let path = peligames_core::paths::layout::join(root, "notifications.json");
        match std::fs::read(path) {
            Ok(bytes) => {
                let mut store: Self = serde_json::from_slice(&bytes).unwrap_or_default();
                store.items.retain(|n| {
                    [
                        "launcher",
                        "rdna4",
                        "rdna3",
                        "nexus",
                        "ge-proton",
                        "cachyos-proton",
                        "error",
                        "info",
                        "matrix",
                    ]
                    .contains(&n.target.as_str())
                        && (!["nexus", "error", "info", "matrix"].contains(&n.target.as_str())
                            || n.message.is_some())
                });
                store.items.truncate(20);
                if store.seen.len() > 100 {
                    store.seen.drain(..store.seen.len() - 100);
                }
                Ok(store)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.to_string()),
        }
    }
    pub fn save(&self, root: &Path) -> Result<(), String> {
        let path = peligames_core::paths::layout::join(root, "notifications.json");
        std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
        peligames_mod_config::write_atomic(
            &path,
            &serde_json::to_string(self).map_err(|e| e.to_string())?,
        )
    }
    pub fn feedback(&mut self, notice: Notice) {
        self.items.retain(|n| {
            n.target != notice.target || n.source != notice.source || n.message != notice.message
        });
        self.items.insert(0, notice);
        self.items.truncate(20);
    }
    pub fn mark_read(&mut self) {
        for n in &mut self.items {
            n.unread = false;
        }
    }
    pub fn reconcile(&mut self, target: &str, version: Option<&str>, open: bool) -> Option<Notice> {
        let Some(version) = version else {
            self.items.retain(|n| n.target != target);
            return None;
        };
        let id = format!("{target}:{version}");
        let existing = self.items.iter().find(|n| n.id == id).cloned();
        let seen = self.seen.contains(&id);
        if existing.is_none() && seen {
            self.items.retain(|n| n.target != target);
            return None;
        }
        let already_present = existing.is_some();
        let notice = existing.unwrap_or(Notice {
            id: id.clone(),
            target: target.into(),
            version: version.into(),
            message: None,
            source: None,
            room_id: None,
            event_id: None,
            action: None,
            unread: !open,
        });
        self.items.retain(|n| n.target != target || n.id == id);
        if !already_present {
            self.items.insert(0, notice.clone());
        }
        self.items.truncate(20);
        if !seen {
            self.seen.push(id);
            if self.seen.len() > 100 {
                self.seen.remove(0);
            }
        }
        if !seen && !open { Some(notice) } else { None }
    }
    pub fn matrix_read(&mut self, room: &str, ids: &[String], fully: bool) {
        for n in &mut self.items {
            if n.target == "matrix"
                && n.room_id.as_deref() == Some(room)
                && (fully || n.event_id.as_ref().is_some_and(|id| ids.contains(id)))
            {
                n.unread = false;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_are_seen_once_clearing_does_not_renotify_and_rooms_are_independent() {
        let mut s = Store::default();
        assert!(s.reconcile("launcher", Some("1.0"), false).is_some());
        assert!(s.reconcile("launcher", Some("1.0"), false).is_none());
        s.mark_read();
        s.items.clear();
        assert!(s.reconcile("launcher", Some("1.0"), false).is_none());
        assert!(s.reconcile("launcher", Some("2.0"), true).is_none());
        assert!(!s.items[0].unread);
        s.reconcile("launcher", None, false);
        assert!(s.items.is_empty());
    }
}
