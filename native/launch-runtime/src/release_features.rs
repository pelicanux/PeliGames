//! Shared publication switch, read by PeliRun and by the launcher. The committed release is
//! restricted; local work can restore the JSON switch without changing the published
//! source/artifacts.
use std::{collections::BTreeMap, path::Path, sync::OnceLock};

pub const OVERLAY_RUNNER: &str = "peligames-overlay-run";
const OVERLAY_VARIABLES: &str = "PELI_OVERLAY_";

pub fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        serde_json::from_str::<serde_json::Value>(include_str!("../release-features.json"))
            .ok()
            .and_then(|v| {
                v.get("experimental_frame_generation")
                    .and_then(|v| v.as_bool())
            })
            .unwrap_or(false)
    })
}

pub fn experimental_program(program: &str) -> bool {
    let p = Path::new(program);
    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
    (program.contains("/FrameGeneration/profiles/") && name.ends_with(".sh"))
        || matches!(
            name,
            OVERLAY_RUNNER
                | "mako-run"
                | "mako-launch"
                | "lsfg"
                | "lsfg-vk"
                | "peligames-framegen-host"
        )
}
/// Filter old profiles at execution, without erasing their saved configuration.
pub fn restrict(
    command: &mut Vec<String>,
    environment: &mut BTreeMap<String, Option<String>>,
    allow: bool,
) {
    if allow {
        return;
    }
    remove_wrappers(command, experimental_program);
    environment.retain(|key, _| {
        !(key.starts_with("MAKO_")
            || key.starts_with("LSFG_")
            || key.starts_with("AFMF_")
            || key.starts_with(OVERLAY_VARIABLES)
            || matches!(
                key.as_str(),
                "ENABLE_MAKO" | "ENABLE_LSFG" | "ENABLE_LSFGVK" | "DISABLE_AFMF"
            ))
    });
    for key in [
        "LD_PRELOAD",
        "LD_AUDIT",
        "VK_INSTANCE_LAYERS",
        "VK_LAYER_PATH",
        "VK_ADD_LAYER_PATH",
        "VK_IMPLICIT_LAYER_PATH",
        "VK_ADD_IMPLICIT_LAYER_PATH",
    ] {
        if let Some(Some(value)) = environment.get_mut(key) {
            let kept = value
                .split(|c: char| c == ':' || (key.starts_with("LD_") && c.is_ascii_whitespace()))
                .filter(|s| {
                    !s.is_empty()
                        && !s.contains("/FrameGeneration/")
                        && !s.contains("peligames_game_overlay")
                        && !s.contains("peligames_overlay_audit")
                        && !s.starts_with("VK_LAYER_MAKO")
                        && !s.starts_with("VK_LAYER_LSFG")
                        && !matches!(
                            *s,
                            "VK_LAYER_AFMF"
                                | "VK_LAYER_PELIGAMES_overlay"
                                | "VK_LAYER_PELIGAMES_present_counter"
                        )
                })
                .collect::<Vec<_>>()
                .join(":");
            if kept.is_empty() {
                *environment.get_mut(key).unwrap() = None;
            } else {
                *value = kept;
            }
        }
    }
}
/// A profile outlives the overlay it points at: without its files, the game opens without it.
pub fn drop_missing_overlay(
    command: &mut Vec<String>,
    environment: &mut BTreeMap<String, Option<String>>,
) {
    let missing = |word: &str| {
        let path = Path::new(word);
        path.is_absolute()
            && path.file_name().is_some_and(|name| name == OVERLAY_RUNNER)
            && !path.is_file()
    };
    if command.iter().any(|word| missing(word)) {
        remove_wrappers(command, missing);
        environment.retain(|key, _| !key.starts_with(OVERLAY_VARIABLES));
    }
}

