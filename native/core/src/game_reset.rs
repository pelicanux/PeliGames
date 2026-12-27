//! Reset only the settings owned by the selected details tab.

use crate::{
    addon_launch,
    advanced_settings::{AdvancedSettings, GamescopeSettings},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Section {
    Overlay,
    Options,
    Advanced,
    All,
}

pub fn frame_wrapper(program: &str) -> bool {
    program.contains("/FrameGeneration/profiles/") && program.ends_with(".sh")
}

pub fn settings(mut value: AdvancedSettings, section: Section) -> AdvancedSettings {
    if matches!(section, Section::All | Section::Options) {
        value.launch_options = None;
        value.dll_overrides.clear();
        value.options.insert("dll_overrides".into(), false);
        value.options.insert("steam_client".into(), false);
    }
    if matches!(section, Section::All | Section::Overlay) {
        value.overlay_enabled = None;
        value.background_fps = None;
    }
    if matches!(section, Section::All | Section::Advanced) {
        for (key, enabled) in value.options.iter_mut() {
            if !matches!(
                key.as_str(),
                "dll_overrides" | "steam_client" | "mangohud" | "mangohud_env"
            ) {
                *enabled = false;
            }
        }
        value.option_values.clear();
        value.gamescope = GamescopeSettings {
            model_version: 2,
            ..Default::default()
        };
        value.launch_backend = "system".into();
        value.wrappers.retain(|w| frame_wrapper(&w.program));
    }
    if section == Section::All {
        addon_launch::turn_off_all(&mut value);
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advanced_settings::LaunchWrapper;

    fn configured() -> AdvancedSettings {
        let mut s = AdvancedSettings::default();
        for v in s.options.values_mut() {
            *v = true;
        }
        s.launch_options = Some("CUSTOM=1 %command%".into());
        s.dll_overrides = "dxgi=n,b".into();
        s.mangohud_enabled = Some(true);
        s.mangohud_fps_limit = Some(60);
        s.overlay_enabled = Some(true);
        s.background_fps = Some(30);
        s.wrappers = vec![
            LaunchWrapper {
                program: "/config/FrameGeneration/profiles/game-12345678.sh".into(),
                arguments: String::new(),
                enabled: true,
            },
            LaunchWrapper {
                program: "/usr/bin/custom".into(),
                arguments: String::new(),
                enabled: true,
            },
        ];
        s
    }

    #[test]
    fn tab_resets_do_not_discard_other_tabs() {
        let original = configured();
        let options = settings(original.clone(), Section::Options);
        assert!(options.launch_options.is_none());
        assert!(options.dll_overrides.is_empty());
        assert_eq!(options.mangohud_fps_limit, Some(60));
        assert_eq!(options.options["wayland"], true);
        assert_eq!(options.wrappers.len(), 2);
        assert!(options.wrappers.iter().all(|wrapper| wrapper.enabled));

        let advanced = settings(original.clone(), Section::Advanced);
        assert_eq!(advanced.launch_options, original.launch_options);
        assert_eq!(advanced.dll_overrides, original.dll_overrides);
        assert_eq!(advanced.mangohud_enabled, Some(true));
        assert!(!advanced.options["wayland"]);
        assert_eq!(advanced.overlay_enabled, Some(true));
        assert_eq!(advanced.background_fps, Some(30));
        assert_eq!(advanced.wrappers.len(), 1);
        assert!(frame_wrapper(&advanced.wrappers[0].program) && advanced.wrappers[0].enabled);

        let overlay = settings(original.clone(), Section::Overlay);
        assert_eq!(overlay.mangohud_enabled, Some(true));
        assert_eq!(overlay.mangohud_fps_limit, Some(60));
        assert_eq!(overlay.overlay_enabled, None);
        assert_eq!(overlay.background_fps, None);
        assert_eq!(overlay.launch_options, original.launch_options);

        let all = settings(original, Section::All);
        assert!(all.launch_options.is_none());
        assert_eq!(all.mangohud_fps_limit, Some(60));
        assert_eq!(all.mangohud_enabled, Some(true));
        assert_eq!(all.overlay_enabled, None);
        assert!(all.options["mangohud"]);
        assert!(all.options["mangohud_env"]);
        // Turned off instead of removed, so that the add-on keeps what it had saved.
        assert_eq!(all.wrappers.len(), 1);
        assert!(frame_wrapper(&all.wrappers[0].program) && !all.wrappers[0].enabled);
    }
}
