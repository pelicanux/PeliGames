//! Typed per-game settings state, input synchronization, and asynchronous persistence for Details tabs.

use super::*;
use crate::widgets::input::TextInput;
use gpui::{prelude::*, *};
use peligames_desktop::{
    details_settings::{
        AdvancedSettings, EntrySettings, LauncherShortcut, ProfileOptions, ResetSection,
    },
    installation::InstalledProton,
    monitoring::Settings as MonitoringProfile,
    nav_hover::NavHover,
};
use std::{cell::RefCell, collections::BTreeMap};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OptionsCategory {
    #[default]
    Execution,
    Game,
    Maintenance,
    Overlay,
    Advanced,
}

impl OptionsCategory {
    pub const ALL: [Self; 5] = [
        Self::Execution,
        Self::Game,
        Self::Maintenance,
        Self::Overlay,
        Self::Advanced,
    ];

    pub fn available() -> impl Iterator<Item = Self> {
        Self::ALL.into_iter().filter(|category| {
            *category != Self::Overlay || peligames_desktop::game_overlay::published()
        })
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Execution => "execution",
            Self::Game => "game",
            Self::Maintenance => "maintenance",
            Self::Overlay => "overlay",
            Self::Advanced => "advanced",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Execution => "proton",
            Self::Game => "settings",
            Self::Maintenance => "repair",
            Self::Overlay => "monitoring",
            Self::Advanced => "sliders",
        }
    }
}

#[derive(Clone)]
pub struct ExecutableChoiceModal {
    pub selected: String,
    pub choices: Vec<LibraryGame>,
    pub busy: bool,
    pub error: Option<String>,
    pub focus: FocusHandle,
    pub material: crate::widgets::dialog::Material,
}

pub struct DetailsSettingsState {
    pub loaded_key: Option<String>,
    pub draft: AdvancedSettings,
    pub runners: Vec<InstalledProton>,
    pub capabilities: BTreeMap<String, String>,
    pub monitoring_profile: Option<MonitoringProfile>,
    pub shortcuts: Vec<LauncherShortcut>,
    pub profile_options: Option<ProfileOptions>,
    pub busy: bool,
    pub error: Option<String>,
    pub status: Option<String>,
    pub status_task: Option<gpui::Task<()>>,
    pub dll_editor_open: bool,
    pub recent_protons: Vec<String>,
    pub(super) pending_proton: Option<String>,
    pub group: Option<String>,
    pub reset_scope: ResetSection,
    pub confirm_reset: Option<ResetSection>,
    pub reset_report: Option<(Vec<String>, Vec<String>)>,
    pub programs_panel_open: bool,
    pub(super) programs_loading: bool,
    pub(super) program_picker_open: bool,
    pub executable_modal: Option<ExecutableChoiceModal>,
    pub bg_fps_input: Option<Entity<TextInput>>,
    pub name_input: Option<Entity<TextInput>>,
    pub prefix_input: Option<Entity<TextInput>>,
    pub executable_input: Option<Entity<TextInput>>,
    pub external_directory_input: Option<Entity<TextInput>>,
    pub launch_options_input: Option<Entity<TextInput>>,
    pub dll_overrides_input: Option<Entity<TextInput>>,
    pub input_subscriptions: Vec<gpui::Subscription>,
    pub syncing_inputs: bool,
    pub last_name_input_raw: String,
    pub last_prefix_input_raw: String,
    pub last_executable_input_raw: String,
    pub last_external_directory_input_raw: String,
    pub last_launch_input_raw: String,
    pub last_dll_input_raw: String,
    pub draft_name: String,
    pub draft_prefix: Option<String>,
    pub draft_executable: String,
    pub draft_external_directory: Option<String>,
    pub pending_auto_save: Option<Option<String>>,
    pub advanced_search: Option<Entity<TextInput>>,
    pub gs_width: Option<Entity<TextInput>>,
    pub gs_height: Option<Entity<TextInput>>,
    pub gs_output_width: Option<Entity<TextInput>>,
    pub gs_output_height: Option<Entity<TextInput>>,
    pub gs_fps: Option<Entity<TextInput>>,
    pub gs_fps_unfocused: Option<Entity<TextInput>>,
    pub gs_additional: Option<Entity<TextInput>>,
    pub wrapper_program: Option<Entity<TextInput>>,
    pub wrapper_args: Option<Entity<TextInput>>,
    pub option_inputs: BTreeMap<String, Entity<TextInput>>,
    pub options_category: OptionsCategory,
    pub options_hovered_category: Option<OptionsCategory>,
    pub options_nav_motion: RefCell<NavHover>,
    pub options_nav_initialized: bool,
    pub(super) overlay: super::overlay_status::OverlayStatus,
}

impl Default for DetailsSettingsState {
    fn default() -> Self {
        Self {
            loaded_key: None,
            draft: AdvancedSettings::default(),
            runners: Vec::new(),
            capabilities: BTreeMap::new(),
            monitoring_profile: None,
            shortcuts: Vec::new(),
            profile_options: None,
            busy: false,
            error: None,
            status: None,
            status_task: None,
            dll_editor_open: false,
            recent_protons: Vec::new(),
            pending_proton: None,
            group: None,
            reset_scope: ResetSection::Advanced,
            confirm_reset: None,
            reset_report: None,
            programs_panel_open: false,
            programs_loading: false,
            program_picker_open: false,
            executable_modal: None,
            bg_fps_input: None,
            name_input: None,
            prefix_input: None,
            executable_input: None,
            external_directory_input: None,
            launch_options_input: None,
            dll_overrides_input: None,
            input_subscriptions: Vec::new(),
            syncing_inputs: false,
            last_name_input_raw: String::new(),
            last_prefix_input_raw: String::new(),
            last_executable_input_raw: String::new(),
            last_external_directory_input_raw: String::new(),
            last_launch_input_raw: String::new(),
            last_dll_input_raw: String::new(),
            draft_name: String::new(),
            draft_prefix: None,
            draft_executable: String::new(),
            draft_external_directory: None,
            pending_auto_save: None,
            advanced_search: None,
            gs_width: None,
            gs_height: None,
            gs_output_width: None,
            gs_output_height: None,
            gs_fps: None,
            gs_fps_unfocused: None,
            gs_additional: None,
            wrapper_program: None,
            wrapper_args: None,
            option_inputs: BTreeMap::new(),
            options_category: OptionsCategory::Execution,
            options_hovered_category: None,
            options_nav_motion: RefCell::new(NavHover::default()),
            options_nav_initialized: false,
            overlay: Default::default(),
        }
    }
}

