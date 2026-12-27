//! MangoHUD services and the state rules of its editor.
use crate::DesktopServices;
pub use peligames_core::{
    gpu::GpuInfo,
    mangohud_benchmarks::{
        BenchmarkFile, BenchmarkStats, ComparisonInsight, InsightTone, SelectedBenchmark,
        comparison_insight, format_pt_decimal, parse_benchmark, test_label,
    },
    mangohud_config::{Profile, Settings},
    mangohud_install::{Progress, Ready, Reporter},
    mangohud_presets::Preset,
    mangohud_runtime::{MangoHudRelease, MangoHudStatus, PreviewStatus},
};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
#[derive(Clone, Deserialize)]
pub struct Spec {
    pub key: String,
    pub label: String,
    pub section: String,
    pub kind: String,
    pub default: serde_json::Value,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub values: Option<Vec<String>>,
}
#[derive(Clone, Deserialize)]
pub struct Block {
    pub id: String,
    pub label: String,
    pub keys: Vec<String>,
    pub hardware_order: i32,
}
#[derive(Clone, Deserialize)]
pub struct Group {
    pub id: String,
    pub title: String,
    pub color: String,
    pub blocks: Vec<String>,
    pub items: Vec<Vec<String>>,
}
#[derive(Clone, Deserialize)]
pub struct Builtin {
    pub id: String,
    pub name: String,
    pub description: String,
}
#[derive(Clone, Deserialize)]
pub struct ColorPalette {
    pub name: String,
    pub colors: Vec<String>,
}
#[derive(Clone, Deserialize)]
#[allow(non_snake_case)]
pub struct EditorData {
    pub PALETTES: Vec<ColorPalette>,
    pub POSITIONS: Vec<(String, String)>,
    pub LIMITS: Vec<(u32, String)>,
    pub SECTION_NAMES: BTreeMap<String, String>,
    pub SELECT_LABELS: BTreeMap<String, BTreeMap<String, String>>,
    pub GROUPS: Vec<Group>,
    pub PRESETS: Vec<Builtin>,
}
pub fn specs() -> Vec<Spec> {
    static DATA: std::sync::OnceLock<Vec<Spec>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../core/config/mangohudOptions.json"))
            .expect("MangoHUD catalog")
    })
    .clone()
}
pub fn blocks() -> Vec<Block> {
    static DATA: std::sync::OnceLock<Vec<Block>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../core/config/mangohudLayout.json"))
            .expect("MangoHUD layout")
    })
    .clone()
}
pub fn editor() -> EditorData {
    static DATA: std::sync::OnceLock<EditorData> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../core/config/mangohudEditor.json"))
            .expect("MangoHUD editor")
    })
    .clone()
}
pub fn defaults() -> Settings {
    peligames_core::mangohud_config::defaults()
}
pub fn text(s: &Settings, key: &str) -> String {
    s.get(key).and_then(|v| v.as_str()).unwrap_or("").into()
}
pub fn number(s: &Settings, key: &str) -> f64 {
    s.get(key).and_then(|v| v.as_f64()).unwrap_or(0.)
}
pub fn enabled(s: &Settings, key: &str) -> bool {
    s.get(key).and_then(|v| v.as_bool()).unwrap_or(false)
}
pub fn order(s: &Settings) -> Vec<String> {
    let mut b = blocks();
    let custom = text(s, "launcher_hud_custom_order");
    if !custom.is_empty() {
        let mut ids: Vec<String> = custom
            .split(',')
            .filter(|id| b.iter().any(|b| b.id == *id))
            .map(str::to_owned)
            .collect();
        let mut seen = std::collections::BTreeSet::new();
        ids.retain(|id| seen.insert(id.clone()));
        for block in b {
            if !ids.contains(&block.id) {
                ids.push(block.id)
            }
        }
        return ids;
    }
    if text(s, "launcher_hud_order") == "hardware-first" {
        b.sort_by_key(|b| b.hardware_order);
    }
    b.into_iter().map(|b| b.id).collect()
}
pub fn move_block(s: &Settings, id: &str, target: &str) -> String {
    let mut ids = order(s);
    if let (Some(i), Some(j)) = (
        ids.iter().position(|v| v == id),
        ids.iter().position(|v| v == target),
    ) {
        let moved = ids.remove(i);
        ids.insert(j, moved);
    }
    ids.join(",")
}
pub fn move_group(s: &Settings, id: &str, target: &str) -> String {
    let ids = order(s);
    let mut groups = editor().GROUPS;
    groups.sort_by_key(|g| {
        g.blocks
            .iter()
            .filter_map(|id| ids.iter().position(|i| i == id))
            .min()
            .unwrap_or(usize::MAX)
    });
    if let (Some(i), Some(j)) = (
        groups.iter().position(|g| g.id == id),
        groups.iter().position(|g| g.id == target),
    ) {
        let group = groups.remove(i);
        groups.insert(j, group);
    }
    groups
        .iter()
        .flat_map(|g| ids.iter().filter(|id| g.blocks.contains(id)).cloned())
        .collect::<Vec<_>>()
        .join(",")
}
pub fn apply_preset(kind: &str, base: &Settings) -> Settings {
    let mut next = base.clone();
    for (key, value) in [
        ("vsync", serde_json::json!("1")),
        ("gl_vsync", serde_json::json!("0")),
        ("custom_text_center", serde_json::json!("PeliGames")),
        ("launcher_hud_order", serde_json::json!("hardware-first")),
        ("launcher_hud_custom_order", serde_json::json!("")),
    ] {
        next.insert(key.into(), value);
    }
    for option in specs() {
        if option.kind == "toggle"
            && option.key != "gpu_load_change"
            && ["fps", "gpu", "cpu", "extras"].contains(&option.section.as_str())
        {
            next.insert(option.key, false.into());
        }
    }
    next.insert("fps".into(), true.into());
    if kind != "fps" {
        for key in ["gpu_stats", "cpu_stats", "ram", "vram", "frametime"] {
            next.insert(key.into(), true.into());
        }
    }
    if kind == "full" {
        for key in [
            "gpu_temp",
            "cpu_temp",
            "gpu_core_clock",
            "gpu_power",
            "cpu_mhz",
            "frame_timing",
            "resolution",
            "display_server",
            "wine",
        ] {
            next.insert(key.into(), true.into());
        }
    }
    next.insert("horizontal".into(), (kind == "horizontal").into());
    next.insert("hud_compact".into(), false.into());
    if kind == "horizontal" {
        next.insert("position".into(), "top-center".into());
    }
    let position = text(&next, "position");
    let mut parts = position.split('-');
    let v = parts.next().unwrap_or("top");
    let h = parts.next().unwrap_or("left");
    next.insert(
        "offset_x".into(),
        serde_json::json!(match h {
            "left" => 20,
            "right" => -20,
            _ => 0,
        }),
    );
    next.insert(
        "offset_y".into(),
        serde_json::json!(match v {
            "top" => 20,
            "bottom" => -20,
            _ => 0,
        }),
    );
    if kind == "fps" {
        next.insert("fps_metrics".into(), "".into());
    }
    next
}
pub fn appearance_defaults(current: &Settings) -> Settings {
    let mut next = defaults();
    for spec in specs() {
        if ["launcher", "logs"].contains(&spec.section.as_str())
            || [
                "fps_limit",
                "fps_limit_method",
                "toggle_hud",
                "toggle_logging",
                "toggle_fps_limit",
                "reset_fps_metrics",
            ]
            .contains(&spec.key.as_str())
        {
            if let Some(v) = current.get(&spec.key) {
                next.insert(spec.key, v.clone());
            }
        }
    }
    next
}
fn normalized(value: &str) -> Vec<String> {
    let mut parts: Vec<_> = value
        .split('+')
        .map(|s| s.trim().to_lowercase().replace("ctrl_", "control_"))
        .filter(|v| !v.is_empty())
        .collect();
    parts.sort();
    parts.dedup();
    parts
}
pub fn shortcut_label(value: &str, pt: bool) -> String {
    value.split('+').map(|key| match key {
        "Shift_L" => if pt { "Shift esquerdo" } else { "Left Shift" },
        "Shift_R" => if pt { "Shift direito" } else { "Right Shift" },
        "Control_L" => if pt { "Ctrl esquerdo" } else { "Left Ctrl" },
        "Control_R" => if pt { "Ctrl direito" } else { "Right Ctrl" },
        "Alt_L" => if pt { "Alt esquerdo" } else { "Left Alt" },
        "Alt_R" => if pt { "Alt direito" } else { "Right Alt" },
        key => key,
    }).collect::<Vec<_>>().join(" + ")
}

