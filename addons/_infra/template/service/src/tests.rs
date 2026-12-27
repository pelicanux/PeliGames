use super::*;
use serde_json::json;
use std::path::{Path, PathBuf};

/// A folder of its own for each test, removed at the end.
struct Folder(PathBuf);
impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("addon-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }
}
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Calls the add-on the way PeliGames does.
fn call(folder: &Path, language: &str, method: &str, action: Value) -> Result<Value, RpcError> {
    let context = json!({"language": language, "directory": null, "native_game": false});
    let params = json!({
        "host": {"component_directory": folder},
        "request": {"context": context, "action": action},
    });
    answer("Test", method, params)
}

#[test]
fn every_language_has_the_same_texts() {
    assert_eq!(Text::new("en").keys(), Text::new("pt-BR").keys());
}

#[test]
fn choosing_a_style_changes_the_message_and_is_remembered() {
    let folder = Folder::new("style");
    for language in ["en", "pt-BR"] {
        let text = Text::new(language);
        for style in screen::STYLES {
            let action = json!({"id": "style", "value": style});
            call(&folder.0, language, "native.action", action).unwrap();
            let view = call(&folder.0, language, "native.view", Value::Null).unwrap();
            assert!(view
                .to_string()
                .contains(&text.get(&format!("message_{style}"))));
        }
    }
}

#[test]
fn an_unknown_control_or_value_changes_nothing() {
    let folder = Folder::new("unknown");
    for (id, value) in [("other", "formal"), ("style", "other")] {
        let action = json!({"id": id, "value": value});
        assert!(call(&folder.0, "en", "native.action", action).is_err());
    }
    assert_eq!(Settings::load(&folder.0).unwrap(), Settings::default());
}