fn observe_tracked_input<F>(
    subscriptions: &mut Vec<gpui::Subscription>,
    input: &Entity<TextInput>,
    cx: &mut Context<Shell>,
    mut get_last: impl FnMut(&mut DetailsSettingsState) -> &mut String + 'static,
    mut on_change: F,
) where
    F: FnMut(&mut Shell, String, &mut Context<Shell>) + 'static,
{
    subscriptions.push(cx.observe(input, move |shell, entity, cx| {
        if shell.details_runtime.settings.syncing_inputs
            || shell.details_runtime.settings.loaded_key.is_none()
        {
            return;
        }
        let raw_untrimmed = entity.read(cx).content.to_string();
        let last = get_last(&mut shell.details_runtime.settings);
        if *last == raw_untrimmed {
            return;
        }
        *last = raw_untrimmed.clone();
        on_change(shell, raw_untrimmed, cx);
    }));
}

pub(super) fn sync_tracked_input(
    slot: &Option<Entity<TextInput>>,
    last_raw: &mut String,
    target: &str,
    normalize_path_slashes: bool,
    cx: &mut Context<Shell>,
) {
    let Some(entity) = slot.as_ref() else {
        return;
    };
    let current = entity.read(cx).content.to_string();
    let unchanged = if normalize_path_slashes {
        current.trim().trim_end_matches('/') == target.trim().trim_end_matches('/')
    } else {
        current.trim() == target.trim()
    };
    if !unchanged {
        *last_raw = target.to_owned();
        entity.update(cx, |input, cx| input.set_content(target.to_owned(), cx));
    } else {
        *last_raw = current;
    }
}

fn merge_metadata_into_game(
    game: &mut LibraryGame,
    meta: &peligames_desktop::game_details::Metadata,
) {
    if let Some(prefix) = &meta.prefix {
        game.prefix = Some(prefix.clone());
    }
    if let Some(executable) = &meta.executable {
        game.executable = Some(executable.clone());
    }
    if let Some(directory) = &meta.directory {
        game.directory = Some(directory.clone());
    }
    if let Some(proton) = &meta.proton {
        game.proton = Some(proton.clone());
    }
}

