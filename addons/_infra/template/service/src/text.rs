//! Translations from `ui/locales/`. Every language has the same keys.
use std::collections::BTreeMap;

pub struct Text(BTreeMap<String, String>);

impl Text {
    /// `language` is the one chosen in PeliGames, such as `en` or `pt-BR`.
    pub fn new(language: &str) -> Self {
        let source = if language.starts_with("pt") {
            include_str!("../../ui/locales/pt-BR.json")
        } else {
            include_str!("../../ui/locales/en.json")
        };
        Self(serde_json::from_str(source).expect("valid translations"))
    }

    /// A missing text shows its key, which makes it easy to find.
    pub fn get(&self, key: &str) -> String {
        self.0.get(key).cloned().unwrap_or_else(|| key.into())
    }

    #[cfg(test)]
    pub fn keys(&self) -> Vec<&String> {
        self.0.keys().collect()
    }
}
