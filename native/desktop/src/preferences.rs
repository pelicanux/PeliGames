use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: String,
    pub details_workspaces:
        std::collections::BTreeMap<String, crate::details_workspace::WorkspaceSnapshot>,
    #[serde(default)]
    pub language_selection: Option<String>,
    pub scale: f32,
    pub cover_width: f32,
    pub show_recent: bool,
    pub library_list: bool,
    pub sidebar_collapsed: Option<bool>,
    pub dock: crate::dock::Preferences,
    pub cover_tilt: bool,
    pub reduce_motion: bool,
    /// The full-screen mode answers each move with a short sound.
    pub navigation_sounds: bool,
    /// A new trophy is heard.
    pub trophy_sounds: bool,
    /// How the full-screen mode draws the buttons of the controller.
    pub button_style: crate::gamepad::ButtonStyle,
    pub full_screen: crate::full_screen::Preferences,
    pub window_size: crate::window_size::Preferences,
    pub frame_rate_meter: bool,
    pub scan_steam_protons: bool,
    #[serde(default)]
    pub custom_folders: Vec<String>,
    /// The welcome tour was seen or skipped once.
    pub welcome_completed: bool,
    /// "Don't ask again" about installing the AppImage.
    pub appimage_prompt_dismissed: bool,
    pub interface: crate::interface::Preferences,
    pub connections: crate::connections::Preferences,
    pub matrix: crate::matrix::Preferences,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: "pt-BR".into(),
            details_workspaces: Default::default(),
            language_selection: None,
            scale: 1.,
            cover_width: 160.,
            show_recent: true,
            library_list: false,
            sidebar_collapsed: None,
            dock: Default::default(),
            cover_tilt: true,
            reduce_motion: false,
            navigation_sounds: true,
            trophy_sounds: true,
            button_style: Default::default(),
            full_screen: Default::default(),
            window_size: Default::default(),
            frame_rate_meter: false,
            scan_steam_protons: false,
            custom_folders: Vec::new(),
            welcome_completed: false,
            appimage_prompt_dismissed: false,
            interface: Default::default(),
            connections: Default::default(),
            matrix: Default::default(),
        }
    }
}
impl Preferences {
    pub fn validate(&self) -> Result<(), String> {
        if !["pt-BR", "en"].contains(&self.language.as_str()) {
            return Err("Unsupported language".into());
        }
        if !self.scale.is_finite() || !(0.6..=1.5).contains(&self.scale) {
            return Err("Invalid interface scale".into());
        }
        if !self.cover_width.is_finite() || !(110.0..=240.0).contains(&self.cover_width) {
            return Err("Invalid cover size".into());
        }
        self.interface.validate()?;
        if self.connections.sound_volume > 100 {
            return Err("Volume inválido.".into());
        }
        self.matrix.validate()?;
        Ok(())
    }
}
pub fn read(root: &Path) -> Result<Preferences, String> {
    let path = peligames_core::paths::layout::join(root, "settings/native-desktop.json");
    match fs::read(path) {
        Ok(bytes) => {
            let mut value: Preferences =
                serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            let legacy: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            if legacy.get("sidebar_collapsed").is_none() {
                value.sidebar_collapsed = legacy
                    .get("sidebar_expanded")
                    .and_then(|v| v.as_bool())
                    .map(|v| !v);
            }
            if value.language_selection.as_deref() == Some("auto") {
                value.language = system_language();
            }
            if legacy.pointer("/dock/layout_version").is_none() {
                value.dock.migrate_initial_entries();
            }
            value.dock.normalize();
            value.validate()?;
            Ok(value)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Preferences::default()),
        Err(e) => Err(e.to_string()),
    }
}
pub fn save(root: &Path, value: &Preferences) -> Result<(), String> {
    value.validate()?;
    let path = peligames_core::paths::layout::join(root, "settings/native-desktop.json");
    fs::create_dir_all(path.parent().ok_or("Invalid preferences directory")?)
        .map_err(|e| e.to_string())?;
    peligames_mod_config::write_atomic(
        &path,
        &serde_json::to_string_pretty(value).map_err(|e| e.to_string())?,
    )
}

/// Resolve the selected automatic language without persisting a machine locale.
pub fn system_language() -> String {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| std::env::var(key).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    if locale.to_lowercase().starts_with("pt") {
        "pt-BR"
    } else {
        "en"
    }
    .into()
}