impl DetailsSettingsState {
    pub fn ensure_inputs(&mut self, cx: &mut Context<Shell>) {
        let make = |placeholder: &str, cx: &mut Context<Shell>| {
            let ph = placeholder.to_owned();
            cx.new(move |cx| TextInput::new(ph, cx))
        };
        let text_scale = palette(cx).text_scale;
        let make_bar = |placeholder: &str, cx: &mut Context<Shell>| {
            let ph = placeholder.to_owned();
            cx.new(move |cx| {
                let mut i = TextInput::new(ph, cx);
                i.compact_chrome = true;
                i.compact_font_size = 13. * text_scale;
                i
            })
        };
        if self.external_directory_input.is_none() {
            let input = make_bar("", cx);
            observe_tracked_input(
                &mut self.input_subscriptions,
                &input,
                cx,
                |s| &mut s.last_external_directory_input_raw,
                |shell, raw_untrimmed, cx| {
                    let trimmed = raw_untrimmed.trim().to_string();
                    if trimmed.is_empty()
                        || shell
                            .details_runtime
                            .selected
                            .as_ref()
                            .is_none_or(|g| g.external_id.is_none())
                    {
                        return;
                    }
                    let same = shell
                        .details_runtime
                        .settings
                        .draft_external_directory
                        .as_deref()
                        .is_some_and(|d| {
                            d.trim().trim_end_matches('/') == trimmed.trim_end_matches('/')
                        });
                    if same || !std::path::Path::new(&trimmed).is_dir() {
                        return;
                    }
                    shell.details_runtime.settings.error = None;
                    shell.details_runtime.settings.draft_external_directory = Some(trimmed);
                    shell.auto_save_details_advanced(Some("Diretório atualizado."), cx);
                },
            );
            self.external_directory_input = Some(input);
        }
        if self.bg_fps_input.is_none() {
            self.bg_fps_input = Some(make("FPS personalizado", cx));
        }
        if self.name_input.is_none() {
            let input = make_bar("Nome do jogo", cx);
            observe_tracked_input(
                &mut self.input_subscriptions,
                &input,
                cx,
                |s| &mut s.last_name_input_raw,
                |shell, raw_untrimmed, cx| {
                    let trimmed = raw_untrimmed.trim().to_string();
                    if trimmed.is_empty()
                        || shell.details_runtime.settings.draft_name.trim() == trimmed
                    {
                        return;
                    }
                    shell.details_runtime.settings.error = None;
                    shell.details_runtime.settings.draft_name = trimmed;
                    shell.auto_save_details_advanced(Some("Nome atualizado."), cx);
                },
            );
            self.name_input = Some(input);
        }
        if self.prefix_input.is_none() {
            let input = make_bar("", cx);
            observe_tracked_input(
                &mut self.input_subscriptions,
                &input,
                cx,
                |s| &mut s.last_prefix_input_raw,
                |shell, raw_untrimmed, cx| {
                    let trimmed = raw_untrimmed.trim().to_string();
                    if trimmed.is_empty() {
                        return;
                    }
                    let same = shell
                        .details_runtime
                        .settings
                        .draft_prefix
                        .as_deref()
                        .is_some_and(|p| {
                            p.trim().trim_end_matches('/') == trimmed.trim_end_matches('/')
                        });
                    if same
                        || peligames_desktop::details_settings::validate_prefix_path(&trimmed)
                            .is_err()
                    {
                        return;
                    }
                    shell.details_runtime.settings.error = None;
                    shell.details_runtime.settings.draft_prefix = Some(trimmed);
                    shell.auto_save_details_advanced(Some("Prefixo atualizado."), cx);
                },
            );
            self.prefix_input = Some(input);
        }
        if self.executable_input.is_none() {
            let input = make_bar("", cx);
            observe_tracked_input(
                &mut self.input_subscriptions,
                &input,
                cx,
                |s| &mut s.last_executable_input_raw,
                |shell, raw_untrimmed, cx| {
                    let trimmed = raw_untrimmed.trim().to_string();
                    if trimmed.is_empty()
                        || shell
                            .details_runtime
                            .settings
                            .draft_executable
                            .trim()
                            .trim_end_matches('/')
                            == trimmed.trim_end_matches('/')
                        || peligames_desktop::details_settings::validate_executable_path(&trimmed)
                            .is_err()
                    {
                        return;
                    }
                    shell.details_runtime.settings.error = None;
                    shell.details_runtime.settings.draft_executable = trimmed;
                    shell.auto_save_details_advanced(Some("Executável atualizado."), cx);
                },
            );
            self.executable_input = Some(input);
        }
        if self.launch_options_input.is_none() {
            let input = make_bar("EXEMPLO=1 %command% -janela", cx);
            observe_tracked_input(
                &mut self.input_subscriptions,
                &input,
                cx,
                |s| &mut s.last_launch_input_raw,
                |shell, raw_untrimmed, cx| {
                    let raw = raw_untrimmed.trim().to_string();
                    let next_val = (!raw.is_empty()).then_some(raw);
                    let current_trimmed = shell
                        .details_runtime
                        .settings
                        .draft
                        .launch_options
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty());
                    if current_trimmed == next_val.as_deref() {
                        return;
                    }
                    shell.details_runtime.settings.draft.launch_options = next_val;
                    shell.auto_save_details_advanced(Some("Opções de inicialização salvas."), cx);
                },
            );
            self.launch_options_input = Some(input);
        }
        if self.dll_overrides_input.is_none() {
            let input = make_bar("dxgi=n,b;dinput8=n,b", cx);
            observe_tracked_input(
                &mut self.input_subscriptions,
                &input,
                cx,
                |s| &mut s.last_dll_input_raw,
                |shell, raw_untrimmed, cx| {
                    let trimmed = raw_untrimmed.trim().to_string();
                    if !trimmed.is_empty()
                        && !peligames_desktop::details_settings::valid_dll_overrides(&trimmed)
                    {
                        shell.details_runtime.settings.error = Some(shell.i18n.section(
                            "ui-wine-dll-priorities",
                            "use_the_format_dxgi_n_b_dinput8_n_b",
                        ));
                        cx.notify();
                        return;
                    }
                    shell.details_runtime.settings.error = None;
                    let enable = !trimmed.is_empty();
                    if shell.details_runtime.settings.draft.dll_overrides == trimmed
                        && shell.details_runtime.settings.draft.on("dll_overrides") == enable
                    {
                        cx.notify();
                        return;
                    }
                    shell.details_runtime.settings.draft.dll_overrides = trimmed;
                    shell
                        .details_runtime
                        .settings
                        .draft
                        .options
                        .insert("dll_overrides".into(), enable);
                    shell.auto_save_details_advanced(Some("Prioridade de DLLs salva."), cx);
                },
            );
            self.dll_overrides_input = Some(input);
        }
        if self.advanced_search.is_none() {
            let input = make("Buscar opção avançada…", cx);
            let scale = palette(cx).text_scale;
            input.update(cx, |input, _| {
                input.compact_chrome = true;
                input.compact_font_size = 14. * scale;
            });
            self.advanced_search = Some(input);
        }
        if self.gs_width.is_none() {
            self.gs_width = Some(make("1920", cx));
        }
        if self.gs_height.is_none() {
            self.gs_height = Some(make("1080", cx));
        }
        if self.gs_output_width.is_none() {
            self.gs_output_width = Some(make("2560", cx));
        }
        if self.gs_output_height.is_none() {
            self.gs_output_height = Some(make("1440", cx));
        }
        if self.gs_fps.is_none() {
            self.gs_fps = Some(make("0", cx));
        }
        if self.gs_fps_unfocused.is_none() {
            self.gs_fps_unfocused = Some(make("0", cx));
        }
        if self.gs_additional.is_none() {
            self.gs_additional = Some(make("--sharpness 5", cx));
        }
        if self.wrapper_program.is_none() {
            self.wrapper_program = Some(make("/usr/bin/comando", cx));
        }
        if self.wrapper_args.is_none() {
            self.wrapper_args = Some(make("argumentos opcionais", cx));
        }
        for spec in peligames_desktop::details_settings::advanced_option_catalog() {
            if spec.min.is_some() && !self.option_inputs.contains_key(&spec.id) {
                let entity = make(&spec.value, cx);
                self.option_inputs.insert(spec.id, entity);
            }
        }
    }

    pub fn sync_from_draft(&mut self, game: &LibraryGame, cx: &mut Context<Shell>) {
        self.ensure_inputs(cx);
        self.syncing_inputs = true;
        let name = game.info.name.clone();
        let prefix = game.prefix.clone().filter(|p| !p.trim().is_empty());
        let executable = game.executable.clone().unwrap_or_else(|| {
            if game.external_id.is_some() {
                String::new()
            } else {
                game.id().to_owned()
            }
        });
        let ext_dir = game.directory.clone().unwrap_or_else(|| game.id().into());
        self.draft_name = name.clone();
        self.draft_prefix = prefix.clone();
        self.draft_executable = executable.clone();
        self.draft_external_directory = Some(ext_dir.clone());
        sync_tracked_input(
            &self.name_input,
            &mut self.last_name_input_raw,
            &name,
            false,
            cx,
        );
        sync_tracked_input(
            &self.prefix_input,
            &mut self.last_prefix_input_raw,
            prefix.as_deref().unwrap_or(""),
            true,
            cx,
        );
        sync_tracked_input(
            &self.executable_input,
            &mut self.last_executable_input_raw,
            &executable,
            true,
            cx,
        );
        sync_tracked_input(
            &self.external_directory_input,
            &mut self.last_external_directory_input_raw,
            &ext_dir,
            true,
            cx,
        );
        let set = |slot: &Option<Entity<TextInput>>, value: String, cx: &mut Context<Shell>| {
            if let Some(entity) = slot.as_ref() {
                entity.update(cx, |input, cx| input.set_content(value, cx));
            }
        };
        set(
            &self.bg_fps_input,
            self.draft
                .background_fps
                .filter(|v| *v > 0)
                .map(|v| v.to_string())
                .unwrap_or_default(),
            cx,
        );
        let launch_draft = self.draft.launch_options.clone().unwrap_or_default();
        sync_tracked_input(
            &self.launch_options_input,
            &mut self.last_launch_input_raw,
            &launch_draft,
            false,
            cx,
        );
        let dlls = self.draft.dll_overrides.clone();
        sync_tracked_input(
            &self.dll_overrides_input,
            &mut self.last_dll_input_raw,
            &dlls,
            false,
            cx,
        );
        let g = &self.draft.gamescope;
        let num = |n: u32| if n > 0 { n.to_string() } else { String::new() };
        set(&self.gs_width, num(g.width), cx);
        set(&self.gs_height, num(g.height), cx);
        set(&self.gs_output_width, num(g.output_width), cx);
        set(&self.gs_output_height, num(g.output_height), cx);
        set(&self.gs_fps, num(g.fps), cx);
        set(&self.gs_fps_unfocused, num(g.fps_unfocused), cx);
        set(&self.gs_additional, g.additional_options.clone(), cx);
        for spec in peligames_desktop::details_settings::advanced_option_catalog() {
            if let Some(entity) = self.option_inputs.get(&spec.id) {
                let value = self
                    .draft
                    .option_values
                    .get(&spec.id)
                    .cloned()
                    .unwrap_or(spec.value);
                entity.update(cx, |input, cx| input.set_content(value, cx));
            }
        }
        self.syncing_inputs = false;
    }
}

