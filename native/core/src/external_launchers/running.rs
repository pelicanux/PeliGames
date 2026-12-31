//! A launcher that is already open starts the game in its own environment, so nothing set in the
//! command of this one reaches it.
use super::{LaunchTarget, has_command_wrapper, read_saved_external_settings};
use crate::{addon_launch, advanced_settings::AdvancedSettings, mangohud_config};
use std::{
    fs,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
};

/// Refuses to open a game whose adjustments would be lost in the launcher that is open now.
/// `mangohud` is the profile folder in use.
pub fn check_launcher_closed(
    root: &Path,
    config_root: &Path,
    mangohud: &Path,
    target: &LaunchTarget<'_>,
) -> Result<(), String> {
    check_at(Path::new("/proc"), root, config_root, mangohud, target)
}

fn check_at(
    proc: &Path,
    root: &Path,
    config_root: &Path,
    mangohud: &Path,
    target: &LaunchTarget<'_>,
) -> Result<(), String> {
    let programs = programs(target.launcher);
    if programs.is_empty() {
        return Ok(());
    }
    let saved = read_saved_external_settings(root, config_root, target.external_id);
    // Some launchers keep the runner of their games, so a version saved here was never chosen here.
    let chosen_proton = !target.native_linux
        && !super::keeps_runner(target.launcher)
        && saved.as_ref().is_some_and(|saved| saved.proton.is_some());
    let advanced = saved.map(|saved| saved.advanced).unwrap_or_default();
    // A sandboxed launcher never receives the add-ons, open or closed.
    let needed = if target.flatpak {
        has_local_adjustments(&advanced)
    } else {
        needs_environment(&advanced, root)?
    };
    let monitored = advanced.mangohud_enabled != Some(false)
        && mangohud_config::global_enabled_at(mangohud)?;
    let config = mangohud.join("MangoHud.conf");
    let adjusted = chosen_proton || needed;
    if (adjusted && open(proc, programs, None))
        || (monitored && open(proc, programs, Some(&config)))
    {
        return Err(format!(
            "Feche {} antes de iniciar por aqui para aplicar os ajustes avançados do PeliGames. Um launcher que já está aberto não recebe o novo ambiente de execução.",
            target.launcher
        ));
    }
    Ok(())
}

/// Whether these adjustments only reach a game through the environment of its command.
pub fn needs_environment(settings: &AdvancedSettings, root: &Path) -> Result<bool, String> {
    // Judged as the command will be: an old script is worth what its add-on is worth now.
    let mut settings = settings.clone();
    addon_launch::migrate(&mut settings, root);
    Ok(has_local_adjustments(&settings) || addon_launch::takes_part(&settings, root)?)
}

/// Steam and Epic games do not depend on the environment of this command.
fn programs(launcher: &str) -> &'static [&'static str] {
    match launcher {
        "Heroic" => &["heroic", "heroicgameslauncher"],
        "Lutris" => &["lutris"],
        "Bottles" => &["bottles"],
        super::BATTLE_NET => &["openbattlenet"],
        "Faugus" => &["faugus-launcher", "faugus-run"],
        _ => &[],
    }
}

fn has_local_adjustments(settings: &AdvancedSettings) -> bool {
    settings.overlay_enabled == Some(true)
        || settings.background_fps.is_some()
        || settings.mangohud_enabled == Some(true)
        || settings.mangohud_fps_limit.is_some_and(|limit| limit > 0)
        || settings
            .launch_options
            .as_deref()
            .is_some_and(|line| !line.trim().is_empty())
        || settings.options.iter().any(|(id, enabled)| {
            *enabled && (id != "dll_overrides" || !settings.dll_overrides.trim().is_empty())
        })
        || has_command_wrapper(settings)
}

/// With `monitoring`, a launcher that already carries that MangoHud profile does not count.
fn open(proc: &Path, programs: &[&str], monitoring: Option<&Path>) -> bool {
    let Ok(entries) = fs::read_dir(proc) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let numeric = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.bytes().all(|b| b.is_ascii_digit()));
        let ours = entry
            .metadata()
            .is_ok_and(|meta| meta.uid() == unsafe { libc::getuid() });
        let process = entry.path();
        numeric
            && ours
            && runs(&process, programs)
            && !monitoring.is_some_and(|config| monitored_with(&process, config))
    })
}

/// Scripts show their interpreter as the executable, so the first words count too.
fn runs(process: &Path, programs: &[&str]) -> bool {
    let known = |path: &Path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| programs.contains(&name.to_ascii_lowercase().as_str()))
    };
    fs::read_link(process.join("exe")).is_ok_and(|executable| known(&executable))
        || fs::read(process.join("cmdline"))
            .unwrap_or_default()
            .split(|byte| *byte == 0)
            .take(3)
            .filter_map(|word| std::str::from_utf8(word).ok())
            .any(|word| known(Path::new(word)))
}