pub fn shortcut_conflict(key: &str, value: &str, s: &Settings) -> Option<String> {
    let parts = normalized(value);
    if parts.contains(&"k".into())
        && parts
            .iter()
            .any(|p| ["control_l", "control_r", "super_l", "super_r"].contains(&p.as_str()))
    {
        return Some("Buscar na biblioteca (Ctrl + K / Super + K)".into());
    }
    specs()
        .into_iter()
        .find(|spec| {
            spec.kind == "shortcut" && spec.key != key && normalized(&text(s, &spec.key)) == parts
        })
        .map(|spec| match spec.key.as_str() {
            "toggle_hud" => "Mostrar ou ocultar painel".into(),
            "toggle_logging" => "Iniciar ou encerrar gravação".into(),
            "reset_fps_metrics" => "Redefinir médias".into(),
            "toggle_fps_limit" => "Alternar limites de FPS".into(),
            _ => spec.label,
        })
}
impl DesktopServices {
    pub fn monitoring_directory(&self) -> Result<PathBuf, String> {
        let dir = peligames_core::paths::layout::join(self.root(), "MangoHUD");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        peligames_core::mangohud_config::safe_directory(&dir)?;
        Ok(dir)
    }
    fn monitoring_download_directory(&self) -> Result<PathBuf, String> {
        let dir = self.monitoring_directory()?.join("downloads");
        peligames_core::mangohud_config::safe_directory(&dir)?;
        Ok(dir)
    }
    /// Both would answer to the same key inside the game.
    fn check_overlay_shortcut(&self, settings: &Settings) -> Result<(), String> {
        use peligames_core::{game_overlay, release_features};
        let taken = settings
            .iter()
            .filter(|(key, _)| key.starts_with("toggle_") || *key == "reset_fps_metrics")
            .filter_map(|(_, value)| value.as_str())
            .any(|shortcut| game_overlay::shortcut_taken(self.root(), shortcut));
        if release_features::enabled() && taken {
            return Err("Essa combinação está reservada ao mini painel do PeliGames. Escolha outro atalho.".into());
        }
        Ok(())
    }
    pub fn monitoring_profile(&self) -> Result<Profile, String> {
        peligames_core::mangohud_config::load_from(&self.monitoring_directory()?)
    }
    /// Saves the profile in use, and the loaded preset along with it.
    pub fn monitoring_save(&self, settings: &Settings) -> Result<String, String> {
        self.check_overlay_shortcut(settings)?;
        let dir = self.monitoring_directory()?;
        let system = self
            .root()
            .parent()
            .ok_or("Pasta de configuração indisponível.")?
            .join("MangoHud");
        let path = peligames_core::mangohud_config::save_at(&dir, &system, settings)?;
        peligames_core::mangohud_presets::update_loaded_in(&dir, settings)
            .map_err(|error| format!("MangoHUD salvo, mas não foi possível atualizar o preset carregado: {error}"))?;
        // Exported profiles carry the panel configuration of each game.
        self.refresh_pelirun_profiles().map_err(|error| {
            format!("MangoHUD salvo, mas não foi possível atualizar os perfis PeliRun: {error}")
        })?;
        Ok(path)
    }
    pub fn monitoring_presets(&self) -> Result<Vec<Preset>, String> {
        peligames_core::mangohud_presets::list_from(&self.monitoring_directory()?)
    }
    pub fn monitoring_save_preset(
        &self,
        name: String,
        settings: Settings,
    ) -> Result<Vec<Preset>, String> {
        peligames_core::mangohud_presets::save_to(&self.monitoring_directory()?, name, settings)
    }
    /// The preset that changes to the profile in use are also saved in.
    pub fn monitoring_loaded_preset(&self) -> Result<Option<Preset>, String> {
        peligames_core::mangohud_presets::loaded_from(&self.monitoring_directory()?)
    }
    /// Replaces the profile in use with a preset, which stays loaded.
    pub fn monitoring_load_preset(&self, name: &str) -> Result<Settings, String> {
        let preset = self
            .monitoring_presets()?
            .into_iter()
            .find(|preset| preset.name == name)
            .ok_or("Esse preset não existe mais.")?;
        let mut current = self.monitoring_profile()?.settings;
        let mut next = defaults();
        for (key, value) in preset.settings {
            if next.contains_key(&key) {
                next.insert(key, value);
            }
        }
        for key in ["launcher_enabled", "launcher_sync_system"] {
            if let Some(value) = current.remove(key) {
                next.insert(key.into(), value);
            }
        }
        peligames_core::mangohud_config::validate(&next)?;
        self.check_overlay_shortcut(&next)?;
        // If saving stops halfway, no preset may follow a profile that is not its own.
        self.monitoring_unload_preset()?;
        self.monitoring_save(&next)?;
        peligames_core::mangohud_presets::mark_loaded_in(&self.monitoring_directory()?, Some(name))?;
        Ok(next)
    }
    /// Later changes stay in the profile in use; the preset keeps what it has.
    pub fn monitoring_unload_preset(&self) -> Result<(), String> {
        peligames_core::mangohud_presets::mark_loaded_in(&self.monitoring_directory()?, None)
    }
    pub fn monitoring_remove_preset(&self, name: String) -> Result<Vec<Preset>, String> {
        peligames_core::mangohud_presets::remove_from(&self.monitoring_directory()?, name)
    }
    pub fn monitoring_status(&self) -> MangoHudStatus {
        peligames_core::mangohud_runtime::mangohud_status()
    }
    pub fn monitoring_gpus(&self) -> Result<Vec<GpuInfo>, String> {
        peligames_core::gpu::detect()
    }
    pub fn monitoring_release(&self) -> Result<MangoHudRelease, String> {
        crate::proton::runtime()?
            .block_on(peligames_core::mangohud_runtime::mangohud_latest_release())
    }
    pub fn monitoring_ready(&self) -> Result<Option<Ready>, String> {
        peligames_core::mangohud_install::downloaded_at(self.monitoring_download_directory()?)
    }
    pub fn monitoring_download(&self, version: String, report: Reporter) -> Result<Ready, String> {
        crate::proton::runtime()?.block_on(peligames_core::mangohud_install::download_at(
            self.monitoring_download_directory()?,
            report,
            version,
        ))
    }
    pub fn monitoring_needs_install(&self) -> bool {
        peligames_core::pelinstall::appimage_status().is_ok_and(|s| s.appimage)
    }
    pub fn monitoring_install(&self, report: Reporter) -> Result<(), String> {
        let appimage = self.monitoring_needs_install();
        crate::proton::runtime()?.block_on(peligames_core::mangohud_install::install_at(
            self.monitoring_download_directory()?,
            report,
            appimage,
        ))
    }
    /// Called by the launcher so PolicyKit starts the trusted host helper.
    pub fn install_missing_mangohud(&self, report: Reporter) -> Result<(), String> {
        static INSTALLATION: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = INSTALLATION.try_lock().map_err(|_| "Já existe uma instalação do MangoHud em andamento.")?;
        if self.monitoring_status().installed {
            return Ok(());
        }
        if self.monitoring_needs_install() {
            return Err("Instale o PeliGames pelo botão Instalar para habilitar a instalação administrativa do MangoHud.".into());
        }
        if !Path::new("/usr/bin/pkexec").is_file() {
            return Err("Instale o Polkit para autorizar a instalação do MangoHud.".into());
        }
        let official = self.monitoring_release()?;
        if !self.monitoring_ready()?.is_some_and(|ready| {
            ready.version == official.version && ready.size == official.size
                && official.sha256.as_deref() == Some(ready.sha256.as_str())
        }) {
            self.monitoring_download(official.version, report.clone())?;
        }
        if !self.monitoring_status().installed {
            self.monitoring_install(report)?;
        }
        Ok(())
    }
    pub fn monitoring_cancel(&self) -> Result<(), String> {
        peligames_core::mangohud_install::cancel_mangohud_download()
    }
    pub fn monitoring_preview(
        &self,
        action: &str,
        settings: Option<Settings>,
    ) -> Result<PreviewStatus, String> {
        crate::proton::runtime()?.block_on(peligames_core::mangohud_runtime::preview_at(
            action.into(),
            settings,
            self.monitoring_directory()?,
        ))
    }
    pub fn monitoring_update_preview(&self, settings: &Settings) -> Result<(), String> {
        peligames_core::mangohud_config::write_at(&self.monitoring_directory()?, settings, true)
            .map(|_| ())
    }
    pub fn monitoring_stop_preview(&self) {
        peligames_core::mangohud_runtime::stop_preview();
    }
}
pub fn run_helper(args: &[String]) -> Option<i32> {
    match args.get(1).map(String::as_str) {
        Some(peligames_core::mangohud_root::FLAG) => {
            Some(peligames_core::mangohud_root::run(&args[2..]))
        }
        _ => run_log_collector(args),
    }
}