/// Removes each matching program together with the `--` that follows it.
fn remove_wrappers(command: &mut Vec<String>, matches: impl Fn(&str) -> bool) {
    let mut skip_separator = false;
    command.retain(|word| {
        if std::mem::take(&mut skip_separator) && word == "--" {
            return false;
        }
        skip_separator = matches(word);
        !skip_separator
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_profile_keeps_game_dlss_and_hud_without_experimental_loading() {
        let mut command = vec![
            "/c/FrameGeneration/profiles/pal.sh".into(),
            "mangohud".into(),
            "__PELIGAMES_STEAM_COMMAND__".into(),
        ];
        let mut env = BTreeMap::from([
            ("ENABLE_MAKO".into(), Some("1".into())), ("MAKO_CONFIG".into(), Some("/c/a.toml".into())),
            ("VK_INSTANCE_LAYERS".into(), Some("VK_LAYER_MAKO_render:VK_LAYER_DLSSNR_int4:VK_LAYER_PELIGAMES_overlay:VK_LAYER_MANGOHUD_overlay_x86_64".into())),
            ("LD_PRELOAD".into(), Some("/c/libpeligames_game_overlay.so /steam/gameoverlayrenderer.so".into())),
            ("WINEDLLOVERRIDES".into(), Some("dxgi=n,b".into()))]);
        restrict(&mut command, &mut env, false);
        assert_eq!(command, ["mangohud", "__PELIGAMES_STEAM_COMMAND__"]);
        assert!(!env.contains_key("ENABLE_MAKO"));
        assert_eq!(
            env["VK_INSTANCE_LAYERS"].as_deref(),
            Some("VK_LAYER_DLSSNR_int4:VK_LAYER_MANGOHUD_overlay_x86_64")
        );
        assert_eq!(
            env["LD_PRELOAD"].as_deref(),
            Some("/steam/gameoverlayrenderer.so")
        );
        assert_eq!(env["WINEDLLOVERRIDES"].as_deref(), Some("dxgi=n,b"));
    }
    #[test]
    fn restricted_profile_removes_explicit_afmf_and_counter_but_keeps_other_mods() {
        let mut command = vec!["marker".into()];
        let mut env = BTreeMap::from([
            ("AFMF_ASYNC".into(), Some("1".into())),
            ("DISABLE_AFMF".into(), Some("1".into())),
            (
                "VK_INSTANCE_LAYERS".into(),
                Some("VK_LAYER_NR:VK_LAYER_AFMF:VK_LAYER_PELIGAMES_present_counter".into()),
            ),
        ]);
        restrict(&mut command, &mut env, false);
        assert_eq!(env["VK_INSTANCE_LAYERS"].as_deref(), Some("VK_LAYER_NR"));
        assert!(!env.contains_key("AFMF_ASYNC") && !env.contains_key("DISABLE_AFMF"));
    }
    #[test]
    fn local_switch_preserves_experimental_settings() {
        let mut c = vec!["/c/FrameGeneration/profiles/pal.sh".into(), "marker".into()];
        let mut e = BTreeMap::from([("ENABLE_MAKO".into(), Some("1".into()))]);
        let before = (c.clone(), e.clone());
        restrict(&mut c, &mut e, true);
        assert_eq!((c, e), before);
    }
    #[test]
    fn a_missing_overlay_leaves_the_rest_of_the_command() {
        let folder = std::env::temp_dir().join(format!("pelirun-overlay-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let runner = folder.join(OVERLAY_RUNNER);
        std::fs::write(&runner, b"").unwrap();
        let profile = || {
            (
                vec![
                    "/usr/bin/mangohud".to_string(),
                    runner.to_str().unwrap().into(),
                    "--".into(),
                    "/c/FrameGeneration/profiles/pal.sh".into(),
                    "marker".into(),
                ],
                BTreeMap::from([
                    ("PELI_OVERLAY_GENERAL".to_string(), Some("1".to_string())),
                    ("PELI_OVERLAY_CONFIG_ROOT".into(), Some("/c".into())),
                    ("ENABLE_MAKO".into(), Some("1".into())),
                ]),
            )
        };
        let (mut command, mut environment) = profile();
        drop_missing_overlay(&mut command, &mut environment);
        assert_eq!((command, environment), profile());

        std::fs::remove_dir_all(&folder).unwrap();
        let (mut command, mut environment) = profile();
        drop_missing_overlay(&mut command, &mut environment);
        assert_eq!(
            command,
            ["/usr/bin/mangohud", "/c/FrameGeneration/profiles/pal.sh", "marker"]
        );
        assert_eq!(environment.into_keys().collect::<Vec<_>>(), ["ENABLE_MAKO"]);
    }
}