fn monitored_with(process: &Path, config: &Path) -> bool {
    let environment = fs::read(process.join("environ")).unwrap_or_default();
    let has = |expected: &[u8]| environment.split(|byte| *byte == 0).any(|entry| entry == expected);
    has(b"MANGOHUD=1")
        && has(&[b"MANGOHUD_CONFIGFILE=", config.as_os_str().as_bytes()].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::addon_launch::fixture;
    use peligames_addon_kit::manifest::Category;
    use serde_json::json;
    use std::path::PathBuf;

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let base =
                std::env::temp_dir().join(format!("peligames-running-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(base.join("proc")).unwrap();
            Self(base)
        }
        fn process(&self, pid: &str, words: &[&str], environment: &str) {
            let folder = self.0.join("proc").join(pid);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("cmdline"), words.join("\0")).unwrap();
            fs::write(folder.join("environ"), environment).unwrap();
        }
        fn close(&self, pid: &str) {
            fs::remove_dir_all(self.0.join("proc").join(pid)).unwrap();
        }
        fn mangohud(&self) -> PathBuf {
            self.0.join("MangoHUD")
        }
        fn check(&self, launcher: &str, saved: serde_json::Value) -> Result<(), String> {
            self.check_in(launcher, saved, false)
        }
        fn check_sandboxed(&self, launcher: &str, saved: serde_json::Value) -> Result<(), String> {
            self.check_in(launcher, saved, true)
        }
        fn check_in(
            &self,
            launcher: &str,
            mut saved: serde_json::Value,
            flatpak: bool,
        ) -> Result<(), String> {
            saved["schema_version"] = 2.into();
            let path = crate::paths::layout::join(&self.0, "external-game-settings.json");
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, json!({"game": saved}).to_string()).unwrap();
            let target =
                LaunchTarget { launcher, external_id: Some("game"), flatpak, ..Default::default() };
            check_at(&self.0.join("proc"), &self.0, &self.0, &self.mangohud(), &target)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn an_open_launcher_is_refused_only_when_the_game_has_adjustments() {
        let fixture = Fixture::new();
        let overlay = json!({"overlay_enabled": true});
        fixture.process("10", &["/usr/bin/firefox", "--profile=heroic"], "");
        fixture.process("self", &["/opt/Heroic/heroic"], "");
        fixture.check("Heroic", overlay.clone()).unwrap();

        fixture.process("20", &["/opt/Heroic/heroic", "--no-gui"], "");
        fixture.process("30", &["/usr/bin/python3", "/usr/bin/lutris"], "");
        for launcher in ["Heroic", "Lutris"] {
            let error = fixture.check(launcher, overlay.clone()).unwrap_err();
            assert!(error.starts_with(&format!("Feche {launcher} antes")), "{error}");
        }
        for adjusted in [
            json!({"mangohud_fps_limit": 60}),
            json!({"launch_options": "FOO=bar"}),
            json!({"options": {"gamemode": true}}),
            json!({"wrappers": [{"program": "tool", "arguments": "", "enabled": true}]}),
            json!({"proton": "/runners/Proton"}),
        ] {
            assert!(fixture.check("Heroic", adjusted.clone()).is_err(), "{adjusted}");
        }

        fixture.process("35", &["/usr/bin/python3", "/usr/bin/bottles"], "");
        fixture.check("Bottles", json!({"proton": "/runners/Proton"})).unwrap();
        assert!(fixture.check("Bottles", overlay.clone()).is_err());

        let untouched = json!({
            "overlay_enabled": false,
            "options": {"gamemode": false, "dll_overrides": true},
        });
        fixture.check("Heroic", untouched).unwrap();
        // A closed launcher starts with the new environment, and Steam reads a profile instead.
        fixture.check("Faugus", overlay.clone()).unwrap();
        fixture.process("40", &["/usr/bin/steam"], "");
        fixture.check("Steam", overlay.clone()).unwrap();
        fixture.close("20");
        fixture.check("Heroic", overlay).unwrap();
    }

    #[test]
    fn a_selected_addon_counts_only_while_it_would_really_open_with_the_game() {
        let f = Fixture::new();
        f.process("20", &["/usr/bin/lutris"], "");
        let selected = json!({"addon_launch": {
            "frames": {"enabled": true, "group": "frame-generation", "data": {"enabled": true}},
        }});
        f.check("Lutris", selected.clone()).unwrap();
        fixture::install(&f.0, "frames", Some(Category::FrameGeneration), true);
        assert!(f.check("Lutris", selected.clone()).is_err());
        f.check_sandboxed("Lutris", selected.clone()).unwrap();
        fixture::enable(&f.0, "frames", false);
        f.check("Lutris", selected).unwrap();

        // An old script is worth its add-on, plus the overlay it used to load.
        let mut script = json!({"wrappers": [
            {"program": fixture::old_script(&f.0, "frames"), "arguments": "", "enabled": true},
        ]});
        assert!(f.check("Lutris", script.clone()).is_err());
        script["overlay_enabled"] = false.into();
        f.check("Lutris", script.clone()).unwrap();
        fixture::enable(&f.0, "frames", true);
        assert!(f.check("Lutris", script).is_err());
    }

    #[test]
    fn global_monitoring_accepts_a_launcher_that_already_carries_it() {
        let fixture = Fixture::new();
        let mut profile = mangohud_config::defaults();
        profile.insert("launcher_enabled".into(), true.into());
        fs::create_dir_all(fixture.mangohud()).unwrap();
        mangohud_config::write_in(&fixture.mangohud(), &profile, false).unwrap();
        let config = fixture.mangohud().join("MangoHud.conf");
        let plain = json!({});
        fixture.process("20", &["/opt/Heroic/heroic"], "PATH=/usr/bin");
        assert!(fixture.check("Heroic", plain.clone()).is_err());
        fixture.check("Heroic", json!({"mangohud_enabled": false})).unwrap();
        fixture.process(
            "20",
            &["/opt/Heroic/heroic"],
            &format!("MANGOHUD=1\0MANGOHUD_CONFIGFILE={}", config.display()),
        );
        fixture.check("Heroic", plain).unwrap();
        // That launcher still lacks what only this game asks for.
        assert!(fixture.check("Heroic", json!({"mangohud_fps_limit": 60})).is_err());
    }
}
