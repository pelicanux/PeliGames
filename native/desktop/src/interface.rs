//! Typed settings corresponding to ThemeProvider, accentTheme and glassPreferences.
use crate::color::{Hsv, Limits};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InterfaceTheme {
    #[default]
    Standard,
    Hackerman,
    NeonWave,
    PixelValley,
    Cartridge,
    SixteenBits,
}
impl InterfaceTheme {
    /// Themes with their own colors, which the synced lights do not change.
    pub fn has_fixed_colors(self) -> bool {
        matches!(self, Self::Hackerman | Self::PixelValley | Self::Cartridge | Self::SixteenBits)
    }
    /// Whether the theme is light, when it does not leave the choice to the person.
    pub fn own_appearance(self) -> Option<Appearance> {
        match self {
            Self::Standard => None,
            Self::SixteenBits => Some(Appearance::Light),
            _ => Some(Appearance::Dark),
        }
    }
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
/// How the background of the Neon Wave theme moves and reacts to the sound of the computer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NeonWave {
    pub audio: bool,
    pub intensity: u8,
    pub reaction: u8,
}
impl NeonWave {
    pub const INTENSITY: std::ops::RangeInclusive<u8> = 10..=100;
    pub const REACTION: std::ops::RangeInclusive<u8> = 0..=100;
}
impl Default for NeonWave {
    fn default() -> Self {
        Self {
            audio: true,
            intensity: 55,
            reaction: 40,
        }
    }
}
/// A color of the person, in the place of the ready ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OwnAccent {
    pub on: bool,
    pub color: u32,
}
impl Default for OwnAccent {
    fn default() -> Self {
        Self { on: false, color: 0xff5fa2 }
    }
}
/// What is behind the launcher in the standard theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scenery {
    #[default]
    Theme,
    Color,
    Picture,
}
impl Scenery {
    pub const ALL: [Self; 3] = [Self::Theme, Self::Color, Self::Picture];
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub kind: Scenery,
    pub color: u32,
    /// How much of a picture is covered, in percent, for the texts over it.
    pub veil: u8,
    /// The colors that were found in the picture.
    pub accents: Vec<u32>,
    /// The one of them that the launcher follows.
    pub accent: Option<u32>,
}
impl Background {
    pub const VEIL: std::ops::RangeInclusive<u8> = 20..=95;
}
impl Default for Background {
    fn default() -> Self {
        Self { kind: Scenery::Theme, color: 0x1b1440, veil: 65, accents: vec![], accent: None }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: InterfaceTheme,
    pub appearance: Appearance,
    pub accent: Accent,
    pub own_accent: OwnAccent,
    pub background: Background,
    pub windows: u8,
    pub backdrop: u8,
    pub launch_effect: LaunchEffect,
    /// Covers have the buttons of the add-ons that start the game with mods.
    pub cover_mods: bool,
    pub openrgb: OpenRGB,
    pub neon_wave: NeonWave,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: InterfaceTheme::Standard,
            appearance: Appearance::Dark,
            accent: Accent::Blue,
            own_accent: OwnAccent::default(),
            background: Background::default(),
            windows: 50,
            backdrop: 50,
            launch_effect: LaunchEffect::Smooth,
            cover_mods: true,
            openrgb: OpenRGB::default(),
            neon_wave: NeonWave::default(),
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
        if !NeonWave::INTENSITY.contains(&self.neon_wave.intensity)
            || !NeonWave::REACTION.contains(&self.neon_wave.reaction)
        {
            return Err("Configuração do Neon Wave inválida.".into());
        }
        if self.own_accent.color > 0xffffff
            || self.background.color > 0xffffff
            || self.background.accents.iter().chain(&self.background.accent).any(|c| *c > 0xffffff)
            || !Background::VEIL.contains(&self.background.veil)
        {
            return Err("Cor ou plano de fundo inválido.".into());
        }
        Ok(())
    }
    /// The color that is followed in the place of the ready ones: one of the picture behind the
    /// launcher or the one of the person.
    pub fn own_color(&self) -> Option<u32> {
        let picture = self.background.accent.filter(|_| self.background.kind == Scenery::Picture);
        picture.or(self.own_accent.on.then_some(self.own_accent.color))
    }
    /// The color of the person behind the launcher, as light or dark as the texts need.
    pub fn background_color(&self, appearance: Appearance) -> u32 {
        Hsv::of(self.background.color).within(&Limits::background(appearance)).rgb()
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
/// Brightness of the lights does not matter on screen: lift dim colors, keep the hue.
pub fn display_rgb(color: [u8; 3]) -> [u8; 3] {
    let peak = color.into_iter().max().unwrap_or(0);
    if peak == 0 || peak >= 184 {
        return color;
    }
    color.map(|v| (v as f64 * 184. / peak as f64).round() as u8)
}
/// Relative luminance of an sRGB color, from 0 to 1.
pub fn luminance(color: [u8; 3]) -> f64 {
    let c = color.map(|v| {
        let s = v as f64 / 255.;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    });
    c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722
}
/// openrgbColor.ts: lift dim LED colors, then adjust contrast for the selected appearance.
pub fn readable_rgb(color: [u8; 3], appearance: Appearance) -> u32 {
    let mut color = display_rgb(color);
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
    fn neon_wave_starts_with_the_original_values_and_keeps_changes() {
        let mut p: Preferences = serde_json::from_str(r#"{"theme":"neon-wave"}"#).unwrap();
        assert_eq!((p.neon_wave.audio, p.neon_wave.intensity, p.neon_wave.reaction), (true, 55, 40));
        p.neon_wave = NeonWave { audio: false, intensity: 80, reaction: 0 };
        let saved = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&saved).unwrap(), p);
        assert!(p.validate().is_ok());
        p.neon_wave.intensity = 9;
        assert!(p.validate().is_err());
    }
    #[test]
    fn own_colors_are_kept_and_old_settings_have_none() {
        let mut p: Preferences = serde_json::from_str(r#"{"accent":"green"}"#).unwrap();
        assert!(!p.own_accent.on && p.background.kind == Scenery::Theme);
        p.own_accent = OwnAccent { on: true, color: 0x123456 };
        p.background = Background { kind: Scenery::Picture, color: 0xffffff, veil: 40, ..p.background };
        assert_eq!(p.own_color(), Some(0x123456));
        p.background.accents = vec![0xff0000, 0x00ff00];
        p.background.accent = Some(0x00ff00);
        assert_eq!(p.own_color(), Some(0x00ff00), "the picture comes first");
        assert!(p.validate().is_ok());
        let saved = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Preferences>(&saved).unwrap(), p);
        p.background.veil = 5;
        assert!(p.validate().is_err(), "the texts would not be read");
    }
    #[test]
    fn dim_lights_are_lifted_without_changing_the_hue() {
        assert_eq!(display_rgb([92, 46, 0]), [184, 92, 0]);
        assert_eq!(display_rgb([200, 10, 10]), [200, 10, 10]);
        assert_eq!(display_rgb([0, 0, 0]), [0, 0, 0]);
    }
    #[test]
    fn led_colors_follow_the_original_readability_rules() {
        assert_eq!(readable_rgb([255, 0, 0], Appearance::Dark), 0xff0000);
        assert_ne!(readable_rgb([0, 0, 0], Appearance::Dark), 0);
        assert_ne!(readable_rgb([255, 255, 255], Appearance::Light), 0xffffff);
    }
}
