//! The key that opens the panel, from the preferences that the runner also reads.
use crate::paths;
use std::{fs, io::Read, path::Path};

#[path = "../../../../addons/_infra/shared/capture-contract/src/key.rs"]
mod physical_key;

pub(super) const PREFERENCES: &str = "frame-overlay.json";
pub(super) const PREFERENCES_LIMIT: u64 = 65536;
const DEFAULT_SHORTCUT: &str = "F8";

pub(super) fn read_preferences(root: &Path) -> Result<Option<Vec<u8>>, String> {
    let file = match fs::File::open(paths::layout::join(root, PREFERENCES)) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = Vec::new();
    file.take(PREFERENCES_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > PREFERENCES_LIMIT {
        return Err("Preferências do overlay grandes demais.".into());
    }
    Ok(Some(bytes))
}

fn saved(root: &Path) -> String {
    read_preferences(root)
        .ok()
        .flatten()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value["shortcut"].as_str().map(str::to_owned))
        .filter(|shortcut| !shortcut.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_SHORTCUT.into())
}

/// Whether `shortcut` presses the same keys. The overlay does not tell left from right modifiers.
pub fn shortcut_taken(root: &Path, shortcut: &str) -> bool {
    physical_key::parse(shortcut).is_ok_and(|keys| physical_key::parse(&saved(root)) == Ok(keys))
}

/// The key that opens the panel inside the game, as people read it.
pub fn shortcut_label(root: &Path) -> String {
    saved(root)
        .split('+')
        .map(|part| match part.to_ascii_lowercase().as_str() {
            "control_l" | "control_r" => "Ctrl".into(),
            "shift_l" | "shift_r" => "Shift".into(),
            "alt_l" | "alt_r" => "Alt".into(),
            "super_l" | "super_r" => "Super".into(),
            _ if part.chars().count() == 1 => part.to_uppercase(),
            _ => part.replace('_', " "),
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_key_is_taken_in_any_order_and_on_both_sides() {
        let root =
            std::env::temp_dir().join(format!("peligames-overlay-key-{}", uuid::Uuid::new_v4()));
        assert!(shortcut_taken(&root, "F8"));
        assert!(!shortcut_taken(&root, "Shift_R+F8"));
        let path = paths::layout::join(&root, PREFERENCES);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, r#"{"shortcut":"Control_L+F9"}"#).unwrap();
        assert!(shortcut_taken(&root, "F9+Control_R"));
        assert!(!shortcut_taken(&root, "F8"));
        assert!(!shortcut_taken(&root, "not-a-key"));
        fs::remove_dir_all(root).unwrap();
    }
}
