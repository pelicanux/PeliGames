//! Merge only mod-owned environment entries, preserving custom options.
use crate::advanced_settings::{
    ParsedCustomLaunchOptions as Options, parse_custom_launch_options as parse,
};
use std::collections::BTreeMap;
fn describe(options: &Options) -> String {
    let quote = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('\"', "\\\""));
    options
        .env
        .iter()
        .map(|(k, v)| format!("{k}={}", quote(v)))
        .chain((!options.args.is_empty()).then(|| "%command%".to_string()))
        .chain(options.args.iter().map(|v| quote(v)))
        .collect::<Vec<_>>()
        .join(" ")
}
/// Variables whose value is a list: the mod adds and removes single items.
fn separator(key: &str) -> Option<char> {
    match key {
        "VK_ADD_LAYER_PATH" | "VK_INSTANCE_LAYERS" => Some(':'),
        "WINEDLLOVERRIDES" => Some(';'),
        _ => None,
    }
}
/// The item's identity: a DLL override is replaced by another one for the same DLLs.
fn identity(key: &str, item: &str) -> String {
    if key == "WINEDLLOVERRIDES" {
        item.split('=')
            .next()
            .unwrap_or(item)
            .trim()
            .to_ascii_lowercase()
    } else {
        item.to_string()
    }
}
fn items(value: &str, separator: char) -> Vec<String> {
    value
        .split(separator)
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .collect()
}

/// `current` with the variables of `previous` taken out and those of `next` put in.
pub fn merge(
    current: Option<&str>,
    previous: Option<&str>,
    next: Option<&str>,
) -> Result<Option<String>, String> {
    let mut options = match current.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => parse(value)?,
        None => Options::default(),
    };
    let previous = match previous {
        Some(value) => parse(value)?.env,
        None => BTreeMap::new(),
    };
    let next = match next {
        Some(value) => parse(value)?.env,
        None => BTreeMap::new(),
    };
    for (key, value) in &previous {
        let Some(current) = options.env.get(key).cloned() else {
            continue;
        };
        match separator(key) {
            Some(separator) => {
                let gone: Vec<String> = items(value, separator)
                    .iter()
                    .map(|item| identity(key, item))
                    .collect();
                let kept: Vec<String> = items(&current, separator)
                    .into_iter()
                    .filter(|item| !gone.contains(&identity(key, item)))
                    .collect();
                if kept.is_empty() {
                    options.env.remove(key);
                } else {
                    options
                        .env
                        .insert(key.clone(), kept.join(&separator.to_string()));
                }
            }
            None => {
                if &current == value {
                    options.env.remove(key);
                }
            }
        }
    }
    for (key, value) in next {
        match (separator(&key), options.env.get(&key).cloned()) {
            (Some(separator), Some(current)) => {
                let added = items(&value, separator);
                let ids: Vec<String> = added.iter().map(|item| identity(&key, item)).collect();
                let mut merged: Vec<String> = items(&current, separator)
                    .into_iter()
                    .filter(|item| !ids.contains(&identity(&key, item)))
                    .collect();
                merged.extend(added);
                options.env.insert(key, merged.join(&separator.to_string()));
            }
            _ => {
                options.env.insert(key, value);
            }
        }
    }
    let text = describe(&options);
    Ok((!text.trim().is_empty()).then_some(text))
}
