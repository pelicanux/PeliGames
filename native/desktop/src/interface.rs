//! Typed settings corresponding to ThemeProvider, accentTheme and glassPreferences.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InterfaceTheme {
    #[default]
    Standard,
    Hackerman,
    NeonWave,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    Red,
    Orange,
    Yellow,
    Green,
    #[default]
    Blue,
    Indigo,
    Violet,
}
impl Accent {
    pub fn color(self) -> u32 {
        match self {
            Self::Red => 0xed1c24,
            Self::Orange => 0xf97316,
            Self::Yellow => 0xeab308,
            Self::Green => 0x22c55e,
            Self::Blue => 0x169bff,
            Self::Indigo => 0x6366f1,
            Self::Violet => 0xa855f7,
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Indigo => "indigo",
            Self::Violet => "violet",
        }
    }
    pub const ALL: [Self; 7] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Indigo,
        Self::Violet,
    ];
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaunchEffect {
    #[default]
    Smooth,
    Shrink,
    Shatter,
    Particles,
    Freeze,
    Aquarium,
    Penguin,
    #[serde(alias = "none")]
    Disabled,
}
impl LaunchEffect {
    pub fn free(self) -> bool {
        matches!(self, Self::Smooth | Self::Disabled)
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Smooth => "smooth",
            Self::Shrink => "shrink",
            Self::Shatter => "shatter",
            Self::Particles => "particles",
            Self::Freeze => "freeze",
            Self::Aquarium => "aquarium",
            Self::Penguin => "penguin",
            Self::Disabled => "disabled",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenRGB {
    pub enabled: bool,
    pub port: u16,
    pub device: String,
    pub zone: i32,
}
impl Default for OpenRGB {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 6742,
            device: String::new(),
            zone: -1,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: InterfaceTheme,
    pub appearance: Appearance,
    pub accent: Accent,
    pub windows: u8,
    pub backdrop: u8,
    pub launch_effect: LaunchEffect,
    pub openrgb: OpenRGB,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: InterfaceTheme::Standard,
            appearance: Appearance::Dark,
            accent: Accent::Blue,
            windows: 50,
            backdrop: 50,
            launch_effect: LaunchEffect::Smooth,
            openrgb: OpenRGB::default(),
        }
    }
}
impl Preferences {
    pub fn validate(&self) -> Result<(), String> {
        if self.windows > 100 || self.backdrop > 100 {
            return Err("Efeito de vidro deve estar entre 0 e 100.".into());
        }
        if self.openrgb.port == 0 || self.openrgb.zone < -1 {
            return Err("Configuração OpenRGB inválida.".into());
        }
        Ok(())
    }
    // Entitlements are verified by the account integration, never read from user settings.
    pub fn effective_theme(&self, entitled: bool) -> InterfaceTheme {
        if entitled {
            self.theme
        } else {
            InterfaceTheme::Standard
        }
    }
    pub fn effective_effect(&self, entitled: bool) -> LaunchEffect {
        if entitled || self.launch_effect.free() {
            self.launch_effect
        } else {
            LaunchEffect::Smooth
        }
    }
}
/// openrgbColor.ts: lift dim LED colors, then adjust contrast for the selected appearance.
pub fn readable_rgb(mut color: [u8; 3], appearance: Appearance) -> u32 {
    let peak = *color.iter().max().unwrap();
    if peak > 0 && peak < 184 {
        color = color.map(|v| (v as f64 * 184. / peak as f64).round() as u8);
    }
    fn luminance(c: [u8; 3]) -> f64 {
        let c = c.map(|v| {
            let s = v as f64 / 255.;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        });
        c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
    }
    for _ in 0..20 {
        let l = luminance(color);
        let dark = appearance == Appearance::Dark;
        if (dark && l >= 0.21) || (!dark && l <= 0.12) {
            break;
        }
        let target = if dark { 255. } else { 0. };
        color = color.map(|v| (v as f64 + (target - v as f64) * 0.12).round() as u8);
    }
    ((color[0] as u32) << 16) | ((color[1] as u32) << 8) | color[2] as u32
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_round_trip_and_entitlements_cannot_be_forged() {
        let mut p = Preferences::default();
        p.theme = InterfaceTheme::Hackerman;
        p.launch_effect = LaunchEffect::Shatter;
        let saved = serde_json::to_string(&p).unwrap();
        let p: Preferences = serde_json::from_str(&saved).unwrap();
        assert_eq!(p.effective_theme(false), InterfaceTheme::Standard);
        assert_eq!(p.effective_effect(false), LaunchEffect::Smooth);
        assert_eq!(p.effective_theme(true), InterfaceTheme::Hackerman);
        assert_eq!(
            serde_json::from_str::<LaunchEffect>("\"none\"").unwrap(),
            LaunchEffect::Disabled
        );
    }
    #[test]
    fn invalid_ranges_are_rejected() {
        let mut p = Preferences::default();
        p.windows = 101;
        assert!(p.validate().is_err());
        p.windows = 50;
        p.openrgb.port = 0;
        assert!(p.validate().is_err());
    }
    #[test]
    fn led_colors_follow_the_original_readability_rules() {
        assert_eq!(readable_rgb([255, 0, 0], Appearance::Dark), 0xff0000);
        assert_ne!(readable_rgb([0, 0, 0], Appearance::Dark), 0);
        assert_ne!(readable_rgb([255, 255, 255], Appearance::Light), 0xffffff);
    }
}