impl Shell {
    pub(super) fn load_details_settings(&mut self, game: &LibraryGame, cx: &mut Context<Self>) {
        if game.info.launcher != "PeliGames" && game.external_id.is_none() {
            return;
        }
        let key = crate::screens::library::model::identity(game);
        if self.details_runtime.settings.loaded_key.as_deref() == Some(&key) {
            return;
        }
        self.details_runtime.settings.loaded_key = None;
        self.details_runtime.settings.error = None;
        self.details_runtime.settings.status = None;
        self.details_runtime.settings.status_task = None;
        self.details_runtime.settings.last_name_input_raw.clear();
        self.details_runtime.settings.last_prefix_input_raw.clear();
        self.details_runtime.settings.last_executable_input_raw.clear();
        self.details_runtime
            .settings
            .last_external_directory_input_raw
            .clear();
        self.details_runtime.settings.last_launch_input_raw.clear();
        self.details_runtime.settings.last_dll_input_raw.clear();
        self.details_runtime.settings.pending_auto_save = None;
        self.details_runtime.settings.pending_proton = None;
        self.details_runtime.settings.recent_protons.clear();
        self.details_runtime.settings.reset_scope = ResetSection::Advanced;
        self.details_runtime.settings.confirm_reset = None;
        self.details_runtime.settings.programs_panel_open = false;
        self.details_runtime.settings.group = None;
        self.details_runtime.settings.dll_editor_open = false;
        self.details_runtime.settings.options_category = OptionsCategory::Execution;
        self.details_runtime.settings.options_hovered_category = None;
        *self.details_runtime.settings.options_nav_motion.borrow_mut() = NavHover::default();
        self.details_runtime.settings.options_nav_initialized = false;
        self.details_runtime.dismiss_dropdown();
        let mut game_initial = game.clone();
        if let Some(meta) = &self.details_runtime.metadata {
            merge_metadata_into_game(&mut game_initial, meta);
        }
        self.details_runtime
            .settings
            .sync_from_draft(&game_initial, cx);
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        let home = self.isolated_home.clone();
        let game_clone = game.clone();
        let game_for_sync = game.clone();
        let token = self.details_runtime.request.clone();
        let proton_path = self
            .details_runtime
            .metadata
            .as_ref()
            .and_then(|m| m.proton.clone());
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    let advanced = host.game_advanced_settings(&sources, &game_clone);
                    let runners = host.installation_runners(&home).unwrap_or_default();
                    let capabilities = proton_path
                        .as_deref()
                        .map(|p| host.runner_capabilities(std::path::Path::new(p)))
                        .unwrap_or_default();
                    let monitoring_profile = host.monitoring_profile().ok().map(|p| p.settings);
                    let shortcuts = host.launcher_shortcuts(game_clone.id()).unwrap_or_default();
                    let profile_options = host.profile_options(game_clone.id()).ok();
                    (
                        advanced,
                        runners,
                        capabilities,
                        monitoring_profile,
                        shortcuts,
                        profile_options,
                    )
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if !Arc::ptr_eq(&token, &s.details_runtime.request) {
                    return;
                }
                let (advanced, runners, capabilities, monitoring_profile, shortcuts, profile_options) = loaded;
                s.details_runtime.settings.loaded_key = Some(key);
                s.details_runtime.settings.status = None;
                s.details_runtime.settings.status_task = None;
                s.details_runtime.settings.error = None;
                match advanced {
                    Ok(advanced) => s.details_runtime.settings.draft = advanced,
                    Err(error) => s.details_runtime.settings.error = Some(error),
                }
                s.details_runtime.settings.runners = runners;
                s.details_runtime.settings.capabilities = capabilities;
                s.details_runtime.settings.monitoring_profile = monitoring_profile;
                s.details_runtime.settings.shortcuts = shortcuts;
                s.details_runtime.settings.profile_options = profile_options;
                let mut game_for_sync = game_for_sync;
                if let Some(meta) = &s.details_runtime.metadata {
                    merge_metadata_into_game(&mut game_for_sync, meta);
                }
                s.details_runtime
                    .settings
                    .sync_from_draft(&game_for_sync, cx);
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn set_details_save_status(
        &mut self,
        status: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.details_runtime.settings.status_task = None;
        self.details_runtime.settings.status = status;
        if self.details_runtime.settings.status.is_some() {
            let token = self.details_runtime.request.clone();
            self.details_runtime.settings.status_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(3))
                    .await;
                let _ = this.update(cx, |s, cx| {
                    if Arc::ptr_eq(&token, &s.details_runtime.request) {
                        s.details_runtime.settings.status = None;
                        s.details_runtime.settings.status_task = None;
                        cx.notify();
                    }
                });
            }));
        }
    }

    pub(super) fn auto_save_details_advanced(
        &mut self,
        status: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if self.details_runtime.settings.busy {
            self.details_runtime.settings.pending_auto_save = Some(status.map(str::to_owned));
            return;
        }
        let next = self.details_runtime.settings.draft.clone();
        self.commit_details_advanced(next, status, cx);
    }

    pub(super) fn commit_details_advanced(
        &mut self,
        next: AdvancedSettings,
        status: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        let meta = self.details_runtime.metadata.as_ref();
        let proton = meta.and_then(|m| m.proton.clone()).unwrap_or_default();
        let name = if !self.details_runtime.settings.draft_name.trim().is_empty() {
            self.details_runtime.settings.draft_name.trim().to_owned()
        } else {
            game.info.name.clone()
        };
        let executable = if !self
            .details_runtime
            .settings
            .draft_executable
            .trim()
            .is_empty()
        {
            self.details_runtime
                .settings
                .draft_executable
                .trim()
                .to_owned()
        } else {
            meta.and_then(|m| m.executable.clone())
                .or_else(|| game.executable.clone())
                .unwrap_or_else(|| {
                    if game.external_id.is_some() {
                        String::new()
                    } else {
                        game.id().to_owned()
                    }
                })
        };
        let external_directory = game.external_id.as_ref().and_then(|_| {
            self.details_runtime
                .settings
                .draft_external_directory
                .clone()
                .filter(|d| !d.trim().is_empty())
        });
        self.commit_details_patch(
            name,
            proton,
            executable,
            next,
            status,
            external_directory,
            cx,
        );
    }

    pub(super) fn commit_details_entry(
        &mut self,
        name: String,
        proton: String,
        executable: String,
        advanced: AdvancedSettings,
        status: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        self.commit_details_patch(name, proton, executable, advanced, status, None, cx);
    }
    pub(super) fn commit_details_patch(
        &mut self,
        name: String,
        proton: String,
        executable: String,
        advanced: AdvancedSettings,
        status: Option<&str>,
        directory: Option<String>,
        cx: &mut Context<Self>,
    ) {
        if self.details_runtime.settings.busy {
            return;
        }
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        let path = game.id().to_string();
        let prefix = self
            .details_runtime
            .settings
            .draft_prefix
            .clone()
            .filter(|p| !p.trim().is_empty())
            .or_else(|| {
                self.details_runtime
                    .metadata
                    .as_ref()
                    .and_then(|m| m.prefix.clone())
            })
            .or_else(|| game.prefix.clone());
        let status = status.map(str::to_owned);
        self.details_runtime.settings.busy = true;
        self.details_runtime.settings.error = None;
        self.set_details_save_status(None, cx);
        cx.notify();
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        let home = self.isolated_home.clone();
        let proton_for_caps = proton.clone();
        let key = crate::screens::library::model::identity(&game);
        let token = self.details_runtime.request.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let renamed = game.external_id.is_none() && game.info.name != name;
                    let updated = host.configure_details(
                        &sources,
                        &game,
                        EntrySettings {
                            path,
                            name,
                            proton,
                            executable,
                            prefix,
                            advanced: Some(advanced),
                        },
                        directory.as_deref(),
                    )?;
                    if renamed {
                        host.rename_program_shortcuts(&home, updated.id());
                    }
                    let meta = host.game_metadata(&sources, &updated)?;
                    let adv = host
                        .game_advanced_settings(&sources, &updated)
                        .unwrap_or_default();
                    let caps = if proton_for_caps.is_empty() {
                        BTreeMap::new()
                    } else {
                        host.runner_capabilities(std::path::Path::new(&proton_for_caps))
                    };
                    let games = host.library().ok();
                    Ok::<_, String>((updated, meta, adv, caps, games))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if !Arc::ptr_eq(&token, &s.details_runtime.request)
                    && s.details_runtime
                        .selected
                        .as_ref()
                        .is_none_or(|g| crate::screens::library::model::identity(g) != key)
                {
                    return;
                }
                s.details_runtime.settings.busy = false;
                s.details_runtime.settings.pending_proton = None;
                if let Some(pending_status) = s.details_runtime.settings.pending_auto_save.take() {
                    match result {
                        Ok((mut updated, meta, _adv, caps, maybe_games)) => {
                            merge_metadata_into_game(&mut updated, &meta);
                            if let Some(games) = maybe_games {
                                s.set_library_games(games);
                            } else if let Some(slot) = s.games.iter_mut().find(|g| {
                                g.id() == updated.id() && g.info.launcher == updated.info.launcher
                            }) {
                                *slot = updated.clone();
                            }
                            s.details_runtime.selected = Some(updated);
                            s.details_runtime.metadata = Some(meta);
                            s.details_runtime.settings.capabilities = caps;
                        }
                        Err(error) => {
                            s.details_runtime.settings.error = Some(error);
                        }
                    }
                    let next = s.details_runtime.settings.draft.clone();
                    s.commit_details_advanced(next, pending_status.as_deref(), cx);
                    cx.notify();
                    return;
                }
                match result {
                    Ok((mut updated, meta, adv, caps, maybe_games)) => {
                        merge_metadata_into_game(&mut updated, &meta);
                        if let Some(games) = maybe_games {
                            s.set_library_games(games);
                        } else if let Some(slot) = s.games.iter_mut().find(|g| {
                            g.id() == updated.id() && g.info.launcher == updated.info.launcher
                        }) {
                            *slot = updated.clone();
                        }
                        s.details_runtime.selected = Some(updated.clone());
                        if meta.steam_pending {
                            let notice = s.i18n.section("ui-steam-pending-actions", "complete_steam_setup");
                            s.push_notice("info", Some(&updated.info.name), notice, None, cx);
                        }
                        s.details_runtime.metadata = Some(meta);
                        s.details_runtime.settings.draft = adv;
                        s.details_runtime.settings.capabilities = caps;
                        s.set_details_save_status(status.or_else(|| Some("Salvo".into())), cx);
                        s.details_runtime.settings.sync_from_draft(&updated, cx);
                    }
                    Err(error) => {
                        s.details_runtime.settings.error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn commit_details_reset(&mut self, section: ResetSection, cx: &mut Context<Self>) {
        if self.details_runtime.settings.busy {
            return;
        }
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        self.details_runtime.settings.busy = true;
        self.details_runtime.settings.error = None;
        self.details_runtime.settings.reset_report = None;
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        let token = self.details_runtime.request.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let updated = host.reset_details(&sources, &game, section)?;
                    let meta = host.game_metadata(&sources, &updated)?;
                    let adv = host
                        .game_advanced_settings(&sources, &updated)
                        .unwrap_or_default();
                    let games = host.library().ok();
                    Ok::<_, String>((updated, meta, adv, games))
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if !Arc::ptr_eq(&token, &s.details_runtime.request) {
                    return;
                }
                s.details_runtime.settings.busy = false;
                s.details_runtime.settings.confirm_reset = None;
                match result {
                    Ok((mut updated, meta, adv, maybe_games)) => {
                        merge_metadata_into_game(&mut updated, &meta);
                        if let Some(games) = maybe_games {
                            s.set_library_games(games);
                        }
                        s.details_runtime.selected = Some(updated.clone());
                        s.details_runtime.metadata = Some(meta);
                        s.details_runtime.settings.draft = adv;
                        s.details_runtime.settings.sync_from_draft(&updated, cx);
                        let note = s.i18n.section("native-maintenance", "game_reset_done");
                        s.details_runtime.settings.reset_report = Some((vec![note], vec![]));
                        if let Some(mounted) = &s.details_runtime.addon_panel {
                            mounted.panel.update(cx, |panel, cx| panel.launch_changed(cx));
                        }
                    }
                    Err(error) => {
                        s.details_runtime.settings.error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn create_details_desktop_shortcut(&mut self, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        let host = self.services.clone();
        let ok_msg = self
            .i18n
            .section("ui-modern-game-options", "desktop_shortcut_created");
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.create_details_shortcut(&game, None) })
                .await;
            let _ = this.update(cx, |s, cx| {
                match result {
                    Ok(saved) => {
                        s.details_runtime.settings.error = None;
                        s.set_details_save_status(
                            Some(format!("{ok_msg} ({})", saved.display())),
                            cx,
                        );
                    }
                    Err(error) => s.details_runtime.settings.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn prompt_details_path(
        &mut self,
        directories: bool,
        prompt: String,
        on_pick: impl FnOnce(&mut Self, String, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.prompt_details_path_result(directories, prompt, |shell, path, cx| {
            if let Some(path) = path {
                on_pick(shell, path, cx);
            }
        }, cx);
    }

    fn prompt_details_path_result(
        &mut self,
        directories: bool,
        prompt: String,
        on_finish: impl FnOnce(&mut Self, Option<String>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let request = self.details_runtime.request.clone();
        let result = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: !directories,
            directories,
            multiple: false,
            accept_label: None,
            title: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let result = result.await;
            let _ = this.update(cx, |shell, cx| {
                if !Arc::ptr_eq(&request, &shell.details_runtime.request) {
                    return;
                }
                let path = match result {
                    Ok(Ok(Some(paths))) => paths.first().map(|path| path.to_string_lossy().into_owned()),
                    Ok(Err(error)) => {
                        shell.details_runtime.settings.error = Some(error.to_string());
                        cx.notify();
                        None
                    }
                    _ => None,
                };
                on_finish(shell, path, cx);
            });
        })
        .detach();
    }

    pub(super) fn pick_and_run_prefix_program(&mut self, cx: &mut Context<Self>) {
        if self.details_runtime.settings.program_picker_open {
            return;
        }
        self.details_runtime.settings.program_picker_open = true;
        let prompt = self.i18n.section("gameModes", "executable");
        self.prompt_details_path_result(
            false,
            prompt,
            |shell, path, cx| {
                shell.details_runtime.settings.program_picker_open = false;
                if let Some(path) = path {
                    shell.run_details_prefix_program(path, cx);
                }
                cx.notify();
            },
            cx,
        );
        cx.notify();
    }

    pub(super) fn run_details_prefix_program(
        &mut self,
        executable: String,
        cx: &mut Context<Self>,
    ) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        let host = self.services.clone();
        let home = self.isolated_home.clone();
        let token = self.details_runtime.request.clone();
        self.details_runtime.settings.error = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.run_details_program(&home, &game, &executable) })
                .await;
            let _ = this.update(cx, |s, cx| {
                if !Arc::ptr_eq(&token, &s.details_runtime.request) {
                    return;
                }
                match result {
                    Ok(maybe_status) => {
                        s.details_runtime.settings.error = None;
                        if let Some(status) = maybe_status {
                            s.upsert_execution_status(status);
                            s.ensure_execution_poller(cx);
                        }
                    }
                    Err(error) => {
                        s.details_runtime.settings.error = Some(error);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn toggle_details_programs_panel(&mut self, cx: &mut Context<Self>) {
        let open = !self.details_runtime.settings.programs_panel_open;
        self.details_runtime.settings.programs_panel_open = open;
        self.details_runtime.settings.error = None;
        cx.notify();
        if !open || self.details_runtime.settings.programs_loading {
            return;
        }
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        if game.external_id.is_some() {
            return;
        }
        self.details_runtime.settings.programs_loading = true;
        let path = game.id().to_string();
        let host = self.services.clone();
        let token = self.details_runtime.request.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(async move {
                    let shortcuts = host.launcher_shortcuts(&path);
                    let profile_options = host.profile_options(&path).ok();
                    (shortcuts, profile_options)
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                if !Arc::ptr_eq(&token, &s.details_runtime.request) {
                    return;
                }
                s.details_runtime.settings.programs_loading = false;
                match loaded.0 {
                    Ok(shortcuts) => s.details_runtime.settings.shortcuts = shortcuts,
                    Err(error) => s.details_runtime.settings.error = Some(error),
                }
                s.details_runtime.settings.profile_options = loaded.1;
                cx.notify();
            });
        })
        .detach();
    }
}

pub(super) fn details_card(cx: &App) -> Div {
    let colors = palette(cx);
    div()
        .w_full()
        .min_w_0()
        .p(px(18.))
        .rounded(px(17.))
        .border_1()
        .border_color(colors.line)
        .bg(super::material::panel_background(colors))
        .when(!colors.opaque, |d| {
            d.backdrop_blur(px(super::material::panel_blur(cx)))
        })
        .text_size(px(14. * colors.text_scale))
        .flex()
        .flex_col()
}

pub(super) fn details_save_status_badge(
    cx: &App,
    state: &DetailsSettingsState,
    scale: f32,
) -> Option<Stateful<Div>> {
    let colors = palette(cx);
    let (label, icon_name, bg, fg) = if state.busy {
        (
            "Salvando…",
            "save-status-saving",
            rgba(0x94a3b814),
            colors.muted,
        )
    } else if state.error.is_some() {
        (
            "Falha ao salvar",
            "save-status-error",
            rgba(0xf0a6a61a),
            0xf0a6a6,
        )
    } else if state.status.is_some() {
        ("Salvo", "save-status-saved", rgba(0x34d3991f), 0x63dd9c)
    } else {
        return None;
    };

    Some(
        div()
            .id("details-save-status-badge")
            .debug_selector(|| "details-save-status-badge".into())
            .h(px(30. * scale))
            .px(px(9.))
            .py(px(6.))
            .rounded(px(8.))
            .bg(bg)
            .flex()
            .items_center()
            .gap(px(7.))
            .whitespace_nowrap()
            .flex_shrink_0()
            .text_size(px(14. * scale))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.))
            .text_color(rgb(fg))
            .child(
                crate::widgets::icons::icon_colored(icon_name, rgb(fg))
                    .size(px(18. * scale))
                    .flex_shrink_0(),
            )
            .child(label),
    )
}

pub(super) fn details_panel_heading(
    cx: &App,
    title: impl IntoElement,
    state: &DetailsSettingsState,
    scale: f32,
) -> Div {
    let colors = palette(cx);

    div()
        .w_full()
        .min_w_0()
        .min_h(px(30.))
        .mb(px(14.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(15. * scale))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colors.text))
                .child(title),
        )
        .children(details_save_status_badge(cx, state, scale))
}

pub(super) fn details_row(cx: &App, with_border: bool) -> Div {
    let colors = palette(cx);
    div()
        .w_full()
        .min_h(px(48.))
        .py(px(10.))
        .when(with_border, |d| d.border_b_1().border_color(colors.line))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(14.))
}

pub(super) fn details_input_bar(
    cx: &App,
    id: &'static str,
    input: Entity<TextInput>,
    monospace: bool,
    disabled: bool,
    trailing: Option<AnyElement>,
) -> Stateful<Div> {
    let colors = palette(cx);
    let focus_entity = input.clone();
    let mut inner = div().flex_1().min_w_0().child(input);
    if monospace {
        inner = inner.font_family("monospace");
    }
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .w_full()
        .h(px(38.))
        .px(px(12.))
        .rounded(px(9.))
        .border_1()
        .border_color(colors.line)
        .bg(colors.card2)
        .flex()
        .items_center()
        .gap(px(8.))
        .when(disabled, |d| d.opacity(0.6))
        .when(!disabled, |d| {
            d.cursor_text().on_mouse_down(MouseButton::Left, move |_, w, cx| {
                focus_entity.focus_handle(cx).focus(w);
            })
        })
        .child(inner)
        .children(trailing)
}

pub(super) fn details_path_picker_btn(
    cx: &App,
    id: &'static str,
    disabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    let tint = if colors.light {
        rgb(colors.muted)
    } else {
        rgb(0x8fa9d3)
    };
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .size(px(26.))
        .rounded(px(6.))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(crate::widgets::icons::icon_colored("folderSearch", tint).size(px(18.)))
        .when(disabled, |d| d.opacity(0.45))
        .when(!disabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(colors.card))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        })
}

