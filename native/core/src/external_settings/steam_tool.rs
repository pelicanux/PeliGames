use super::{
    runner::{read, save},
    vdf::vdf,
};
use crate::external_launchers::DiscoveredExternalGame as ExternalGame;
use serde_json::{Value, json};
use std::{fs, path::Path};
fn section<'a>(value: &'a mut Value, keys: &[&str]) -> Result<&'a mut Value, String> {
    if keys.is_empty() {
        return Ok(value);
    }
    let map = value.as_object_mut().ok_or("Seção VDF inválida.")?;
    let key = map
        .keys()
        .find(|k| k.eq_ignore_ascii_case(keys[0]))
        .cloned()
        .unwrap_or_else(|| keys[0].into());
    section(map.entry(key).or_insert_with(|| json!({})), &keys[1..])
}
fn vdf_dump(value: &Value) -> Result<String, String> {
    fn emit(value: &Value, depth: usize, out: &mut String) -> Result<(), String> {
        for (key, value) in value.as_object().ok_or("VDF inválido.")? {
            let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
            out.push_str(&format!("{}\"{}\"", "\t".repeat(depth), escape(key)));
            if let Some(s) = value.as_str() {
                out.push_str(&format!("\t\"{}\"\n", escape(s)));
            } else {
                out.push_str(&format!("\n{}{{\n", "\t".repeat(depth)));
                emit(value, depth + 1, out)?;
                out.push_str(&format!("{}}}\n", "\t".repeat(depth)));
            }
        }
        Ok(())
    }
    let mut out = String::new();
    emit(value, 0, &mut out)?;
    Ok(out)
}

pub(super) fn steam(home: &Path, game: &ExternalGame, proton: &Path) -> Result<(), String> {
    let id = game.app_id.as_deref().ok_or("Steam AppID ausente.")?;
    if id.parse::<u32>().ok().filter(|n| *n > 0).is_none() {
        return Err("Steam AppID inválido.".into());
    }
    let roots = crate::steam_installation::roots(home, game.flatpak);
    let root = roots
        .into_iter()
        .find(|p| p.join("config/config.vdf").is_file())
        .ok_or("Configuração Steam indisponível.")?;
    let path = root.join("config/config.vdf");
    let before = read(&path)?;
    let mut data = vdf(&before)?;
    let directory = root.join("compatibilitytools.d");
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let name = register_steam_tool(&directory, proton)?;
    let mapping = section(
        &mut data,
        &[
            "InstallConfigStore",
            "Software",
            "Valve",
            "Steam",
            "CompatToolMapping",
        ],
    )?;
    let game_mapping = section(mapping, &[id])?;
    *section(game_mapping, &["name"])? = Value::String(name);
    *section(game_mapping, &["config"])? = Value::String(String::new());
    *section(game_mapping, &["priority"])? = Value::String("250".into());
    save(&path, &before, &vdf_dump(&data)?)
}

const MARKER: &str = ".peligames-proton-path";
/// Adapters named before readable names: `peligames-` and 16 hex digits of a hash.
fn hashed(name: &str) -> bool {
    name.strip_prefix("peligames-")
        .is_some_and(|rest| rest.len() == 16 && rest.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn adapters(directory: &Path) -> Vec<(String, std::path::PathBuf)> {
    fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_owned();
            if !name.starts_with("peligames-") || !entry.file_type().is_ok_and(|t| t.is_dir()) {
                return None;
            }
            let proton = fs::read_to_string(entry.path().join(MARKER)).ok()?;
            Some((name, std::path::PathBuf::from(proton)))
        })
        .collect()
}
/// `peligames-<runner folder>` (`-2`… when another runner has that folder name);
/// the runner path lives in the adapter's marker file.
fn adapter_name(directory: &Path, proton: &Path) -> String {
    let existing = adapters(directory);
    if let Some((name, _)) = existing
        .iter()
        .find(|(name, path)| path == proton && !hashed(name))
    {
        return name.clone();
    }
    let base = format!(
        "peligames-{}",
        crate::paths::names::slug(&proton.file_name().unwrap_or_default().to_string_lossy())
    );
    (1..)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            }
        })
        .find(|name| !hashed(name) && fs::symlink_metadata(directory.join(name)).is_err())
        .unwrap()
}
fn register_steam_tool(directory: &Path, proton: &Path) -> Result<String, String> {
    let name = adapter_name(directory, proton);
    populate_tool(directory, &name, proton)?;
    Ok(name)
}
// Give the adapter a unique identity, including Valve Proton installations
// which have no custom compatibilitytool.vdf. Never edit the original runner.
fn populate_tool(directory: &Path, name: &str, proton: &Path) -> Result<(), String> {
    let target = directory.join(name);
    let marker = target.join(MARKER);
    if fs::symlink_metadata(&target).is_ok() {
        if target.is_symlink() || fs::read_to_string(&marker).ok().as_deref() != proton.to_str() {
            return Err("Diretório de integração Steam ocupado por outra ferramenta.".into());
        }
    } else {
        fs::create_dir(&target).map_err(|e| e.to_string())?;
        fs::write(&marker, proton.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    }
    for entry in fs::read_dir(proton).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let leaf = entry.file_name();
        if leaf == "compatibilitytool.vdf" || leaf == MARKER {
            continue;
        }
        let link = target.join(leaf);
        if fs::symlink_metadata(&link).is_ok() {
            if fs::read_link(&link).ok().as_deref() != Some(entry.path().as_path()) {
                return Err("Arquivo conflitante na integração Steam.".into());
            }
        } else {
            #[cfg(unix)]
            std::os::unix::fs::symlink(entry.path(), &link).map_err(|e| e.to_string())?;
        }
    }
    let display = format!(
        "{} (PeliGames)",
        proton.file_name().unwrap().to_string_lossy()
    );
    let manifest = json!({"compatibilitytools":{"compat_tools":{name:{"install_path":".","display_name":display,"from_oslist":"windows","to_oslist":"linux"}}}});
    let file = target.join("compatibilitytool.vdf");
    if file.is_symlink() {
        return Err("Manifesto da integração Steam não pode ser um link.".into());
    }
    fs::write(file, vdf_dump(&manifest)?).map_err(|e| e.to_string())
}
