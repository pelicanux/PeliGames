//! Per-entry launch options. Environment values and wrapper arguments never use a shell.

use crate::{
    game_overlay::{self, Overlay},
    mangohud_config,
    mangohud_presets::Preset,
    paths,
    release_features,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct OptionChoice {
    pub value: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct OptionSpec {
    pub id: String,
    pub key: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub value: String,
    pub enabled: bool,
    pub kind: String,
    #[serde(default)]
    pub min: Option<u32>,
    #[serde(default)]
    pub max: Option<u32>,
    #[serde(default)]
    pub choices: Vec<OptionChoice>,
    #[serde(default)]
    pub extra_env: BTreeMap<String, String>,
    #[serde(default)]
    pub runner_probe: bool,
}

/// Bundled catalog of per-game advanced options from `config/advancedOptions.json`.
pub fn catalog() -> Vec<OptionSpec> {
    serde_json::from_str(include_str!("../config/advancedOptions.json"))
        .expect("invalid bundled advanced options")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "SavedSettings")]
pub struct AdvancedSettings {
    pub schema_version: u32,
    pub launch_options: Option<String>,
    pub mangohud_fps_limit: Option<u32>,
    pub mangohud_preset: Option<Preset>,
    pub overlay_enabled: Option<bool>,
    pub background_fps: Option<u32>,
    pub mangohud_enabled: Option<bool>,
    pub gamescope: GamescopeSettings,
    pub options: BTreeMap<String, bool>,
    pub option_values: BTreeMap<String, String>,
    pub dll_overrides: String,
    pub wrappers: Vec<LaunchWrapper>,
    pub launch_backend: String,
    pub addon_launch: peligames_addon_kit::launch::Selections,
    #[serde(flatten)]
    pub legacy_extensions: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchWrapper {
    #[serde(deserialize_with = "managed_program")]
    pub program: String,
    pub arguments: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamescopeSettings {
    pub model_version: u32,
    pub enable_upscaling: bool,
    pub enable_limiter: bool,
    pub force_grab_cursor: bool,
    pub hdr: bool,
    pub adaptive_sync: bool,
    pub width: u32,
    pub height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub fps: u32,
    pub fps_unfocused: u32,
    pub filter: String,
    pub window_type: String,
    pub additional_options: String,
}

impl Default for GamescopeSettings {
    fn default() -> Self {
        Self {
            model_version: 0,
            enable_upscaling: false,
            enable_limiter: false,
            force_grab_cursor: false,
            hdr: false,
            adaptive_sync: false,
            width: 0,
            height: 0,
            output_width: 0,
            output_height: 0,
            fps: 0,
            fps_unfocused: 0,
            filter: "fsr".into(),
            window_type: "fullscreen".into(),
            additional_options: String::new(),
        }
    }
}

impl GamescopeSettings {
    pub fn enabled(&self) -> bool {
        self.enable_upscaling
            || self.enable_limiter
            || self.force_grab_cursor
            || self.hdr
            || self.adaptive_sync
            || !self.additional_options.trim().is_empty()
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct SavedSettings {
    schema_version: u32,
    launch_options: Option<String>,
    mangohud_fps_limit: Option<u32>,
    mangohud_preset: Option<Preset>,
    overlay_enabled: Option<bool>,
    background_fps: Option<u32>,
    mangohud_enabled: Option<bool>,
    options: BTreeMap<String, bool>,
    option_values: BTreeMap<String, String>,
    dll_overrides: Option<String>,
    wrappers: Vec<LaunchWrapper>,
    launch_backend: Option<String>,
    gamescope: GamescopeSettings,
    addon_launch: peligames_addon_kit::launch::Selections,
    #[serde(flatten)]
    legacy_extensions: BTreeMap<String, serde_json::Value>,
}

impl From<SavedSettings> for AdvancedSettings {
    fn from(saved: SavedSettings) -> Self {
        let mut settings = Self::default();
        if saved.schema_version == 2 {
            settings.launch_options = saved.launch_options;
            settings.mangohud_fps_limit = saved.mangohud_fps_limit;
            settings.mangohud_preset = saved.mangohud_preset;
            settings.overlay_enabled = saved.overlay_enabled;
            settings.background_fps = saved.background_fps;
            settings.mangohud_enabled = saved.mangohud_enabled;
            settings.options = saved.options;
            settings.option_values = saved.option_values;
            settings.wrappers = saved.wrappers;
            settings.dll_overrides = if settings.options.get("dll_overrides") == Some(&true) {
                saved.dll_overrides.unwrap_or_default()
            } else {
                String::new()
            };
            settings.launch_backend = saved.launch_backend.unwrap_or_else(|| "system".into());
            settings.addon_launch = saved.addon_launch;
            settings.legacy_extensions = saved.legacy_extensions;
            if saved.gamescope.model_version == 2 {
                settings.gamescope = saved.gamescope;
            }
        }
        settings
    }
}

#[derive(Deserialize)]
struct Rules {
    dependencies: Vec<[String; 3]>,
    conflicts: Vec<[String; 3]>,
}

impl Default for AdvancedSettings {
    fn default() -> Self {
        Self {
            schema_version: 2,
            launch_options: None,
            mangohud_fps_limit: None,
            mangohud_preset: None,
            overlay_enabled: None,
            background_fps: None,
            mangohud_enabled: None,
            gamescope: GamescopeSettings {
                model_version: 2,
                ..Default::default()
            },
            options: catalog().into_iter().map(|s| (s.id, s.enabled)).collect(),
            option_values: BTreeMap::new(),
            dll_overrides: String::new(),
            wrappers: Vec::new(),
            launch_backend: "system".into(),
            addon_launch: BTreeMap::new(),
            legacy_extensions: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedCustomLaunchOptions {
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
}

/// Parses Steam-style `ENV=VAL %command% --args` launch strings without using a shell.
pub fn parse_custom_launch_options(value: &str) -> Result<ParsedCustomLaunchOptions, String> {
    let normalized = value.replace(['\n', '\r', '\t'], " ");
    let tokens = wrapper_args(&normalized)
        .map_err(|_| "Opções inválidas. Use até 4096 caracteres e confira as aspas.".to_string())?;
    let mut result = ParsedCustomLaunchOptions::default();
    let mut arguments = false;
    for token in tokens {
        if token == "%command%" && !arguments {
            arguments = true;
            continue;
        }
        if !arguments {
            if let Some((key, value)) = token.split_once('=') {
                if !key.is_empty()
                    && key.bytes().enumerate().all(|(i, c)| {
                        c == b'_' || c.is_ascii_alphabetic() || (i > 0 && c.is_ascii_digit())
                    })
                {
                    result.env.insert(key.into(), value.into());
                    continue;
                }
            }
        }
        arguments = true;
        result.args.push(token);
    }
    Ok(result)
}

/// Validates custom launch options string syntax.
pub fn validate_custom_launch_options(value: &str) -> Result<(), String> {
    parse_custom_launch_options(value).map(|_| ())
}

impl AdvancedSettings {
    pub fn on(&self, id: &str) -> bool {
        self.options
            .get(id)
            .copied()
            .unwrap_or_else(|| catalog().iter().any(|s| s.id == id && s.enabled))
    }

    pub fn validate(&self) -> Result<(), String> {
        if let Some(preset) = &self.mangohud_preset {
            mangohud_config::selected_settings(&mangohud_config::defaults(), Some(preset))?;
        }
        if self.background_fps.is_some_and(|fps| fps > 1000) {
            return Err("Informe FPS sem foco entre 1 e 1000, ou use Automático.".into());
        }
        if self.background_fps.is_some() && self.overlay_enabled != Some(true) {
            return Err("Ative o Overlay PeliGames para limitar FPS sem foco.".into());
        }
        if self.mangohud_fps_limit.is_some_and(|fps| fps > 1000) {
            return Err("Informe um limite de FPS entre 0 e 1000.".into());
        }
        if let Some(value) = &self.launch_options {
            validate_custom_launch_options(value)?;
        }
        peligames_addon_kit::launch::validate(&self.addon_launch)?;
        if self.wrappers.len() > 16 {
            return Err("Use até 16 wrappers.".into());
        }
        for wrapper in &self.wrappers {
            if wrapper.program.trim().is_empty()
                || wrapper.program.len() > 4096
                || wrapper.program.chars().any(|c| c.is_control())
            {
                return Err("Informe o executável do wrapper.".into());
            }
            wrapper_args(&wrapper.arguments)?;
        }
        let known = catalog();
        for (id, value) in &self.option_values {
            let spec = known
                .iter()
                .find(|spec| &spec.id == id)
                .ok_or("Campo avançado desconhecido")?;
            if spec.min.is_none() && spec.choices.is_empty() {
                return Err("Campo avançado não configurável".into());
            }
            if !spec.choices.is_empty() && !spec.choices.iter().any(|choice| &choice.value == value)
            {
                return Err(format!("Valor inválido para {}", spec.title));
            }
            if let Some(min) = spec.min {
                let parsed = value
                    .parse::<u32>()
                    .ok()
                    .filter(|_| !value.is_empty() && value.bytes().all(|c| c.is_ascii_digit()));
                if !parsed.is_some_and(|n| n >= min && n <= spec.max.unwrap_or(min)) {
                    return Err(format!(
                        "Informe {} entre {} e {}",
                        spec.title,
                        min,
                        spec.max.unwrap_or(min)
                    ));
                }
            }
        }
        if self.on("dxvk_limit")
            && (self.mangohud_fps_limit.unwrap_or(0) > 0 || self.gamescope.enable_limiter)
        {
            return Err(
                "Escolha apenas um limitador de FPS: DXVK, MangoHUD ou Gamescope.".into(),
            );
        }
        if self.on("no_hdr") && self.gamescope.hdr {
            return Err("HDR do Gamescope conflita com a opção de desligar HDR.".into());
        }
        if self
            .options
            .keys()
            .any(|id| !known.iter().any(|s| &s.id == id))
        {
            return Err("Opção avançada desconhecida.".into());
        }
        if !["system", "gamescope"].contains(&self.launch_backend.as_str()) {
            return Err("Modo de exibição inválido.".into());
        }
        if self.dll_overrides.len() > 2048
            || self
                .dll_overrides
                .chars()
                .any(|c| c == '\0' || c == '\n' || c == '\r')
        {
            return Err("Configuração de DLL inválida.".into());
        }
        let rules: Rules =
            serde_json::from_str(include_str!("../config/advancedRules.json"))
                .expect("invalid bundled advanced rules");
        for [id, dependency, message] in rules.dependencies {
            if self.on(&id) && !self.on(&dependency) {
                return Err(message);
            }
        }
        for [a, b, message] in rules.conflicts {
            if self.on(&a) && self.on(&b) {
                return Err(message);
            }
        }
        if self.on("dll_overrides") && !valid_dlls(&self.dll_overrides) {
            return Err("Use DLLs no formato dxgi=n,b;dinput8=n,b.".into());
        }
        let g = &self.gamescope;
        if [g.width, g.height, g.output_width, g.output_height]
            .iter()
            .any(|v| *v > 16384)
            || g.fps > 1000
            || g.fps_unfocused > 1000
        {
            return Err("Dimensões ou FPS do Gamescope fora do limite.".into());
        }
        if !["fsr", "nis", "integer", "stretch"].contains(&g.filter.as_str())
            || !["fullscreen", "borderless", "windowed"].contains(&g.window_type.as_str())
        {
            return Err("Método de escala ou tipo de janela inválido.".into());
        }
        additional_args(&g.additional_options)?;
        if g.enabled()
            && (self.on("mangohud")
                || self.on("mangohud_env")
                || self.mangohud_fps_limit.unwrap_or(0) > 0
                || self.background_fps.is_some())
        {
            return Err(
                "Desative o MangoHUD e o limitador individual antes de usar o Gamescope.".into(),
            );
        }
        Ok(())
    }

    pub fn validate_runner(&self, proton: &Path) -> Result<(), String> {
        self.validate()?;
        let is_proton_spec = |spec: &OptionSpec| {
            (spec.key.starts_with("PROTON_") || spec.id == "steam_client" || spec.runner_probe)
                && self.on(&spec.id)
        };
        if !catalog().iter().any(is_proton_spec) {
            return Ok(());
        }
        let proton_only = || catalog().into_iter().filter(is_proton_spec);
        let Some(script) = read_runner_text(&proton.join("proton"), 2 * 1024 * 1024) else {
            if let Some(spec) = proton_only()
                .next()
                .filter(|_| proton.join("bin/wine").is_file())
            {
                return Err(format!(
                    "“{}” é um recurso do Proton e não funciona com Wine. Escolha um Proton compatível, como GE-Proton ou Proton-CachyOS, ou desative essa opção.",
                    spec.title
                ));
            }
            return Err("Não foi possível verificar os recursos do Proton selecionado.".into());
        };
        let docs = runner_documentation(proton);
        if let Some(spec) = proton_only()
            .find(|spec| !runner_advertises(&script, &docs, &spec.key) && !ships_feature(proton, &spec.id))
        {
            return Err(format!(
                "O Proton selecionado não tem suporte a “{}” ({}). Escolha um Proton compatível, como GE-Proton ou Proton-CachyOS, ou desative essa opção.",
                spec.title, spec.key
            ));
        }
        Ok(())
    }

    pub fn validate_native(&self) -> Result<(), String> {
        self.validate()?;
        if let Some(spec) = catalog().into_iter().find(|spec| {
            (spec.key.starts_with("PROTON_") || spec.id == "steam_client" || spec.runner_probe)
                && self.on(&spec.id)
        }) {
            return Err(format!(
                "“{}” requer Proton e não se aplica a um jogo Linux nativo.",
                spec.title
            ));
        }
        Ok(())
    }

    pub fn runner_issues(root: &Path) -> BTreeMap<String, String> {
        let mut result = BTreeMap::new();
        let script = read_runner_text(&root.join("proton"), 2 * 1024 * 1024).unwrap_or_default();
        let docs = runner_documentation(root);
        for spec in catalog()
            .into_iter()
            .filter(|spec| spec.key.starts_with("PROTON_") || spec.id == "steam_client" || spec.runner_probe)
        {
            if !runner_advertises(&script, &docs, &spec.key) && !ships_feature(root, &spec.id) {
                result.insert(
                    spec.id,
                    format!(
                        "O runner selecionado não anuncia {}. Escolha um runner compatível ou mantenha a opção desligada.",
                        spec.key
                    ),
                );
            }
        }
        result
    }
}

fn read_runner_text(path: &Path, limit: u64) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(limit)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

fn runner_documentation(root: &Path) -> String {
    [
        "README.md",
        "CHANGELOG.md",
        "user_settings.sample.py",
        "docs/FSR4.md",
        "docs/EM-ADDITIONS.md",
    ]
    .iter()
    .filter_map(|name| read_runner_text(&root.join(name), 512 * 1024))
    .collect::<Vec<_>>()
    .join("\n")
}

fn runner_advertises(script: &str, docs: &str, key: &str) -> bool {
    script.contains(key) || docs.contains(&format!("{key}=1"))
}

fn ships_feature(proton: &Path, id: &str) -> bool {
    match id {
        "discord" => ["files", "dist"]
            .iter()
            .any(|dir| proton.join(dir).join("lib/wine/discord-rpc-bridge/bridge.exe").is_file()),
        _ => false,
    }
}

/// Returns whether `value` matches the semicolon-separated `dll=mode` syntax.
pub fn valid_dll_overrides(value: &str) -> bool {
    valid_dlls(value)
}

fn valid_dlls(value: &str) -> bool {
    !value.is_empty()
        && value.split(';').all(|entry| {
            let Some((names, modes)) = entry.split_once('=') else {
                return false;
            };
            names.split(',').all(|n| {
                !n.is_empty()
                    && n.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_.*-".contains(c))
            }) && ["", "n", "b", "d", "n,b", "b,n"].contains(&modes)
        })
}

pub fn wrapper_args(value: &str) -> Result<Vec<String>, String> {
    if value.len() > 4096 || value.chars().any(|c| c.is_control()) {
        return Err("Argumentos do wrapper inválidos.".into());
    }
    let mut args = Vec::new();
    let mut token = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut started = false;
    for c in value.chars() {
        if escaped {
            token.push(c);
            escaped = false;
            started = true;
        } else if c == '\\' && quote != Some('\'') {
            escaped = true;
            started = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                token.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
            started = true;
        } else if c.is_whitespace() {
            if started {
                args.push(std::mem::take(&mut token));
                started = false;
            }
        } else {
            token.push(c);
            started = true;
        }
    }
    if quote.is_some() || escaped {
        return Err("Feche as aspas dos argumentos do wrapper.".into());
    }
    if started {
        args.push(token);
    }
    Ok(args)
}

pub fn additional_args(value: &str) -> Result<Vec<String>, String> {
    if value.len() > 4096
        || value
            .chars()
            .any(|c| c.is_control() || "$`;&|<>".contains(c))
    {
        return Err("Informe apenas argumentos do Gamescope, sem comandos de shell.".into());
    }
    let mut tokens = Vec::new();
    let mut token = String::new();
    let mut quote = None;
    let mut escape = false;
    for c in value.chars() {
        if escape {
            token.push(c);
            escape = false;
        } else if c == '\\' && quote != Some('\'') {
            escape = true;
        } else if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                token.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c.is_whitespace() {
            if !token.is_empty() {
                tokens.push(std::mem::take(&mut token));
            }
        } else {
            token.push(c);
        }
    }
    if quote.is_some() || escape {
        return Err("Feche as aspas das opções adicionais.".into());
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    if tokens.first().is_some_and(|t| !t.starts_with('-')) {
        return Err("As opções adicionais precisam começar por uma opção do Gamescope.".into());
    }
    let reserved = [
        "-w",
        "-h",
        "-W",
        "-H",
        "-r",
        "-o",
        "-F",
        "-S",
        "-f",
        "-b",
        "--force-grab-cursor",
        "--nested-width",
        "--nested-height",
        "--output-width",
        "--output-height",
        "--nested-refresh",
        "--nested-unfocused-refresh",
        "--filter",
        "--scaler",
        "--fullscreen",
        "--borderless",
        "--expose-wayland",
        "--hdr-enabled",
        "--adaptive-sync",
    ];
    if tokens
        .iter()
        .any(|t| t == "--" || reserved.contains(&t.split('=').next().unwrap_or("")))
    {
        return Err("Configure resolução, escala, FPS, janela e cursor nos campos próprios; não use -- nas opções adicionais.".into());
    }
    Ok(tokens)
}

pub fn gamescope_args(s: &AdvancedSettings) -> Vec<String> {
    let g = &s.gamescope;
    let mut args = Vec::new();
    if g.enable_upscaling {
        for (flag, value) in [
            ("-w", g.width),
            ("-h", g.height),
            ("-W", g.output_width),
            ("-H", g.output_height),
        ] {
            if value > 0 {
                args.extend([flag.into(), value.to_string()]);
            }
        }
        match g.filter.as_str() {
            "fsr" | "nis" => args.extend(["-F".into(), g.filter.clone()]),
            "integer" | "stretch" => args.extend(["-S".into(), g.filter.clone()]),
            _ => {}
        }
        if g.window_type == "fullscreen" {
            args.push("-f".into());
        } else if g.window_type == "borderless" {
            args.push("-b".into());
        }
    }
    if g.enable_limiter {
        if g.fps > 0 {
            args.extend(["-r".into(), g.fps.to_string()]);
        }
        if g.fps_unfocused > 0 {
            args.extend(["-o".into(), g.fps_unfocused.to_string()]);
        }
    }
    if g.force_grab_cursor {
        args.push("--force-grab-cursor".into());
    }
    if s.on("wayland") {
        args.push("--expose-wayland".into());
    }
    if g.hdr {
        args.push("--hdr-enabled".into());
    }
    if g.adaptive_sync {
        args.push("--adaptive-sync".into());
    }
    if let Ok(extra) = additional_args(&g.additional_options) {
        args.extend(extra);
    }
    args
}

pub fn executable_on_path(name: &str) -> Result<PathBuf, String> {
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()) {
        let file = dir.join(name);
        if file.is_file() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if file
                    .metadata()
                    .map(|m| m.permissions().mode() & 0o111 == 0)
                    .unwrap_or(true)
                {
                    continue;
                }
            }
            return Ok(file);
        }
    }
    Err(format!(
        "{name} não está instalado ou não está no PATH. Instale a ferramenta ou desative sua opção avançada."
    ))
}

/// Builds the launcher command prefix (wrappers, Gamescope, MangoHUD, env flags).
pub fn configured_launch_command(
    umu: &Path,
    settings: Option<&AdvancedSettings>,
) -> Result<std::process::Command, String> {
    let overlay = match settings {
        Some(settings) => game_overlay::prepare(settings, &paths::app_root()?)?,
        None => None,
    };
    configured_launch_command_at(
        &mangohud_config::directory()?,
        umu,
        settings,
        overlay.as_ref(),
        executable_on_path,
    )
}

/// `mangohud` is the profile folder in use, `overlay` is the one installed for this game and
/// `resolve` locates each program placed before the runner.
pub fn configured_launch_command_at(
    mangohud: &Path,
    umu: &Path,
    settings: Option<&AdvancedSettings>,
    overlay: Option<&Overlay>,
    resolve: impl Fn(&str) -> Result<PathBuf, String>,
) -> Result<std::process::Command, String> {
    let global = mangohud_config::global_enabled_at(mangohud).unwrap_or(false);
    let Some(settings) = settings else {
        return Ok(std::process::Command::new(umu));
    };
    settings.validate()?;
    let mut effective = settings.clone();
    if effective.mangohud_enabled == Some(false) {
        effective.options.insert("mangohud".into(), false);
        effective.options.insert("mangohud_env".into(), false);
    }
    let display = effective.mangohud_enabled.unwrap_or(global);
    if (display
        || effective.mangohud_fps_limit.unwrap_or(0) > 0
        || effective.background_fps.is_some())
        && !effective.on("mangohud")
        && !effective.on("mangohud_env")
    {
        effective.options.insert("mangohud".into(), true);
    }
    if global && effective.mangohud_enabled != Some(false) && effective.gamescope.enabled() {
        return Err(
            "O MangoHUD global não é compatível com este modo de Gamescope. Desative a chave global de MangoHUD para executar com Gamescope."
                .into(),
        );
    }
    let mut wrappers: Vec<(PathBuf, Vec<String>)> = Vec::new();
    let published = release_features::enabled();
    for wrapper in effective.wrappers.iter().filter(|w| w.enabled) {
        if !published && release_features::experimental_program(wrapper.program.trim()) {
            continue;
        }
        wrappers.push((
            resolve(wrapper.program.trim())?,
            wrapper_args(&wrapper.arguments)?,
        ));
    }
    if effective.gamescope.enabled() {
        let mut args = gamescope_args(&effective);
        args.push("--".into());
        wrappers.push((resolve("gamescope")?, args));
    }
    for spec in catalog().into_iter().filter(|s| s.kind == "wrapper") {
        if effective.on(&spec.id) {
            wrappers.push((resolve(&spec.key)?, Vec::new()));
        }
    }
    // Last, so its libraries reach the game and not the tools that come before it.
    if let Some(overlay) = overlay {
        wrappers.push((overlay.runner.clone(), vec!["--".into()]));
    }
    let mut command = if let Some((first, args)) = wrappers.first() {
        let mut cmd = std::process::Command::new(first);
        cmd.args(args);
        for (program, args) in wrappers.iter().skip(1) {
            cmd.arg(program).args(args);
        }
        cmd.arg(umu);
        cmd
    } else {
        std::process::Command::new(umu)
    };
    for spec in catalog().into_iter().filter(|s| s.kind == "env") {
        if effective.on(&spec.id) {
            let val = if spec.id == "dll_overrides" {
                &effective.dll_overrides
            } else {
                effective.option_values.get(&spec.id).unwrap_or(&spec.value)
            };
            command.env(&spec.key, val);
            for (k, v) in &spec.extra_env {
                command.env(k, v);
            }
        } else {
            command.env_remove(&spec.key);
            for k in spec.extra_env.keys() {
                command.env_remove(k);
            }
        }
    }
    if let Some(enabled) = effective.overlay_enabled {
        command
            .env("PELI_OVERLAY_GENERAL", if enabled { "1" } else { "0" })
            .env("PELI_OVERLAY_DISABLED", if enabled { "0" } else { "1" });
        if let Some(overlay) = overlay {
            command.env("PELI_OVERLAY_CONFIG_ROOT", &overlay.root);
        }
    }
    command.env_remove("PELI_OVERLAY_BACKGROUND_FPS");
    if let Some(fps) = effective.background_fps {
        command.env("PELI_OVERLAY_BACKGROUND_FPS", fps.to_string());
    }
    if effective.on("hdr") {
        command.env("DXVK_HDR", "1");
    } else if !effective.on("dxvk_hdr") {
        // "dxvk_hdr" sets the same variable on its own, without Wine-Wayland.
        command.env_remove("DXVK_HDR");
    }
    mangohud_config::apply_with_preset_at(
        mangohud,
        &mut command,
        settings.on("mangohud") || settings.on("mangohud_env"),
        effective.mangohud_fps_limit,
        effective.mangohud_enabled,
        effective.mangohud_preset.as_ref(),
    )?;
    if effective.on("dxvk_limit") {
        command.env("MANGOHUD_CONFIG", "read_cfg,fps_limit=0");
    }
    Ok(if published { command } else { restricted(&command) })
}

/// What PeliRun would drop from the same command while the publication switch is off.
fn restricted(command: &std::process::Command) -> std::process::Command {
    let text = |value: &std::ffi::OsStr| value.to_string_lossy().into_owned();
    let mut words: Vec<String> = std::iter::once(command.get_program())
        .chain(command.get_args())
        .map(text)
        .collect();
    let mut environment = command
        .get_envs()
        .map(|(key, value)| (text(key), value.map(text)))
        .collect();
    release_features::restrict(&mut words, &mut environment, false);
    let mut result = std::process::Command::new(&words[0]);
    result.args(&words[1..]);
    for (key, value) in environment {
        match value {
            Some(value) => result.env(key, value),
            None => result.env_remove(key),
        };
    }
    result
}

fn managed_program<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<String, D::Error> {
    let value = <String as serde::Deserialize>::deserialize(deserializer)?;
    Ok(paths::migrated_runner_path(&value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_advanced_settings_validate_cleanly() {
        let settings = AdvancedSettings::default();
        assert_eq!(settings.schema_version, 2);
        assert_eq!(settings.gamescope.model_version, 2);
        settings.validate().unwrap();
    }

    #[test]
    fn steam_bridge_and_discord_bridge_check_runner_capabilities() {
        let mut settings = AdvancedSettings::default();
        settings.options.insert("steam_client".into(), true);
        let root = std::env::temp_dir().join(format!(
            "peligames-core-runner-cap-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("proton"), "plain script").unwrap();
        assert!(settings
            .validate_runner(&root)
            .unwrap_err()
            .contains("UMU_USE_STEAM"));
        std::fs::write(root.join("proton"), "UMU_USE_STEAM").unwrap();
        settings.validate_runner(&root).unwrap();

        settings.options.insert("steam_client".into(), false);
        settings.options.insert("discord".into(), true);
        assert!(settings
            .validate_runner(&root)
            .unwrap_err()
            .contains("PROTON_DISCORD_BRIDGE"));
        let bridge = root.join("files/lib/wine/discord-rpc-bridge");
        std::fs::create_dir_all(&bridge).unwrap();
        std::fs::write(bridge.join("bridge.exe"), b"MZ").unwrap();
        settings.validate_runner(&root).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fps_limits_overlay_and_gamescope_conflicts_are_validated() {
        let mut game = AdvancedSettings::default();
        game.mangohud_fps_limit = Some(1001);
        assert!(game.validate().is_err());

        game.mangohud_fps_limit = Some(60);
        game.gamescope.enable_limiter = true;
        assert!(game.validate().is_err());

        let mut overlay = AdvancedSettings::default();
        overlay.background_fps = Some(30);
        assert!(overlay.validate().is_err());
        overlay.overlay_enabled = Some(true);
        overlay.validate().unwrap();
    }

    #[test]
    fn dll_override_format_and_custom_launch_options_are_validated() {
        let mut settings = AdvancedSettings::default();
        settings.options.insert("dll_overrides".into(), true);
        settings.dll_overrides = "invalid format".into();
        assert!(settings.validate().is_err());

        settings.dll_overrides = "dxgi=n,b;dinput8=n".into();
        settings.launch_options = Some("MANGOHUD=1 %command% -dx11".into());
        settings.validate().unwrap();

        let parsed = parse_custom_launch_options("FOO=bar %command% --windowed").unwrap();
        assert_eq!(parsed.env.get("FOO").map(String::as_str), Some("bar"));
        assert_eq!(parsed.args, vec!["--windowed"]);
    }

    fn words(command: &std::process::Command) -> Vec<String> {
        std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn the_overlay_is_the_last_tool_before_the_game() {
        let mangohud = std::env::temp_dir()
            .join(format!("peligames-command-order-{}", uuid::Uuid::new_v4()));
        let overlay = Overlay {
            runner: "/c/peligames-overlay-run".into(),
            root: "/c".into(),
        };
        // Gamescope and MangoHud refuse each other, and the unfocused limit brings MangoHud.
        let gamescope = serde_json::json!({
            "launch_backend": "gamescope",
            "gamescope": {"model_version": 2, "adaptive_sync": true},
        });
        let limiter = serde_json::json!({"background_fps": 30});
        for (mut settings, tools) in [
            (gamescope, ["/tools/gamescope", "/tools/gamemoderun"]),
            (limiter, ["/tools/mangohud", "/tools/gamemoderun"]),
        ] {
            settings["schema_version"] = 2.into();
            settings["overlay_enabled"] = true.into();
            settings["options"] = serde_json::json!({"gamemode": true});
            settings["wrappers"] = serde_json::json!([
                {"program": "own-tool", "arguments": "--flag", "enabled": true},
            ]);
            let command = configured_launch_command_at(
                &mangohud,
                Path::new("/usr/bin/umu-run"),
                Some(&serde_json::from_value(settings).unwrap()),
                Some(&overlay),
                |tool| Ok(Path::new("/tools").join(tool)),
            );
            let words = words(&command.unwrap());
            assert_eq!(words[..2], ["/tools/own-tool", "--flag"]);
            let end = words.len() - 3;
            let found: Vec<_> = words[2..end]
                .iter()
                .filter(|word| word.starts_with("/tools/"))
                .collect();
            assert_eq!(found, tools);
            assert_eq!(words[end..], ["/c/peligames-overlay-run", "--", "/usr/bin/umu-run"]);
        }
        let _ = std::fs::remove_dir_all(&mangohud);
    }

    #[test]
    fn an_unpublished_overlay_leaves_the_command_of_the_other_tools() {
        let mut command = std::process::Command::new("/usr/bin/gamemoderun");
        command
            .args(["/c/peligames-overlay-run", "--", "/usr/bin/umu-run", "--"])
            .env("PELI_OVERLAY_GENERAL", "1")
            .env("DXVK_HDR", "1")
            .env_remove("MANGOHUD_CONFIG");
        let command = restricted(&command);
        assert_eq!(words(&command), ["/usr/bin/gamemoderun", "/usr/bin/umu-run", "--"]);
        let environment: Vec<_> = command.get_envs().collect();
        assert_eq!(
            environment,
            [
                ("DXVK_HDR".as_ref(), Some("1".as_ref())),
                ("MANGOHUD_CONFIG".as_ref(), None),
            ]
        );
    }
}
