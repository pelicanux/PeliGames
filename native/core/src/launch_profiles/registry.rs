//! The set of saved profiles: readable names, refresh of every command and removal.
use super::{
    LOCK, atomic_write, helper_at, lock,
    profile::{app_id, hashed_profile_id, profile_id},
    profile_io, readable_id, rebuild, write_profile,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Files `<name>.json` of the folder, in a stable order.
fn documents(directory: &Path) -> Result<Vec<(PathBuf, String)>, String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|extension| extension == "json")
            && let Some(name) = path.file_stem().and_then(|name| name.to_str())
        {
            let name = name.to_owned();
            found.push((path, name));
        }
    }
    found.sort();
    Ok(found)
}

/// Renames `pg-xxxxxxxx` profiles after their game. The former id goes to `.aliases.json`
/// first-to-last (new file, alias, old file removed), so any launch option still holding it keeps
/// working and a crash can be resumed.
fn rename_hashed(directory: &Path) -> Result<(), String> {
    for (path, old) in documents(directory)? {
        if !hashed_profile_id(&old) {
            continue;
        }
        let Some(mut profile) = profile_io::universal(directory, &old)? else {
            continue;
        };
        let installation = profile.installation.clone().ok_or("Perfil sem instalação.")?;
        // A readable copy left by an interrupted rename is reused.
        let id = match find_readable(directory, &installation)? {
            Some(id) => id,
            None => readable_id(
                directory,
                profile.source["name"].as_str().unwrap_or_default(),
                &installation,
            )?,
        };
        profile.id = Some(id.clone());
        profile.validate_id(&id)?;
        write_profile(&directory.join(format!("{id}.json")), &profile)?;
        let mut aliases = profile_io::aliases(directory)?;
        for target in aliases.values_mut() {
            if *target == old {
                *target = id.clone();
            }
        }
        aliases.insert(old, id);
        let bytes = serde_json::to_vec_pretty(&aliases).map_err(|e| e.to_string())?;
        atomic_write(&directory.join(profile_io::ALIASES), &bytes, 0o600)?;
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn find_readable(directory: &Path, installation: &str) -> Result<Option<String>, String> {
    for (_, id) in documents(directory)? {
        if hashed_profile_id(&id) || profile_id(&id).is_err() {
            continue;
        }
        if profile_io::universal(directory, &id)?
            .and_then(|profile| profile.installation)
            .as_deref()
            == Some(installation)
        {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// Launch options written with a renamed profile's former id read as current.
pub(crate) fn current_line(profiles: &Path, line: &str) -> String {
    let aliases = profile_io::aliases(profiles).unwrap_or_default();
    aliases.iter().fold(line.to_owned(), |line, (old, new)| {
        line.replace(
            &format!("--profile {old} --"),
            &format!("--profile {new} --"),
        )
    })
}

fn rebuild_document(root: &Path, path: &Path, id: &str) -> Result<(), String> {
    let directory = path.parent().ok_or("Perfil sem pasta.")?;
    // Per-AppID files are profiles of older versions or references to a universal one.
    let previous = match app_id(id) {
        Ok(app) => profile_io::legacy(path, app)?.filter(|profile| profile.id.is_none()),
        Err(_) if profile_id(id).is_ok() => profile_io::universal(directory, id)?,
        Err(_) => None,
    };
    let Some(previous) = previous else {
        return Ok(());
    };
    let mods = previous.source["mod_options"].as_str().map(str::to_owned);
    let next = rebuild(root, &previous, mods.as_deref())?;
    match app_id(id) {
        Ok(app) => next.validate(app)?,
        Err(_) => next.validate_id(id)?,
    }
    write_profile(path, &next)
}

/// Installs the PeliRun of this launcher version where commands already point at it.
pub fn update_helper_at(root: &Path, helper: Option<&[u8]>) -> Result<(), String> {
    if !root.join("profiles").is_dir() {
        return Ok(());
    }
    let _guard = LOCK
        .lock()
        .map_err(|_| "Perfil PeliRun ocupado.".to_string())?;
    let _lock = lock(root)?;
    helper_at(root, helper).map(|_| ())
}

/// Rebuilds every saved command after a change that no single game owns. A profile that cannot
/// be rebuilt stays as it was; the others are still updated. Add-on services also run this, so
/// the installed PeliRun is left alone: theirs may be older than the launcher's.
pub fn refresh_all_at(root: &Path) -> Result<(), String> {
    let directory = root.join("profiles");
    if !directory.is_dir() {
        return Ok(());
    }
    let _guard = LOCK
        .lock()
        .map_err(|_| "Perfil PeliRun ocupado.".to_string())?;
    let _lock = lock(root)?;
    rename_hashed(&directory)?;
    let mut errors = Vec::new();
    for (path, id) in documents(&directory)? {
        if let Err(error) = rebuild_document(root, &path, &id) {
            errors.push(format!("{id}: {error}"));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

/// Forgets the profile of an installation that no longer exists in the library.
pub fn remove_installation_at(root: &Path, installation: &Path) -> Result<(), String> {
    let directory = root.join("profiles");
    if !directory.is_dir() {
        return Ok(());
    }
    let _guard = LOCK
        .lock()
        .map_err(|_| "Perfil PeliRun ocupado.".to_string())?;
    let _lock = lock(root)?;
    for (path, id) in documents(&directory)? {
        if profile_id(&id).is_ok()
            && let Some(profile) = profile_io::universal(&directory, &id)?
            && profile.installation.as_deref() == installation.to_str()
        {
            fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        advanced_settings::AdvancedSettings,
        game_overlay,
        launch_profiles::{UNIVERSAL_VERSION, export_launch_profile_at, find, profile::MARKER},
        paths,
    };
    use std::os::unix::fs::PermissionsExt;

    const HELPER: &[u8] = b"#!/bin/sh\n";

    struct Fixture {
        base: PathBuf,
        root: PathBuf,
        settings: AdvancedSettings,
    }
    impl Fixture {
        fn new() -> Self {
            let base =
                std::env::temp_dir().join(format!("peligames-registry-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&base).unwrap();
            let mut settings = AdvancedSettings {
                launch_options: Some("FOO=bar %command%".into()),
                mangohud_enabled: Some(false),
                ..Default::default()
            };
            settings.options.insert("gamemode".into(), false);
            Self {
                root: base.join("pelirun"),
                base,
                settings,
            }
        }
        fn export(&self, name: &str) -> (PathBuf, String) {
            let game = self.base.join(name);
            fs::create_dir_all(&game).unwrap();
            let export =
                export_launch_profile_at(&self.root, Some(HELPER), name, &game, &self.settings)
                    .unwrap();
            (game, export.id)
        }
        fn profiles(&self) -> PathBuf {
            self.root.join("profiles")
        }
        /// Changes a saved profile as an older version would have written it.
        fn rewrite(&self, id: &str, file: &str, change: impl FnOnce(&mut serde_json::Value)) {
            let path = self.profiles().join(format!("{id}.json"));
            let mut value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            change(&mut value);
            fs::remove_file(path).unwrap();
            let bytes = serde_json::to_vec(&value).unwrap();
            atomic_write(&self.profiles().join(file), &bytes, 0o600).unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn hashed_ids_are_renamed_after_the_game_and_keep_answering() {
        let fixture = Fixture::new();
        let (game, id) = fixture.export("Tomb Raider");
        fixture.rewrite(&id, "pg-6cbaeb11.json", |v| v["id"] = "pg-6cbaeb11".into());
        refresh_all_at(&fixture.root).unwrap();
        let profiles = fixture.profiles();
        assert!(!profiles.join("pg-6cbaeb11.json").exists());
        let current = profile_io::universal(&profiles, "pg-6cbaeb11").unwrap().unwrap();
        assert_eq!(current.id.as_deref(), Some("tomb-raider"));
        assert_eq!(current.installation.as_deref(), game.to_str());
        assert_eq!(
            current_line(&profiles, "'/x/pelirun' --profile pg-6cbaeb11 -- %command%"),
            "'/x/pelirun' --profile tomb-raider -- %command%"
        );
        // Repeating it, or resuming an interrupted rename, never makes a second profile.
        fs::copy(profiles.join("tomb-raider.json"), profiles.join("copy.tmp")).unwrap();
        fixture.rewrite("tomb-raider", "pg-6cbaeb11.json", |v| {
            v["id"] = "pg-6cbaeb11".into()
        });
        fs::rename(profiles.join("copy.tmp"), profiles.join("tomb-raider.json")).unwrap();
        refresh_all_at(&fixture.root).unwrap();
        assert!(!profiles.join("tomb-raider-2.json").exists());
        assert!(!profiles.join("pg-6cbaeb11.json").exists());
    }

    #[test]
    fn refreshing_all_rebuilds_old_commands_and_leaves_unreadable_ones() {
        let fixture = Fixture::new();
        let (_, stale) = fixture.export("Stale");
        let (_, broken) = fixture.export("Broken");
        let (_, old) = fixture.export("Old Steam");
        let file = format!("{stale}.json");
        fixture.rewrite(&stale, &file, |v| v["environment"] = serde_json::json!({}));
        let file = format!("{broken}.json");
        fixture.rewrite(&broken, &file, |v| v["source"] = serde_json::json!({}));
        fixture.rewrite(&old, "42.json", |v| {
            v["version"] = 1.into();
            v["app_id"] = 42.into();
            v["environment"] = serde_json::json!({});
            v["source"]["flatpak"] = true.into();
            v["command"] = serde_json::json!(["__PELIGAMES_STEAM_COMMAND__"]);
            v.as_object_mut().unwrap().remove("id");
            v.as_object_mut().unwrap().remove("installation");
        });
        let profiles = fixture.profiles();
        let untouched = fs::read(profiles.join("broken.json")).unwrap();
        let error = refresh_all_at(&fixture.root).unwrap_err();
        assert!(error.starts_with("broken: ") && !error.contains('\n'), "{error}");
        assert_eq!(fs::read(profiles.join("broken.json")).unwrap(), untouched);
        let stale = profile_io::universal(&profiles, "stale").unwrap().unwrap();
        assert_eq!(stale.environment["FOO"].as_deref(), Some("bar"));
        assert_eq!(stale.version, UNIVERSAL_VERSION);
        let old = profile_io::legacy(&profiles.join("42.json"), 42).unwrap().unwrap();
        assert_eq!(old.environment["FOO"].as_deref(), Some("bar"));
        assert_eq!(old.source["flatpak"], true);
        assert_eq!(old.app_id, 42);
    }

    #[test]
    fn the_overlay_leaves_a_profile_when_it_is_turned_off() {
        let _folder = game_overlay::LAUNCHER_FOLDER.lock().unwrap();
        let mut fixture = Fixture::new();
        let mut saved = |choice: Option<bool>| {
            fixture.settings.overlay_enabled = choice;
            let (_, id) = fixture.export("Game");
            refresh_all_at(&fixture.root).unwrap();
            profile_io::universal(&fixture.profiles(), &id).unwrap().unwrap()
        };
        let on = saved(Some(true));
        assert!(on.command[0].ends_with(game_overlay::RUNNER));
        assert_eq!(on.command[1..], ["--", MARKER]);
        assert_eq!(on.environment["PELI_OVERLAY_GENERAL"].as_deref(), Some("1"));
        assert!(on.environment.contains_key("PELI_OVERLAY_CONFIG_ROOT"));
        let off = saved(Some(false));
        assert_eq!(off.command, [MARKER]);
        assert_eq!(off.environment["PELI_OVERLAY_DISABLED"].as_deref(), Some("1"));
        assert!(!off.environment.contains_key("PELI_OVERLAY_CONFIG_ROOT"));
    }

    #[test]
    fn a_profile_survives_when_the_overlay_cannot_be_installed_again() {
        let _folder = game_overlay::LAUNCHER_FOLDER.lock().unwrap();
        let mut fixture = Fixture::new();
        let (_, plain) = fixture.export("Plain");
        fixture.settings.overlay_enabled = Some(true);
        let (_, overlay) = fixture.export("Overlay");
        let file = format!("{plain}.json");
        fixture.rewrite(&plain, &file, |v| v["environment"] = serde_json::json!({}));
        let kept = fs::read(fixture.profiles().join(format!("{overlay}.json"))).unwrap();

        // Other people of this computer could change what the game loads from here.
        let component = paths::app_path("Overlay").unwrap();
        fs::set_permissions(&component, fs::Permissions::from_mode(0o755)).unwrap();
        let result = refresh_all_at(&fixture.root);
        fs::set_permissions(&component, fs::Permissions::from_mode(0o700)).unwrap();

        let error = result.unwrap_err();
        assert!(error.starts_with(&format!("{overlay}: ")) && !error.contains('\n'), "{error}");
        let after = fs::read(fixture.profiles().join(format!("{overlay}.json"))).unwrap();
        assert_eq!(after, kept);
        let plain = profile_io::universal(&fixture.profiles(), &plain).unwrap().unwrap();
        assert_eq!(plain.environment["FOO"].as_deref(), Some("bar"));
    }

    #[test]
    fn only_the_launcher_replaces_the_installed_helper() {
        let fixture = Fixture::new();
        fixture.export("Game");
        let installed = || fs::read(fixture.root.join("pelirun")).unwrap();
        refresh_all_at(&fixture.root).unwrap();
        assert_eq!(installed(), HELPER);
        update_helper_at(&fixture.root, Some(b"#!/bin/sh\n# newer\n")).unwrap();
        assert_eq!(installed(), b"#!/bin/sh\n# newer\n");
    }

    #[test]
    fn refreshing_keeps_the_addon_calls_written_by_another_version() {
        let mut fixture = Fixture::new();
        fixture.settings.addon_launch = serde_json::from_value(serde_json::json!({
            "example": {"enabled": true, "group": null, "data": {}},
        }))
        .unwrap();
        let (_, id) = fixture.export("Game");
        let call = ["/data/pelirun", "--addon", "example", "/config", "0.5.5", "{}", "--"];
        let file = format!("{id}.json");
        fixture.rewrite(&id, &file, |v| {
            let command = v["command"].as_array_mut().unwrap();
            command.splice(0..0, call.map(serde_json::Value::from));
        });
        refresh_all_at(&fixture.root).unwrap();
        let read = || profile_io::universal(&fixture.profiles(), &id).unwrap().unwrap();
        assert_eq!(read().command[..7], call);
        assert_eq!(read().command.len(), 8);
        // Exporting again with the integration turned off drops its call.
        let mut settings = fixture.settings.clone();
        settings.addon_launch.get_mut("example").unwrap().enabled = false;
        let game = fixture.base.join("Game");
        export_launch_profile_at(&fixture.root, Some(HELPER), "Game", &game, &settings).unwrap();
        assert_eq!(read().command.len(), 1);
    }

    #[test]
    fn removing_an_installation_leaves_the_other_profiles() {
        let fixture = Fixture::new();
        let (first, _) = fixture.export("First");
        let (second, _) = fixture.export("Second");
        fs::remove_dir_all(&first).unwrap();
        remove_installation_at(&fixture.root, &first).unwrap();
        let profiles = fixture.profiles();
        assert!(find(&profiles, first.to_str().unwrap()).unwrap().is_none());
        assert!(find(&profiles, second.to_str().unwrap()).unwrap().is_some());
        // Refreshing never recreates it, and an unused launcher folder is not created.
        refresh_all_at(&fixture.root).unwrap();
        assert!(!profiles.join("first.json").exists());
        let unused = fixture.base.join("unused");
        refresh_all_at(&unused).unwrap();
        update_helper_at(&unused, Some(HELPER)).unwrap();
        assert!(!unused.exists());
    }
}