pub(super) fn details_mini_btn(
    cx: &App,
    id: impl Into<ElementId>,
    label: impl IntoElement,
    danger: bool,
    disabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    let mut el = div()
        .id(id)
        .h(px(32.))
        .px(px(12.))
        .rounded(px(10.))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .text_size(px(13. * colors.text_scale))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .flex_shrink_0();
    if danger {
        // `.modern-mini-btn.danger { color: #ff6b7a }`: only the text changes.
        el = el
            .border_color(colors.line)
            .bg(colors.card2)
            .text_color(rgb(0xff6b7a));
    } else {
        el = el
            .border_color(colors.line)
            .bg(colors.card2)
            .text_color(rgb(colors.text));
    }
    el.when(disabled, |d| d.opacity(0.45))
        .when(!disabled, |d| {
            d.cursor_pointer().hover(move |s| {
                // `.modern-mini-btn:hover { border-color: rgba(accent, .6) }`
                s.border_color(Hsla::from(rgb(colors.accent)).opacity(0.6))
            })
        })
        .child(label)
}

pub(super) fn details_segmented(cx: &App) -> Div {
    let colors = palette(cx);
    div()
        .p(px(3.))
        .rounded(px(13.))
        .border_1()
        .border_color(colors.line)
        .bg(colors.card2)
        .flex()
        .items_center()
        .gap(px(3.))
}

