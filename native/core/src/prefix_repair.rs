//! Repairs a library entry: name, executable, Proton and prefix, preparing the prefix when needed.
use crate::{
    advanced_settings::AdvancedSettings,
    execution::ExecutionPaths,
    game_profiles::{GameProfile, ProfileKind},
    game_settings::{self, EntrySettings, SettingsInstalledEntry},
    installation_layout, installation_records,
    installation_validation::{absolute, validate_executable, validate_proton},
    prefix_preparation::{self, CANCELLED},
    prefix_processes::prefix_in_use,
    uninstall,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

pub struct RepairRequest {
    pub path: String,
    pub name: String,
    pub proton: String,
    pub prefix: String,
    pub executable: String,
}

pub struct Repaired {
    /// Written only when the prefix was updated.
    pub log: Option<PathBuf>,
    /// The entry as saved, or why the library kept the previous one.
    pub entry: Result<SettingsInstalledEntry, String>,
}

/// The prefix is only updated when it or the Proton changes. Game files are never touched.
pub fn repair_at(
    index: &Path,
    paths: &ExecutionPaths,
    request: RepairRequest,
    cancel: &AtomicBool,
) -> Result<Repaired, String> {
    let (_, record) = installation_records::record_of_at::<
        AdvancedSettings,
        GameProfile,
        ProfileKind,
    >(index, &request.path)?
    .ok_or("Jogo não registrado na biblioteca.")?;
    let entry = record
        .entries
        .into_iter()
        .find(|entry| entry.path == request.path)
        .ok_or("Jogo não registrado na biblioteca.")?;
    let prefix = selected_prefix(&request.prefix, &entry.prefix)?;
    let proton = validate_proton(&request.proton)?;
    let executable = validate_executable(&request.executable)?;
    let unchanged = prefix == Path::new(&entry.prefix)
        && Path::new(&entry.proton).canonicalize().ok().as_ref() == Some(&proton);
    let log = if unchanged {
        None
    } else {
        let roots = installation_records::destinations(index)?;
        uninstall::ensure_no_copy_dependents_at::<AdvancedSettings, ProfileKind>(
            index, &roots, &prefix,
        )?;
        let logs = installation_layout::destination_of(&prefix)
            .ok_or("Prefixo inválido.")?
            .join("logs");
        fs::create_dir_all(&logs)
            .map_err(|e| format!("Não foi possível preparar o prefixo: {e}"))?;
        let log = logs.join("installer.log");
        prefix_preparation::update(paths, &proton, &prefix, &log, &request.name, cancel).map_err(
            |error| match error.as_str() {
                CANCELLED => format!("Atualização do prefixo cancelada. Log: {}", log.display()),
                _ => error,
            },
        )?;
        if !prefix_preparation::initialized(&prefix) {
            return Err(format!(
                "O Proton não concluiu a preparação do prefixo. Log: {}",
                log.display()
            ));
        }
        Some(log)
    };
    // The same program inside the new prefix, when it is there.
    let executable = executable
        .strip_prefix(&entry.prefix)
        .map(|relative| prefix.join(relative))
        .ok()
        .filter(|path| path.is_file())
        .unwrap_or(executable);
    let entry = game_settings::update_settings_at(
        index,
        EntrySettings {
            advanced: None,
            prefix: Some(prefix.to_string_lossy().into_owned()),
            path: request.path,
            name: request.name,
            proton: proton.to_string_lossy().into_owned(),
            executable: executable.to_string_lossy().into_owned(),
        },
        prefix_in_use,
    );
    Ok(Repaired { log, entry })
}

fn selected_prefix(requested: &str, current: &str) -> Result<PathBuf, String> {
    let selected = absolute(requested)?;
    if selected == Path::new(current) {
        let real = fs::symlink_metadata(&selected)
            .is_ok_and(|meta| meta.is_dir() && !meta.file_type().is_symlink());
        return if real {
            Ok(selected)
        } else {
            Err("Prefixo inválido.".into())
        };
    }
    let selected = uninstall::resolve_prefix(requested, false)?;
    if prefix_in_use(&selected) {
        return Err("Encerre os programas deste prefixo antes de alterá-lo.".into());
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::installation_validation::InstallationRequest;

    struct Fixture {
        root: PathBuf,
        index: PathBuf,
        paths: ExecutionPaths,
        prefix: PathBuf,
        executable: PathBuf,
    }

    impl Fixture {
        fn new(entry_proton: &str) -> (Self, String) {
            let root =
                std::env::temp_dir().join(format!("peligames-repair-{}", uuid::Uuid::new_v4()));
            let config = root.join("config/PeliGames");
            let fixture = Self {
                index: crate::paths::layout::join(&config, "installed-destinations.json"),
                paths: ExecutionPaths::at(&config, &root.join("home")),
                prefix: root.join("prefix"),
                executable: root.join("prefix/drive_c/game.exe"),
                root,
            };
            fs::create_dir_all(&fixture.root).unwrap();
            let external = fixture.root.join("external.exe");
            fs::write(&external, b"MZ").unwrap();
            let entry = installation_records::add_at::<AdvancedSettings, GameProfile, ProfileKind>(
                &fixture.index,
                InstallationRequest {
                    name: "Jogo".into(),
                    directory: fixture.prefix.to_string_lossy().into_owned(),
                    executable: external.to_string_lossy().into_owned(),
                    proton: fixture.runner(entry_proton, "exit 9"),
                    cover_url: None,
                },
            )
            .unwrap();
            fs::create_dir_all(fixture.executable.parent().unwrap()).unwrap();
            fs::write(&fixture.executable, b"MZ").unwrap();
            fs::write(fixture.prefix.join("system.reg"), "registry").unwrap();
            (fixture, entry.path)
        }

        fn runner(&self, name: &str, script: &str) -> String {
            let runner = self.root.join(name);
            fs::create_dir_all(runner.join("bin")).unwrap();
            for (file, script) in [("wine", script), ("wineserver", "exit 0")] {
                let draft = runner.join(file);
                fs::write(&draft, format!("#!/bin/sh\n{script}\n")).unwrap();
                // Written by another process: a test starting a program meanwhile would inherit
                // a descriptor of ours, and the script would be refused as "Text file busy".
                let installed = std::process::Command::new("install")
                    .args(["-m", "755"])
                    .arg(&draft)
                    .arg(runner.join("bin").join(file))
                    .status()
                    .unwrap();
                assert!(installed.success());
            }
            runner
                .canonicalize()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        }

        fn request(&self, path: &str, proton: String, prefix: &Path) -> RepairRequest {
            RepairRequest {
                path: path.into(),
                name: "Renomeado".into(),
                proton,
                prefix: prefix.to_string_lossy().into_owned(),
                executable: self.executable.to_string_lossy().into_owned(),
            }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn repair(fixture: &Fixture, request: RepairRequest) -> Result<Repaired, String> {
        repair_at(
            &fixture.index,
            &fixture.paths,
            request,
            &AtomicBool::new(false),
        )
    }

    #[test]
    fn the_same_proton_and_prefix_only_change_the_library() {
        let (fixture, path) = Fixture::new("first");
        // Its runner fails, so running it would refuse the repair.
        let proton = fixture.root.join("first").to_string_lossy().into_owned();
        let repaired = repair(&fixture, fixture.request(&path, proton, &fixture.prefix)).unwrap();
        assert!(repaired.log.is_none());
        let entry = repaired.entry.unwrap();
        assert_eq!(entry.name, "Renomeado");
        assert_eq!(Path::new(&entry.executable), fixture.executable);
    }

    #[test]
    fn another_proton_updates_the_prefix_before_it_is_saved() {
        let (fixture, path) = Fixture::new("first");
        let failing = fixture.runner("failing", "exit 4");
        let error = repair(&fixture, fixture.request(&path, failing, &fixture.prefix))
            .err()
            .unwrap();
        assert!(error.contains("Some(4)"));

        let second = fixture.runner("second", "printf '%s' \"$*\" > \"$WINEPREFIX/ran\"");
        let repaired = repair(
            &fixture,
            fixture.request(&path, second.clone(), &fixture.prefix),
        )
        .unwrap();
        assert!(repaired.log.unwrap().is_file());
        assert_eq!(repaired.entry.unwrap().proton, second);
        assert_eq!(
            fs::read_to_string(fixture.prefix.join("ran")).unwrap(),
            "wineboot -u"
        );
    }

    #[test]
    fn another_prefix_keeps_the_same_program_and_must_be_a_real_one() {
        let (fixture, path) = Fixture::new("first");
        let runner = fixture.runner("second", "exit 0");
        let empty = fixture.root.join("empty");
        fs::create_dir(&empty).unwrap();
        assert!(repair(&fixture, fixture.request(&path, runner.clone(), &empty)).is_err());

        let other = fixture.root.join("other/pfx");
        fs::create_dir_all(other.join("drive_c")).unwrap();
        fs::write(other.join("system.reg"), "registry").unwrap();
        fs::write(other.join("drive_c/game.exe"), b"MZ").unwrap();
        let entry = repair(&fixture, fixture.request(&path, runner, &other))
            .unwrap()
            .entry
            .unwrap();
        assert_eq!(Path::new(&entry.prefix), other);
        assert_eq!(Path::new(&entry.executable), other.join("drive_c/game.exe"));
        assert!(fixture.executable.is_file());
    }

    #[test]
    fn a_cancelled_update_keeps_the_entry_as_it_was() {
        let (fixture, path) = Fixture::new("first");
        let slow = fixture.runner("slow", "touch \"$WINEPREFIX/started\"; sleep 60");
        let request = fixture.request(&path, slow, &fixture.prefix);
        let cancel = AtomicBool::new(false);
        let error = std::thread::scope(|scope| {
            let repair =
                scope.spawn(|| repair_at(&fixture.index, &fixture.paths, request, &cancel));
            while !fixture.prefix.join("started").exists() && !repair.is_finished() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            cancel.store(true, std::sync::atomic::Ordering::Release);
            repair.join().unwrap().err().unwrap()
        });
        assert!(
            error.starts_with("Atualização do prefixo cancelada."),
            "{error}"
        );
        let (_, record) = installation_records::record_of_at::<
            AdvancedSettings,
            GameProfile,
            ProfileKind,
        >(&fixture.index, &path)
        .unwrap()
        .unwrap();
        assert_eq!(record.entries[0].name, "Jogo");
    }
}
