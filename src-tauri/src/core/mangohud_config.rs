//! Compatibility adapter; renderer and profile persistence are shared.
pub use peligames_core::mangohud_config::*;
#[cfg(test)]mod legacy_tests {use super::*;
    #[test]
    fn saved_snapshot_survives_roundtrip_and_rejects_unknown_options() {
        let mut advanced = crate::core::advanced_settings::AdvancedSettings::default();
        advanced.mangohud_preset=Some(super::super::mangohud_presets::Preset {name:"Cópia independente".into(),settings:defaults()});
        let restored:crate::core::advanced_settings::AdvancedSettings=serde_json::from_value(serde_json::to_value(&advanced).unwrap()).unwrap();
        assert_eq!(restored.mangohud_preset.as_ref().unwrap().name,"Cópia independente");
        restored.validate().unwrap();
        let reset=crate::core::game_reset::settings(restored,crate::core::game_reset::Section::All);
        assert!(reset.mangohud_preset.is_some());
        advanced.mangohud_preset.as_mut().unwrap().settings.insert("unknown_setting".into(),true.into());
        assert!(advanced.validate().is_err());
    }
}