pub(super) fn details_segment_btn(
    cx: &App,
    id: impl Into<ElementId>,
    label: String,
    active: bool,
    disabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    div()
        .id(id)
        .min_w_0()
        .max_w(px(180.))
        .px(px(10.))
        .py(px(5.))
        .rounded(px(10.))
        .border_1()
        .border_color(if active {
            Hsla::from(rgb(colors.accent)).opacity(0.4)
        } else {
            transparent_black()
        })
        .bg(if active {
            Hsla::from(rgb(colors.accent)).opacity(0.16)
        } else {
            transparent_black()
        })
        .text_size(px(12. * colors.text_scale))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if active { colors.text } else { colors.muted }))
        .whitespace_nowrap()
        .when(disabled, |d| d.opacity(0.4))
        .when(!disabled, |d| {
            d.cursor_pointer().hover(move |s| {
                if active {
                    s
                } else {
                    s.text_color(rgb(colors.text))
                        .bg(Hsla::from(rgb(colors.accent)).opacity(0.1))
                }
            })
        })
        .child(div().min_w_0().truncate().child(label))
}

pub(super) fn neural_switch(cx:&App,id:impl Into<ElementId>,on:bool,disabled:bool)->Stateful<Div>{
    crate::widgets::toggle::option(cx,id,on,disabled)
}

