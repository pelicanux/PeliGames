//! Reads `docs/controls.md` and asks serde what each type accepts.
#![allow(dead_code)] // Each test uses a part.
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// The names in the part of a serde error that tells what was expected.
pub fn expected(error: &str) -> BTreeSet<String> {
    let (_, names) = error
        .split_once("expected ")
        .unwrap_or_else(|| panic!("{error}"));
    names
        .split('`')
        .skip(1)
        .step_by(2)
        .map(Into::into)
        .collect()
}
pub fn error<T: DeserializeOwned>(value: Value) -> String {
    serde_json::from_value::<T>(value)
        .err()
        .expect("refused")
        .to_string()
}

pub fn kinds() -> BTreeSet<String> {
    expected(&error::<peligames_addon_kit::native_ui::Control>(
        json!({"kind": "?"}),
    ))
}

/// Required and optional fields of a type, removing them from a valid example one at a time.
pub fn fields<T: DeserializeOwned>(example: &Value) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut unknown = example.clone();
    unknown["?"] = Value::Null;
    expected(&error::<T>(unknown))
        .into_iter()
        .partition(|field| {
            let mut without = example.clone();
            without.as_object_mut().unwrap().remove(field);
            serde_json::from_value::<T>(without).is_err()
        })
}

pub struct Entry {
    pub required: BTreeSet<String>,
    pub optional: BTreeSet<String>,
    pub values: BTreeSet<String>,
    pub example: Option<Value>,
}

/// The entries by name: the text between a heading such as "### `text`" and the next heading.
pub fn entries(document: &str) -> BTreeMap<&str, Entry> {
    let mut found = BTreeMap::new();
    for part in document
        .split("\n#")
        .filter_map(|part| part.strip_prefix("## `"))
    {
        let (name, text) = part.split_once("`\n").unwrap();
        let (text, example) = match text.split_once("```json\n") {
            Some((text, rest)) => {
                let example = rest.split_once("\n```").unwrap().0;
                let example = serde_json::from_str(example)
                    .unwrap_or_else(|error| panic!("The example of {name}: {error}"));
                (text, Some(example))
            }
            None => (text, None),
        };
        // "Fields: `a`, `b`. Optional: `c`." is the first paragraph.
        let first = text.trim().split("\n\n").next().unwrap().replace('\n', " ");
        let list = |label: &str| -> BTreeSet<String> {
            first
                .split_once(label)
                .map(|(_, rest)| rest.split('.').next().unwrap())
                .into_iter()
                .flat_map(|names| names.split('`').skip(1).step_by(2))
                .map(Into::into)
                .collect()
        };
        let entry = Entry {
            required: list("Fields: "),
            optional: list("Optional: "),
            values: list("Values: "),
            example,
        };
        assert!(found.insert(name, entry).is_none(), "{name} appears twice");
    }
    found
}
