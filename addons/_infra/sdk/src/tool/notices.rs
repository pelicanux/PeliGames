//! License texts of the libraries compiled into the service.
use super::build::cargo;
use peligames_addon_kit::Result;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Stdio,
};

pub const FILE: &str = "licenses/Rust-Dependencies.txt";
const NAMES: [&str; 5] = ["license", "licence", "copying", "notice", "copyright"];

pub fn collect(project: &Path) -> Result<String> {
    let target = format!("{}-unknown-linux-gnu", std::env::consts::ARCH);
    let output = cargo(project)
        .args([
            "metadata",
            "--format-version",
            "1",
            "--filter-platform",
            &target,
        ])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("Could not run cargo: {e}"))?;
    if !output.status.success() {
        return Err("Cargo could not list the libraries of the add-on".into());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let mut text = String::from("Libraries compiled into this add-on, with their license texts.\n");
    for package in linked(&metadata) {
        let [name, version, manifest] = ["name", "version", "manifest_path"]
            .map(|field| package[field].as_str().unwrap_or_default());
        let license = package["license"].as_str().unwrap_or("not declared");
        text += &format!("\n===== {name} {version} — {license} =====\n");
        let files = texts(Path::new(manifest).parent().unwrap_or(Path::new("")))?;
        if files.is_empty() {
            eprintln!(
                "warning: {name} {version} ({license}) comes without its license text; \
                 add it to the licenses/ directory of the project"
            );
            text += "License text not included by its authors.\n";
        }
        for (file, content) in files {
            text += &format!("\n--- {file} ---\n{}\n", content.trim_end());
        }
    }
    Ok(text)
}

/// Follows what ends up in the program: no build scripts, macros or test libraries.
fn linked(metadata: &Value) -> Vec<&Value> {
    let packages = by_id(&metadata["packages"]);
    let nodes = by_id(&metadata["resolve"]["nodes"]);
    let own: BTreeSet<&str> = items(&metadata["workspace_members"])
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let mut found = BTreeSet::new();
    let mut pending: Vec<&str> = own.iter().copied().collect();
    while let Some(id) = pending.pop() {
        let is_macro = packages.get(id).is_some_and(|package| {
            items(&package["targets"])
                .iter()
                .any(|target| items(&target["kind"]).contains(&"proc-macro".into()))
        });
        if is_macro || !found.insert(id) {
            continue;
        }
        let dependencies = nodes.get(id).map_or(&[][..], |node| items(&node["deps"]));
        pending.extend(
            dependencies
                .iter()
                .filter(|dependency| {
                    // A null kind is a normal dependency.
                    items(&dependency["dep_kinds"])
                        .iter()
                        .any(|kind| kind["kind"].is_null())
                })
                .filter_map(|dependency| dependency["pkg"].as_str()),
        );
    }
    let mut result: Vec<&Value> = found
        .difference(&own)
        .filter_map(|id| packages.get(id).copied())
        .collect();
    result.sort_by_key(|package| (package["name"].as_str(), package["version"].as_str()));
    result
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn by_id(list: &Value) -> BTreeMap<&str, &Value> {
    items(list)
        .iter()
        .filter_map(|item| Some((item["id"].as_str()?, item)))
        .collect()
}

fn texts(directory: &Path) -> Result<BTreeMap<String, String>> {
    let mut found = BTreeMap::new();
    for entry in fs::read_dir(directory).map_err(|e| format!("{}: {e}", directory.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if path.is_file()
            && (NAMES.iter().any(|prefix| lower.starts_with(prefix)) || lower == "unlicense")
        {
            let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            found.insert(
                name.to_owned(),
                String::from_utf8_lossy(&bytes).into_owned(),
            );
        }
    }
    Ok(found)
}
