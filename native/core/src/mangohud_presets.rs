//! Named local MangoHUD configurations, independent of the active profile.
use super::mangohud_config::{self, Settings};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::Mutex};
static LOCK: Mutex<()> = Mutex::new(());
const FILE: &str = "custom-presets.json";
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Preset {
    pub name: String,
    pub settings: Settings,
}
/// A preset as stored. The mark lives in the entry, so a removed preset takes it along.
#[derive(Deserialize, Serialize)]
struct Entry {
    #[serde(flatten)]
    preset: Preset,
    /// The profile in use came from this preset and changes to it are saved here too.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    loaded: bool,
}
fn presets(entries: Vec<Entry>) -> Vec<Preset> {
    entries.into_iter().map(|entry| entry.preset).collect()
}
fn mark(entries: &mut [Entry], name: Option<&str>) {
    for entry in entries {
        entry.loaded = Some(entry.preset.name.as_str()) == name;
    }
}
fn read(path: &Path) -> Result<Vec<Entry>, String> {
    let text = match fs::read(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    if text.len() > 4 * 1024 * 1024 {
        return Err("Arquivo de presets excede o limite permitido.".into());
    }
    serde_json::from_slice(&text).map_err(|_| {
        "Não foi possível ler os presets personalizados. O arquivo foi preservado.".into()
    })
}
fn write(path: &Path, entries: &[Entry]) -> Result<(), String> {
    let temporary = path.with_extension("json.tmp");
    let result = (|| {
        fs::write(
            &temporary,
            serde_json::to_vec_pretty(entries).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        fs::rename(&temporary, path).map_err(|e| e.to_string())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
// Loading a visual preset must not change global activation or system export.
fn visual(mut settings: Settings) -> Settings {
    settings.remove("launcher_enabled");
    settings.remove("launcher_sync_system");
    settings
}
fn add(entries: &mut Vec<Entry>, name: String, settings: Settings) -> Result<(), String> {
    let name = name.trim().to_string();
    if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
        return Err("Use um nome de 1 a 64 caracteres para o preset.".into());
    }
    if entries
        .iter()
        .any(|entry| entry.preset.name.to_lowercase() == name.to_lowercase())
    {
        return Err("Já existe um preset com esse nome. Escolha outro nome.".into());
    }
    if entries.len() >= 32 {
        return Err("Você pode guardar até 32 presets personalizados.".into());
    }
    mangohud_config::validate(&settings)?;
    mark(entries, None);
    entries.push(Entry {
        preset: Preset {
            name,
            settings: visual(settings),
        },
        loaded: true,
    });
    Ok(())
}
pub fn list() -> Result<Vec<Preset>, String> {
    list_from(&mangohud_config::directory()?)
}
pub fn list_from(dir: &Path) -> Result<Vec<Preset>, String> {
    let _lock = LOCK.lock().map_err(|e| e.to_string())?;
    Ok(presets(read(&dir.join(FILE))?))
}
/// The preset the profile in use was loaded from, while it exists.
pub fn loaded_from(dir: &Path) -> Result<Option<Preset>, String> {
    let _lock = LOCK.lock().map_err(|e| e.to_string())?;
    Ok(read(&dir.join(FILE))?
        .into_iter()
        .find(|entry| entry.loaded)
        .map(|entry| entry.preset))
}
/// Marks which preset the profile in use follows, or none.
pub fn mark_loaded_in(dir: &Path, name: Option<&str>) -> Result<(), String> {
    let _lock = LOCK.lock().map_err(|e| e.to_string())?;
    let path = dir.join(FILE);
    let mut entries = read(&path)?;
    let current = entries.iter().find(|entry| entry.loaded);
    if current.map(|entry| entry.preset.name.as_str()) == name {
        return Ok(());
    }
    if name.is_some_and(|name| !entries.iter().any(|entry| entry.preset.name == name)) {
        return Err("Esse preset não existe mais.".into());
    }
    mark(&mut entries, name);
    write(&path, &entries)
}
/// Saves the profile in use in the loaded preset, if there is one.
pub fn update_loaded_in(dir: &Path, settings: &Settings) -> Result<(), String> {
    let _lock = LOCK.lock().map_err(|e| e.to_string())?;
    let path = dir.join(FILE);
    let mut entries = read(&path)?;
    let Some(entry) = entries.iter_mut().find(|entry| entry.loaded) else {
        return Ok(());
    };
    mangohud_config::validate(settings)?;
    let settings = visual(settings.clone());
    if entry.preset.settings == settings {
        return Ok(());
    }
    entry.preset.settings = settings;
    write(&path, &entries)
}
pub fn save(name: String, settings: Settings) -> Result<Vec<Preset>, String> {
    save_to(&mangohud_config::directory()?, name, settings)
}
/// Keeps the profile in use as a new preset, which becomes the loaded one.
pub fn save_to(dir: &Path, name: String, settings: Settings) -> Result<Vec<Preset>, String> {
    let _lock = LOCK.lock().map_err(|e| e.to_string())?;
    let path = dir.join(FILE);
    let mut entries = read(&path)?;
    add(&mut entries, name, settings)?;
    write(&path, &entries)?;
    Ok(presets(entries))
}
pub fn remove(name: String) -> Result<Vec<Preset>, String> {
    remove_from(&mangohud_config::directory()?, name)
}
pub fn remove_from(dir: &Path, name: String) -> Result<Vec<Preset>, String> {
    let _lock = LOCK.lock().map_err(|e| e.to_string())?;
    let path = dir.join(FILE);
    let mut entries = read(&path)?;
    entries.retain(|entry| entry.preset.name != name);
    write(&path, &entries)?;
    Ok(presets(entries))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn named_snapshots_preserve_order_and_reject_duplicates() {
        let mut items = vec![];
        let mut s = mangohud_config::defaults();
        let blocks: Vec<serde_json::Value> =
            serde_json::from_str(include_str!("../config/mangohudLayout.json")).unwrap();
        let order = blocks
            .iter()
            .rev()
            .map(|b| b["id"].as_str().unwrap())
            .collect::<Vec<_>>()
            .join(",");
        s.insert("launcher_hud_custom_order".into(), serde_json::json!(order));
        add(&mut items, "  Meu HUD  ".into(), s.clone()).unwrap();
        assert_eq!(items[0].preset.name, "Meu HUD");
        assert_eq!(
            items[0].preset.settings["launcher_hud_custom_order"],
            s["launcher_hud_custom_order"]
        );
        assert!(!items[0].preset.settings.contains_key("launcher_enabled"));
        assert!(!items[0].preset.settings.contains_key("launcher_sync_system"));
        assert!(add(&mut items, "meu hud".into(), s.clone()).is_err());
        assert!(add(&mut items, " ".into(), s.clone()).is_err());
        let root = std::env::temp_dir().join(format!("hud-presets-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let path = root.join("custom-presets.json");
        write(&path, &items).unwrap();
        assert_eq!(read(&path).unwrap()[0].preset.settings, items[0].preset.settings);
        fs::write(&path, "invalid").unwrap();
        assert!(read(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "invalid");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_the_loaded_preset_follows_the_profile_and_older_files_have_none() {
        let dir = std::env::temp_dir().join(format!("hud-presets-loaded-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let with_fps = |limit: u32| {
            let mut settings = mangohud_config::defaults();
            settings.insert("fps_limit".into(), limit.into());
            settings
        };
        // Written by a version that did not mark the loaded preset.
        fs::write(
            dir.join(FILE),
            serde_json::json!([
                {"name": "A", "settings": visual(with_fps(30))},
                {"name": "B", "settings": visual(with_fps(60))},
            ])
            .to_string(),
        )
        .unwrap();
        let limit = |name: &str| {
            let list = list_from(&dir).unwrap();
            list.iter().find(|p| p.name == name).unwrap().settings["fps_limit"].clone()
        };
        let loaded = || loaded_from(&dir).unwrap().map(|preset| preset.name);
        assert_eq!(loaded(), None);
        update_loaded_in(&dir, &with_fps(90)).unwrap();
        assert_eq!((limit("A"), limit("B")), (30.into(), 60.into()));

        mark_loaded_in(&dir, Some("B")).unwrap();
        let mut changed = with_fps(90);
        changed.insert("launcher_enabled".into(), true.into());
        update_loaded_in(&dir, &changed).unwrap();
        assert_eq!((limit("A"), limit("B")), (30.into(), 90.into()));
        assert!(!loaded_from(&dir).unwrap().unwrap().settings.contains_key("launcher_enabled"));

        assert!(mark_loaded_in(&dir, Some("C")).is_err());
        assert_eq!(loaded().as_deref(), Some("B"));
        // A new preset holds the profile in use, so it is the one that follows it.
        save_to(&dir, "C".into(), with_fps(120)).unwrap();
        assert_eq!(loaded().as_deref(), Some("C"));
        remove_from(&dir, "C".into()).unwrap();
        assert_eq!(loaded(), None);
        fs::remove_dir_all(dir).unwrap();
    }
}