/// Entry point for executables that use bounded capture without privileged helpers.
pub fn run_log_collector(args: &[String]) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(peligames_core::bounded_logs::FLAG) {
        return None;
    }
    Some(if args.get(2).is_some_and(|path| peligames_core::bounded_logs::collect(Path::new(path)).is_ok()) {
        0
    } else {
        1
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn shortcut_capture_preserves_modifier_sides_and_rejects_unsupported_keys() {
        let held = ["Control_L".into(), "Shift_R".into()].into_iter().collect();
        assert_eq!(
            super::shortcut_from_key("f11", true, false, true, false, &held).as_deref(),
            Some("Control_L+Shift_R+F11")
        );
        assert_eq!(
            super::shortcut_from_key("Shift_R", false, false, true, false, &held),
            None
        );
        assert_eq!(
            super::shortcut_from_key("pageup", false, false, false, false, &held).as_deref(),
            Some("Page_Up")
        );
    }

    use super::*;
    #[test]
    fn native_profile_and_export_stay_in_the_explicit_fixture_and_keep_original_backup() {
        let root = std::env::temp_dir().join(format!(
            "peligames-monitoring-fixture-{}",
            uuid_free_suffix()
        ));
        let config = root.join("home/.config/PeliGames");
        let host = DesktopServices::open(config.clone()).unwrap();
        let system = config.parent().unwrap().join("MangoHud");
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(system.join("MangoHud.conf"), "original-user-profile").unwrap();
        let mut settings = host.monitoring_profile().unwrap().settings;
        settings.insert("launcher_sync_system".into(), true.into());
        settings.insert("gpu_color".into(), "112233".into());
        settings.insert(
            "launcher_hud_custom_order".into(),
            move_block(&settings, "fps", "cpu").into(),
        );
        host.monitoring_save(&settings).unwrap();
        let stored = host.monitoring_profile().unwrap();
        assert_eq!(stored.settings, settings);
        assert!(Path::new(&stored.config_path).starts_with(&config));
        assert_eq!(
            std::fs::read_to_string(system.join("MangoHud.conf.peligames.bak")).unwrap(),
            "original-user-profile"
        );
        assert!(
            std::fs::read_to_string(&stored.config_path)
                .unwrap()
                .contains("gpu_color=112233")
        );
        // The overlay answers to F8 until the person chooses another key.
        let mut reserved = settings.clone();
        reserved.insert("toggle_hud".into(), "F8".into());
        let error = host.monitoring_save(&reserved).unwrap_err();
        assert!(error.contains("mini painel"), "{error}");
        assert_eq!(host.monitoring_profile().unwrap().settings, settings);
        host.monitoring_save_preset("Meu perfil".into(), settings.clone())
            .unwrap();
        let snapshot = host.monitoring_presets().unwrap();
        assert_eq!(snapshot.len(), 1);
        assert!(!snapshot[0].settings.contains_key("launcher_sync_system"));
        host.monitoring_remove_preset("Meu perfil".into()).unwrap();
        assert!(host.monitoring_presets().unwrap().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn preference_search_matches_aliases_accents_sections_and_toggle_words() {
        assert!(super::search_options("").is_empty());
        let temp_matches = super::search_options("temperatura gpu");
        assert!(temp_matches.iter().any(|s| s.key == "gpu_temp"));
        let fps_limit = super::search_options("travar quadros");
        assert!(fps_limit.iter().any(|s| s.key == "fps_limit"));
        let hotkey = super::search_options("atalho gravar");
        assert!(hotkey.iter().any(|s| s.key == "toggle_logging"));
        let position = super::search_options("top_right aparencia");
        assert!(position.iter().any(|s| s.key == "position"));
        let disable_words = super::search_options("desabilitar vram");
        assert!(disable_words.iter().any(|s| s.key == "vram"));
    }
    #[test]
    fn a_loaded_preset_replaces_the_profile_and_keeps_later_changes() {
        let root = std::env::temp_dir().join(format!(
            "peligames-monitoring-preset-{}",
            uuid_free_suffix()
        ));
        let host = DesktopServices::open(root.join("home/.config/PeliGames")).unwrap();
        let profile = || host.monitoring_profile().unwrap().settings;
        let preset = |name: &str| {
            let list = host.monitoring_presets().unwrap();
            list.into_iter().find(|preset| preset.name == name).unwrap().settings
        };
        let loaded = || host.monitoring_loaded_preset().unwrap().map(|preset| preset.name);

        let mut averages = defaults();
        averages.insert("fps_metrics".into(), "avg".into());
        host.monitoring_save_preset("Médias".into(), averages).unwrap();
        let mut plain = defaults();
        plain.insert("fps_metrics".into(), "".into());
        plain.insert("launcher_enabled".into(), true.into());
        host.monitoring_save_preset("Simples".into(), plain.clone()).unwrap();
        host.monitoring_save(&plain).unwrap();

        host.monitoring_load_preset("Médias").unwrap();
        assert_eq!(profile()["fps_metrics"], "avg");
        assert_eq!(profile()["launcher_enabled"], true, "activation is not part of a preset");
        assert_eq!(loaded().as_deref(), Some("Médias"));

        let mut changed = profile();
        changed.insert("fps_limit".into(), 90.into());
        host.monitoring_save(&changed).unwrap();
        assert_eq!(preset("Médias")["fps_limit"], 90);
        assert_eq!(preset("Simples")["fps_limit"], defaults()["fps_limit"]);

        assert!(host.monitoring_load_preset("Ausente").is_err());
        assert_eq!(loaded().as_deref(), Some("Médias"));
        assert_eq!(profile(), changed);

        host.monitoring_unload_preset().unwrap();
        host.monitoring_save(&defaults()).unwrap();
        assert_eq!(preset("Médias")["fps_limit"], 90);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn a_preset_that_cannot_be_saved_leaves_the_loaded_one_in_place() {
        let root = std::env::temp_dir().join(format!(
            "peligames-monitoring-refused-{}",
            uuid_free_suffix()
        ));
        let host = DesktopServices::open(root.join("home/.config/PeliGames")).unwrap();
        let mut reserved = defaults();
        // The overlay answers to F8 until the person chooses another key.
        reserved.insert("toggle_hud".into(), "F8".into());
        host.monitoring_save_preset("Reservado".into(), reserved).unwrap();
        host.monitoring_save_preset("Em uso".into(), defaults()).unwrap();
        assert!(host.monitoring_load_preset("Reservado").is_err());
        assert_eq!(host.monitoring_loaded_preset().unwrap().unwrap().name, "Em uso");
        assert_eq!(host.monitoring_profile().unwrap().settings, defaults());
        std::fs::remove_dir_all(root).unwrap();
    }
    fn uuid_free_suffix() -> String {
        format!(
            "{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )
    }
    #[test]
    fn predefined_styles_preserve_launcher_choices_and_disable_vsync_like_the_original() {
        for preset in editor().PRESETS {
            let mut base = defaults();
            base.insert("launcher_enabled".into(), true.into());
            base.insert("launcher_sync_system".into(), true.into());
            base.insert("toggle_hud".into(), "Shift_R+F12".into());
            let next = apply_preset(&preset.id, &base);
            peligames_core::mangohud_config::validate(&next).unwrap();
            assert_eq!(next["launcher_enabled"], true);
            assert_eq!(next["launcher_sync_system"], true);
            assert_eq!(next["toggle_hud"], "Shift_R+F12");
            assert_eq!(next["vsync"], "1");
            assert_eq!(next["gl_vsync"], "0");
            assert_eq!(enabled(&next, "horizontal"), preset.id == "horizontal");
            assert!(!enabled(&next, "hud_compact"));
        }
    }
    #[test]
    fn appearance_reset_preserves_fps_logging_and_precise_saved_modifier_sides() {
        let mut settings = apply_preset("full", &defaults());
        settings.insert("fps_limit".into(), 90.into());
        settings.insert("launcher_fps_limits".into(), "30,60,0".into());
        settings.insert("toggle_hud".into(), "Control_R+Shift_L+F11".into());
        settings.insert("launcher_enabled".into(), true.into());
        let next = appearance_defaults(&settings);
        for key in [
            "fps_limit",
            "launcher_fps_limits",
            "toggle_hud",
            "launcher_enabled",
        ] {
            assert_eq!(next[key], settings[key]);
        }
        assert_eq!(next["gpu_color"], defaults()["gpu_color"]);
    }
    #[test]
    fn reordering_moves_complete_blocks_and_groups_without_losing_disabled_metrics() {
        let s = defaults();
        let value = move_block(&s, "fps", "gpu");
        let mut next = s.clone();
        next.insert("launcher_hud_custom_order".into(), value.into());
        peligames_core::mangohud_config::validate(&next).unwrap();
        let group = move_group(&next, "gpu", "performance");
        next.insert("launcher_hud_custom_order".into(), group.into());
        peligames_core::mangohud_config::validate(&next).unwrap();
        assert_eq!(order(&next).len(), blocks().len());
    }
    #[test]
    fn shortcut_conflicts_keep_modifier_sides_distinct_and_reject_the_library_search() {
        let mut settings = defaults();
        settings.insert("toggle_logging".into(), "Control_R+F2".into());
        assert!(shortcut_conflict("toggle_hud", "F2+Control_R", &settings).is_some());
        assert!(shortcut_conflict("toggle_hud", "Control_L+F2", &settings).is_none());
        assert!(shortcut_conflict("toggle_hud", "Shift_L+Control_R+k", &settings).is_some());
    }
}

/// Literal mapping of mangoHudShortcut.ts, fed by GPUI's physical XKB events.
pub fn shortcut_from_key(
    key: &str,
    control: bool,
    alt: bool,
    shift: bool,
    platform: bool,
    held: &std::collections::BTreeSet<String>,
) -> Option<String> {
    let key = match key {
        "enter" | "return" => "Return",
        "space" => "space",
        "backspace" => "BackSpace",
        "tab" => "Tab",
        "insert" => "Insert",
        "delete" => "Delete",
        "home" => "Home",
        "end" => "End",
        "pageup" | "page_up" => "Page_Up",
        "pagedown" | "page_down" => "Page_Down",
        "up" => "Up",
        "down" => "Down",
        "left" => "Left",
        "right" => "Right",
        "pause" => "Pause",
        "capslock" => "Caps_Lock",
        "scrolllock" => "Scroll_Lock",
        "printscreen" => "Print",
        "-" => "minus",
        "=" => "equal",
        "[" => "bracketleft",
        "]" => "bracketright",
        "\\" => "backslash",
        ";" => "semicolon",
        "'" => "apostrophe",
        "`" => "grave",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        other => other,
    };
    let normalized = if key.len() == 1 && key.bytes().all(|c| c.is_ascii_alphanumeric()) {
        key.to_lowercase()
    } else if key
        .to_ascii_lowercase()
        .strip_prefix('f')
        .and_then(|s| s.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n))
    {
        key.to_uppercase()
    } else if [
        "Return",
        "KP_Enter",
        "space",
        "BackSpace",
        "Tab",
        "Insert",
        "Delete",
        "Home",
        "End",
        "Page_Up",
        "Page_Down",
        "Up",
        "Down",
        "Left",
        "Right",
        "Pause",
        "Caps_Lock",
        "Scroll_Lock",
        "Print",
        "minus",
        "equal",
        "bracketleft",
        "bracketright",
        "backslash",
        "semicolon",
        "apostrophe",
        "grave",
        "comma",
        "period",
        "slash",
        "KP_Add",
        "KP_Subtract",
        "KP_Multiply",
        "KP_Divide",
        "KP_Decimal",
        "KP_0",
        "KP_1",
        "KP_2",
        "KP_3",
        "KP_4",
        "KP_5",
        "KP_6",
        "KP_7",
        "KP_8",
        "KP_9",
    ]
    .contains(&key)
    {
        key.to_string()
    } else {
        return None;
    };
    let mut keys = vec![];
    for (active, prefix) in [
        (control, "Control"),
        (alt, "Alt"),
        (shift, "Shift"),
        (platform, "Super"),
    ] {
        if active {
            keys.push(format!(
                "{prefix}_{}",
                if held.contains(&format!("{prefix}_R")) {
                    "R"
                } else {
                    "L"
                }
            ));
        }
    }
    keys.push(normalized);
    Some(keys.join("+"))
}

fn fold_latin(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
        'ç' | 'Ç' => 'c',
        'ñ' | 'Ñ' => 'n',
        'ý' | 'ÿ' | 'Ý' => 'y',
        _ => c,
    }
}

/// Normalizes a settings search string matching `normalizePreferenceSearch` in `preferenceSearch.ts`.
pub fn normalize_search(value: &str) -> String {
    value
        .chars()
        .filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
        .map(fold_latin)
        .flat_map(char::to_lowercase)
        .map(|c| if c == '_' || c == '-' { ' ' } else { c })
        .collect()
}

fn search_aliases(word: &str) -> &'static [&'static str] {
    match word {
        "fps" => &["fps", "quadros por segundo", "taxa de quadros"],
        "gpu" => &["gpu", "placa de video"],
        "cpu" => &["cpu", "processador"],
        "ram" => &["ram", "memoria ram"],
        "temperatura" => &["temperatura", "temperature", "temp"],
        "atalho" => &["atalho", "shortcut", "tecla"],
        "limite" | "limitar" => &["limite", "limit", "limitador"],
        "travar" => &["limite", "limitador"],
        "backup" => &["backup", "copia", "recuperacao", "restaurar"],
        "gravar" => &["gravacao", "gravar", "logging", "registro"],
        _ => &[],
    }
}

/// Matches a settings search query across text fields with Portuguese/English aliases.
pub fn matches_preference_search(query: &str, fields: &[&str]) -> bool {
    let text = normalize_search(&fields.join(" "));
    let normalized_query = normalize_search(query);
    normalized_query.split_whitespace().all(|word| {
        let terms = search_aliases(word);
        if terms.is_empty() {
            text.contains(word)
        } else {
            terms.iter().any(|term| text.contains(term))
        }
    })
}

fn mango_section_keywords(section: &str) -> &str {
    match section {
        "fps" => "FPS quadros",
        "visual" => "aparencia visual layout cores fonte posicao",
        "gpu" => "GPU placa de video",
        "cpu" => "CPU processador memoria RAM",
        "logs" => "benchmark registro desempenho gravacao CSV",
        "extras" => "sistema extras",
        "launcher" => "launcher",
        _ => section,
    }
}

/// Searches all MangoHUD options by label, key, values, action words, and section aliases.
pub fn search_options(query: &str) -> Vec<Spec> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    specs()
        .into_iter()
        .filter(|option| {
            let values = option
                .values
                .as_ref()
                .map(|v| v.join(" "))
                .unwrap_or_default();
            let toggle_words = if option.kind == "toggle" {
                "ativar desativar ligar desligar habilitar desabilitar"
            } else {
                ""
            };
            matches_preference_search(
                query,
                &[
                    "MangoHUD monitoramento",
                    &option.key,
                    &option.label,
                    toggle_words,
                    &values,
                    mango_section_keywords(&option.section),
                ],
            )
        })
        .collect()
}

impl DesktopServices {
    pub fn list_benchmarks(
        &self,
        game_name: Option<&str>,
        executable: Option<&str>,
        game_directory: Option<&str>,
    ) -> Result<Vec<BenchmarkFile>, String> {
        peligames_core::mangohud_benchmarks::list(game_name, executable, game_directory)
    }

    pub fn list_benchmarks_in(
        &self,
        dir: &Path,
        game_name: Option<&str>,
        executable: Option<&str>,
        game_directory: Option<&str>,
    ) -> Result<Vec<BenchmarkFile>, String> {
        peligames_core::mangohud_benchmarks::list_in(dir, game_name, executable, game_directory)
    }

    pub fn read_benchmark(&self, name: &str, game_name: Option<&str>) -> Result<String, String> {
        peligames_core::mangohud_benchmarks::read(name, game_name)
    }

    pub fn read_benchmark_in(
        &self,
        dir: &Path,
        name: &str,
        game_name: Option<&str>,
    ) -> Result<String, String> {
        peligames_core::mangohud_benchmarks::read_in(dir, name, game_name)
    }

    pub fn select_manual_benchmark(
        &self,
        path: &Path,
    ) -> Result<(SelectedBenchmark, BenchmarkStats), String> {
        let selected = peligames_core::mangohud_benchmarks::selected(path)?;
        let stats = parse_benchmark(&selected.content)?;
        Ok((selected, stats))
    }
}