pub(super) fn details_switch(
    cx: &App,
    id: impl Into<ElementId>,
    on: bool,
    disabled: bool,
) -> Stateful<Div> {
    let colors = palette(cx);
    div()
        .id(id)
        .flex_shrink_0()
        .w(px(38.))
        .h(px(22.))
        .rounded_full()
        .p(px(2.))
        .border_1()
        .border_color(if on {
            Hsla::from(rgb(colors.accent))
        } else {
            Hsla::from(colors.line)
        })
        .flex()
        .items_center()
        .justify_end()
        .when(!on, |d| d.justify_start())
        .bg(if on {
            Hsla::from(rgb(colors.accent)).opacity(0.42)
        } else {
            Hsla::from(colors.card2)
        })
        .when(disabled, |d| d.opacity(0.45))
        .when(!disabled, |d| d.cursor_pointer())
        .child(div().size(px(16.)).rounded_full().bg(rgb(if on {
            if colors.light { 0xffffff } else { 0xf1f5f9 }
        } else {
            colors.muted
        })))
}

pub(super) fn details_action_feedback(state: &DetailsSettingsState, _scale: f32) -> Div {
    let mut wrap = div().flex().flex_col().gap(px(6.));
    if let Some(error) = &state.error {
        wrap = wrap.child(
            div()
                .pt(px(8.))
                .text_size(px(12.))
                .text_color(rgb(0xf87171))
                .child(error.clone()),
        );
    }
    wrap
}
