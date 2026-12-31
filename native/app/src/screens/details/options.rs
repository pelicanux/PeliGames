//! GameTab::Options view: Proton selection, launch options, DLL overrides, Wine tools, desktop shortcuts, and launcher programs.

use super::{
    settings_state::{
        OptionsCategory, details_action_feedback, details_input_bar, details_mini_btn,
        details_panel_heading, details_path_picker_btn, details_row, details_segment_btn,
        details_segmented, details_switch, sync_tracked_input,
    },
    winetricks::ToolLaunch,
    *,
};
use crate::widgets::category_rail::{
    render_category_rail_container, render_category_row_content, render_underline,
};
use gpui::{prelude::*, *};
use peligames_desktop::details_settings::{
    ProfileKind, valid_dll_overrides, validate_executable_path, validate_prefix_path,
};

/// Parses a semicolon-separated `dll=mode` override list into trimmed non-empty entries.
fn parse_dll_entries(raw: &str) -> Vec<String> {
    raw.split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

impl Shell {
    pub(super) fn save_game_prefix(&mut self, value: String, cx: &mut Context<Self>) {
        let trimmed = value.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let resolved = match validate_prefix_path(&trimmed) {
            Ok(path) => path.to_string_lossy().into_owned(),
            Err(err) => {
                self.details_runtime.settings.error = Some(err);
                self.set_details_save_status(None, cx);
                cx.notify();
                return;
            }
        };
        let settings = &mut self.details_runtime.settings;
        settings.error = None;
        settings.draft_prefix = Some(resolved.clone());
        settings.syncing_inputs = true;
        sync_tracked_input(
            &settings.prefix_input,
            &mut settings.last_prefix_input_raw,
            &resolved,
            true,
            cx,
        );
        settings.syncing_inputs = false;
        self.auto_save_details_advanced(Some("Prefixo atualizado."), cx);
    }

    pub(super) fn save_game_executable(&mut self, value: String, cx: &mut Context<Self>) {
        let trimmed = value.trim().to_owned();
        if trimmed.is_empty() {
            return;
        }
        let resolved = match validate_executable_path(&trimmed) {
            Ok(path) => path.to_string_lossy().into_owned(),
            Err(err) => {
                self.details_runtime.settings.error = Some(err);
                self.set_details_save_status(None, cx);
                cx.notify();
                return;
            }
        };
        let settings = &mut self.details_runtime.settings;
        settings.error = None;
        settings.draft_executable = resolved.clone();
        settings.syncing_inputs = true;
        sync_tracked_input(
            &settings.executable_input,
            &mut settings.last_executable_input_raw,
            &resolved,
            true,
            cx,
        );
        settings.syncing_inputs = false;
        self.auto_save_details_advanced(Some("Executável atualizado."), cx);
    }

    fn pick_game_prefix(&mut self, cx: &mut Context<Self>) {
        let prompt = self.i18n.section("installedSettings", "choosePrefix");
        self.prompt_details_path(
            true,
            prompt,
            |s, value, cx| s.save_game_prefix(value, cx),
            cx,
        );
    }

    fn pick_game_executable(&mut self, cx: &mut Context<Self>) {
        let prompt = self.i18n.section("gameModes", "executable");
        self.prompt_details_path(
            false,
            prompt,
            |s, value, cx| s.save_game_executable(value, cx),
            cx,
        );
    }

    fn save_dll_overrides(&mut self, raw: String, enable: bool, cx: &mut Context<Self>) {
        let trimmed = raw.trim().to_string();
        if !trimmed.is_empty() && !valid_dll_overrides(&trimmed) {
            self.details_runtime.settings.error = Some(self.i18n.section(
                "ui-wine-dll-priorities",
                "use_the_format_dxgi_n_b_dinput8_n_b",
            ));
            cx.notify();
            return;
        }
        let mut next = self.details_runtime.settings.draft.clone();
        next.dll_overrides = trimmed.clone();
        next.options
            .insert("dll_overrides".into(), enable && !trimmed.is_empty());
        self.details_runtime.settings.error = None;
        self.details_runtime.settings.draft = next;
        self.details_runtime.settings.syncing_inputs = true;
        self.details_runtime.settings.last_dll_input_raw = trimmed.clone();
        if let Some(input) = &self.details_runtime.settings.dll_overrides_input {
            let content = trimmed;
            input.update(cx, |ti, cx| ti.set_content(content, cx));
        }
        self.details_runtime.settings.syncing_inputs = false;
        self.auto_save_details_advanced(Some("Prioridade de DLLs salva."), cx);
    }

    fn select_details_proton(
        &mut self,
        runner_path: String,
        game_name: String,
        executable: String,
        cx: &mut Context<Self>,
    ) {
        if self.details_runtime.settings.busy || self.details_runtime.selected.is_none() {
            return;
        }
        let metadata = self.details_runtime.metadata.as_ref();
        let current = metadata.and_then(|meta| meta.proton.as_ref());
        if current == Some(&runner_path) && metadata.is_none_or(|meta| meta.proton_label.is_none())
        {
            self.details_runtime.dismiss_dropdown();
            cx.notify();
            return;
        }
        let settings = &mut self.details_runtime.settings;
        let recent = &mut settings.recent_protons;
        recent.retain(|p| p != &runner_path && Some(p) != current);
        if let Some(current) = current {
            recent.insert(0, current.clone());
        }
        recent.truncate(2);
        settings.pending_proton = Some(runner_path.clone());
        let adv = self.details_runtime.settings.draft.clone();
        self.details_runtime.dismiss_dropdown();
        self.commit_details_entry(
            game_name,
            runner_path,
            executable,
            adv,
            Some("Versão do Proton atualizada."),
            cx,
        );
    }

    pub(super) fn render_proton_picker_popup(
        &self,
        query: &Entity<crate::widgets::input::TextInput>,
        max_h: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(game) = self.details_runtime.selected.as_ref() else {
            return div().into_any_element();
        };
        let scale = self.preferences.scale;
        let current_proton = self
            .details_runtime
            .metadata
            .as_ref()
            .and_then(|m| m.proton.clone())
            .unwrap_or_default();
        let current_executable = self
            .details_runtime
            .metadata
            .as_ref()
            .and_then(|m| m.executable.clone())
            .or_else(|| game.executable.clone())
            .unwrap_or_default();
        let needle = query.read(cx).content.trim().to_lowercase();
        let runners: Vec<_> = self
            .details_runtime
            .settings
            .runners
            .iter()
            .filter(|r| needle.is_empty() || r.name.to_lowercase().contains(&needle))
            .cloned()
            .collect();
        let game_name = game.info.name.clone();
        let blocked = self.details_runtime.settings.busy;

        let rows = runners
            .into_iter()
            .enumerate()
            .map(|(idx, runner)| {
                let active = runner.path == current_proton;
                let r_path = runner.path.clone();
                let g_name = game_name.clone();
                let exe = current_executable.clone();
                crate::widgets::selection::compact_option(
                    div()
                        .id(SharedString::from(format!("opts-proton-opt-{idx}")))
                        .debug_selector(move || format!("opts-proton-opt-{idx}"))
                        .cursor_pointer()
                        .flex(),
                    runner.display_name(),
                    active,
                    scale,
                    cx,
                )
                .when(!blocked, |d| {
                    d.on_click(cx.listener(move |shell, _, _, cx| {
                        shell.select_details_proton(
                            r_path.clone(),
                            g_name.clone(),
                            exe.clone(),
                            cx,
                        );
                    }))
                })
            })
            .map(IntoElement::into_any_element)
            .collect::<Vec<_>>();
        let manage = button(
            cx,
            "opts-proton-manage",
            self.i18n
                .section("ui-modern-game-options", "manage_versions"),
        )
        .debug_selector(|| "opts-proton-manage".into())
        .w_full()
        .justify_start()
        .on_click(cx.listener(|shell, _, w, cx| {
            shell.details_runtime.dismiss_dropdown();
            shell.close_game_details(w, cx);
            shell.activate_navigation(
                crate::navigation::NavDestination::Settings(SettingsPage::Protons),
                cx,
            );
        }))
        .into_any_element();
        crate::widgets::proton_picker::content(
            query.clone(),
            rows,
            manage,
            self.i18n
                .section("ui-modern-game-options", "no_proton_versions_installed"),
            max_h,
            scale,
            cx,
        )
        .into_any_element()
    }

    pub(super) fn game_options_workspace(
        &mut self,
        surface_width: f32,
        forced_category: Option<OptionsCategory>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.details_runtime.settings.ensure_inputs(cx);
        let Some(game) = self.details_runtime.selected.clone() else {
            return div().into_any_element();
        };
        let narrow = surface_width <= 640.;
        let navigation_width = if narrow {
            (surface_width * 0.29).max(120.)
        } else {
            (surface_width * 0.24).clamp(185., 225.)
        };
        let padding = if narrow { 12. } else { 24. };
        let content_width = (surface_width - navigation_width - 2. * padding).max(200.);
        let active_category =
            forced_category.unwrap_or(self.details_runtime.settings.options_category);

        let navigation = self.render_options_sidebar(
            active_category,
            navigation_width,
            narrow,
            window,
            cx,
        );
        let pane = match active_category {
            OptionsCategory::Execution => self
                .render_options_execution(content_width, &game, cx)
                .into_any_element(),
            OptionsCategory::Game => self.render_options_game(&game, cx).into_any_element(),
            OptionsCategory::Maintenance => {
                self.render_options_maintenance(&game, cx).into_any_element()
            }
            OptionsCategory::Overlay => self.game_overlay_panel(cx),
            OptionsCategory::Advanced => self.game_advanced_panel(content_width, cx),
        };
        let content = div()
            .id("options-content")
            .debug_selector(|| "options-content".into())
            .flex_1()
            .min_w_0()
            .px(px(padding))
            .pt(px(16.))
            .pb(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(pane);

        div()
            .id("details-options-workspace")
            .debug_selector(|| "details-options-workspace".into())
            .w_full()
            .min_w_0()
            .flex_1()
            .flex()
            .flex_row()
            .child(navigation)
            .child(content)
            .into_any_element()
    }

    fn options_category_label(&self, category: OptionsCategory) -> String {
        match category {
            OptionsCategory::Execution => self.i18n.section("ui-modern-game-options", "execution"),
            OptionsCategory::Game => {
                if self.preferences.language.starts_with("pt") {
                    "Jogo".into()
                } else {
                    "Game".into()
                }
            }
            OptionsCategory::Maintenance => {
                self.i18n.section("ui-modern-game-options", "maintenance")
            }
            OptionsCategory::Overlay => "Overlay PeliGames".into(),
            OptionsCategory::Advanced => self.i18n.section("installedSettings", "advancedTitle"),
        }
    }

    fn options_section_header(&self, title: String, cx: &mut Context<Self>) -> Div {
        let s = &self.details_runtime.settings;
        let scale = self.preferences.scale;
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(details_panel_heading(cx, title, s, scale).mb(px(0.))),
            )
            .child(self.feature_report_button(cx))
    }

    fn render_options_sidebar(
        &mut self,
        active_category: OptionsCategory,
        navigation_width: f32,
        narrow: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let now = self.animation_epoch.elapsed().as_secs_f64();
        let reduce_motion = self.preferences.reduce_motion;
        let snap_select =
            reduce_motion || !self.details_runtime.settings.options_nav_initialized;
        let mut navigation = render_category_rail_container(navigation_width, narrow, p)
            .id("options-sidebar")
            .debug_selector(|| "options-sidebar".into());

        for category in OptionsCategory::available() {
            let active = active_category == category;
            let id = category.id();
            let is_hovered =
                self.details_runtime.settings.options_hovered_category == Some(category);
            let (hover_t, select_t) = {
                let mut motion = self
                    .details_runtime
                    .settings
                    .options_nav_motion
                    .borrow_mut();
                (
                    motion.sample_color(&format!("hover:{id}"), is_hovered, now, reduce_motion, 0.24),
                    motion.sample_color(&format!("select:{id}"), active, now, snap_select, 0.26),
                )
            };
            let label = self.options_category_label(category);
            navigation = navigation.child(
                div()
                    .id(SharedString::from(format!("options-category-{id}")))
                    .debug_selector(move || format!("options-category-{id}"))
                    .w_full()
                    .flex()
                    .flex_col()
                    .cursor_pointer()
                    .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                        let settings = &mut s.details_runtime.settings;
                        if *over {
                            if settings.options_hovered_category != Some(category) {
                                settings.options_hovered_category = Some(category);
                                cx.notify();
                            }
                        } else if settings.options_hovered_category == Some(category) {
                            settings.options_hovered_category = None;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.details_runtime.settings.options_category = category;
                        s.details_runtime.settings.overlay = Default::default();
                        s.details_runtime.settings.group = None;
                        s.set_details_save_status(None, cx);
                        s.details_runtime.dismiss_dropdown();
                        s.details_runtime
                            .scrollbar
                            .scroll
                            .set_offset(point(px(0.), px(0.)));
                        if s.tab == GameTab::Advanced {
                            s.tab = GameTab::Options;
                        }
                        s.save_detail_workspace(cx);
                        cx.notify();
                    }))
                    .child(render_category_row_content(
                        category.icon(),
                        label,
                        p,
                        true,
                        active,
                        narrow,
                        hover_t,
                        select_t,
                    ))
                    .child(render_underline(
                        format!("options-category-line-{id}"),
                        p,
                        true,
                        hover_t,
                        select_t,
                    )),
            );
        }

        self.details_runtime.settings.options_nav_initialized = true;
        if !reduce_motion
            && self
                .details_runtime
                .settings
                .options_nav_motion
                .borrow()
                .moving(now)
        {
            window.request_animation_frame();
        }
        navigation
    }

    fn render_options_execution(
        &self,
        content_width: f32,
        game: &LibraryGame,
        cx: &mut Context<Self>,
    ) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let s = &self.details_runtime.settings;
        let draft = &s.draft;
        let blocked = s.busy;
        let external = game.external_id.is_some();
        let native = game.platform.as_deref() == Some("native");
        let runner_disabled = native || peligames_desktop::keeps_runner(&game.info.launcher);
        let metadata = self.details_runtime.metadata.as_ref();
        let saved_proton = metadata.and_then(|meta| meta.proton.as_deref());
        let current_proton = s
            .pending_proton
            .as_deref()
            .or(saved_proton)
            .unwrap_or_default();
        let current_executable = self
            .details_runtime
            .metadata
            .as_ref()
            .and_then(|m| m.executable.clone())
            .or_else(|| game.executable.clone())
            .unwrap_or_default();
        let steam_client_on = draft.on("steam_client");

        let mut quick_runners = Vec::with_capacity(2);
        for path in std::iter::once(current_proton)
            .chain(s.recent_protons.iter().map(String::as_str))
            .chain(s.runners.iter().map(|runner| runner.path.as_str()))
        {
            if let Some(index) = s.runners.iter().position(|runner| runner.path == path)
                && !quick_runners.contains(&index)
            {
                quick_runners.push(index);
                if quick_runners.len() == 2 {
                    break;
                }
            }
        }
        quick_runners.sort_unstable();
        let proton_bar_limit = (content_width - 130.).max(160.);
        let proton_anchor = self.details_runtime.anchor_cell("details-proton-segments");
        let proton_focus = self.detail_control("opts-proton-other", cx);
        let proton_source_label =
            metadata
                .and_then(|meta| meta.proton_label.as_ref())
                .filter(|label| {
                    !quick_runners
                        .iter()
                        .any(|index| &s.runners[*index].name == *label)
                });
        let launch_input = s.launch_options_input.clone().unwrap();
        let launch_for_clear = launch_input.clone();
        let has_launch_text = !launch_input.read(cx).content.trim().is_empty();
        let dll_input = s.dll_overrides_input.clone().unwrap();
        let dll_entries = parse_dll_entries(&draft.dll_overrides);
        let bar_width = (content_width * 0.52).clamp(220., 410.);
        let launch_clear = has_launch_text.then(|| {
            details_mini_btn(cx, "opts-reset-launch", "×", false, false)
                .px(px(8.))
                .debug_selector(|| "opts-reset-launch".into())
                .on_click(cx.listener(move |_, _, _, cx| {
                    launch_for_clear.update(cx, |i, cx| i.clear(cx));
                    cx.notify();
                }))
                .into_any_element()
        });
        let launch_bar = details_input_bar(
            cx,
            "opts-launch-input-bar",
            launch_input,
            true,
            false,
            launch_clear,
        )
        .w(px(bar_width))
        .rounded(px(10.))
        .flex_shrink_0();
        let dll_bar = details_input_bar(cx, "opts-dll-input-bar", dll_input, true, false, None)
            .w(px(bar_width))
            .rounded(px(10.))
            .flex_shrink_0();

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(self.options_section_header(
                self.i18n.section("ui-modern-game-options", "execution"),
                cx,
            ))
            .children((!runner_disabled).then(|| {
                details_row(cx, true)
                    .child(
                        div()
                            .id("details-proton-label")
                            .debug_selector(|| "details-proton-label".into())
                            .min_w(px(88. * scale))
                            .flex_shrink_0()
                            .text_size(px(14. * scale))
                            .child(self.i18n.section("ui-modern-game-options", "proton_version"))
                            .children(proton_source_label.map(|label| div()
                                .text_size(px(12. * scale)).text_color(rgb(colors.muted)).child(label.clone()))),
                    )
                    .child(
                        details_segmented(cx)
                            .id("details-proton-segments")
                            .debug_selector(|| "details-proton-segments".into())
                            .relative()
                            .min_w(px((280. * scale).min(proton_bar_limit)))
                            .max_w(px(proton_bar_limit))
                            .child(crate::widgets::selection::anchor_tracker(proton_anchor.clone()))
                            .children(quick_runners.into_iter().enumerate().map(|(idx, runner)| {
                                let runner = &s.runners[runner];
                                let active = runner.path == current_proton;
                                let runner_path = runner.path.clone();
                                let game_name = game.info.name.clone();
                                let exe = current_executable.clone();
                                details_segment_btn(
                                    cx,
                                    SharedString::from(format!("opts-proton-{idx}")),
                                    runner.display_name(),
                                    active,
                                    runner_disabled,
                                )
                                .debug_selector(move || format!("opts-proton-{idx}"))
                                .when(!runner_disabled && !blocked, |p| {
                                    p.on_click(cx.listener(move |shell, _, _, cx| {
                                        shell.select_details_proton(
                                            runner_path.clone(),
                                            game_name.clone(),
                                            exe.clone(),
                                            cx,
                                        );
                                    }))
                                })
                            }))
                            .child(
                                details_segment_btn(
                                    cx,
                                    "opts-proton-other",
                                    self.i18n.section("ui-modern-game-options", "other"),
                                    false,
                                    runner_disabled,
                                )
                                .debug_selector(|| "opts-proton-other".into())
                                .flex_shrink_0()
                                .track_focus(&proton_focus)
                                .when(!runner_disabled && !blocked, |b| {
                                    let anchor_cell = proton_anchor.clone();
                                    let return_focus = proton_focus.clone();
                                    b.on_click(cx.listener(move |shell, _, _, cx| {
                                        if matches!(
                                            shell.details_runtime.dropdown,
                                            Some(DetailsDropdown {
                                                kind: DetailsDropdownKind::ProtonPicker { .. },
                                                ..
                                            })
                                        ) {
                                            shell.details_runtime.dismiss_dropdown();
                                        } else {
                                            let query = cx.new(|cx| {
                                                crate::widgets::proton_picker::query(
                                                    shell.i18n.section(
                                                        "ui-modern-game-options",
                                                        "search_proton_versions",
                                                    ),
                                                    shell.preferences.scale,
                                                    cx,
                                                )
                                            });
                                            shell.details_runtime.proton_query_subscription =
                                                Some(cx.observe(&query, |_, _, cx| cx.notify()));
                                            shell.details_runtime.dropdown = Some(DetailsDropdown {
                                                key: "details-proton-segments".into(),
                                                bounds: anchor_cell.get(),
                                                return_focus: return_focus.clone(),
                                                scroll_snapshot: shell
                                                    .details_runtime
                                                    .scrollbar
                                                    .scroll
                                                    .offset(),
                                                kind: DetailsDropdownKind::ProtonPicker { query },
                                            });
                                        }
                                        cx.notify();
                                    }))
                                }),
                            ),
                    )
            }))
            .children(runner_disabled.then(|| {
                details_row(cx, true)
                    .child(
                        div()
                            .flex_1()
                            .child(self.i18n.section("ui-modern-game-options", "proton_version")),
                    )
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child(self.i18n.section(
                                "ui-modern-game-options",
                                if native {
                                    "native_linux_game_proton_is_not_used"
                                } else {
                                    "managed_externally"
                                },
                            )),
                    )
            }))
            .children((!external && !native).then(|| {
                details_row(cx, true)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(14. * scale)).child(
                                self.i18n.section(
                                    "ui-modern-game-options",
                                    "steam_client_communication",
                                ),
                            ))
                            .child(
                                div()
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(self.i18n.section(
                                        "ui-modern-game-options",
                                        "requires_steam_to_be_running_and_a_compatible_proton_does_not_add_the_game_to_steam",
                                    )),
                            ),
                    )
                    .child(
                        details_switch(cx, "opts-steam-client-switch", steam_client_on, blocked)
                            .debug_selector(|| "opts-steam-client-switch".into())
                            .when(!blocked, |sw| {
                                sw.on_click(cx.listener(|shell, _, _, cx| {
                                    let mut next = shell.details_runtime.settings.draft.clone();
                                    let toggled = !next.on("steam_client");
                                    next.options.insert("steam_client".into(), toggled);
                                    shell.commit_details_advanced(
                                        next,
                                        Some("Comunicação com a Steam atualizada."),
                                        cx,
                                    );
                                }))
                            }),
                    )
            }))
            .child(
                details_row(cx, true)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(div().text_size(px(14. * scale)).child(
                                self.i18n.section(
                                    "ui-installed-launch-options",
                                    "launch_options",
                                ),
                            ))
                            .child(
                                div()
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(colors.muted))
                                    .child(self.i18n.section(
                                        "ui-installed-launch-options",
                                        "arguments_and_variables_for_this_game",
                                    )),
                            ),
                    )
                    .child(launch_bar),
            )
            .child(
                div()
                    .w_full()
                    .py(px(10.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .w_full()
                            .min_h(px(38.))
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(14.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(div().text_size(px(14. * scale)).child(
                                        self.i18n.section(
                                            "ui-wine-dll-priorities",
                                            "wine_dll_priority",
                                        ),
                                    ))
                                    .child(
                                        div()
                                            .text_size(px(12. * scale))
                                            .text_color(rgb(colors.muted))
                                            .child(self.i18n.section(
                                                "ui-wine-dll-priorities",
                                                "use_the_format_dxgi_n_b_dinput8_n_b",
                                            )),
                                    ),
                            )
                            .child(dll_bar),
                    )
                    .when(!dll_entries.is_empty(), |d| {
                        let entries_for_remove = dll_entries.clone();
                        d.child(div().flex().flex_wrap().gap(px(6.)).children(
                            dll_entries.into_iter().enumerate().map(|(idx, entry)| {
                                let remaining: String = entries_for_remove
                                    .iter()
                                    .enumerate()
                                    .filter(|(i, _)| *i != idx)
                                    .map(|(_, e)| e.as_str())
                                    .collect::<Vec<_>>()
                                    .join(";");
                                div()
                                    .id(SharedString::from(format!("opts-dll-pill-{idx}")))
                                    .debug_selector(move || format!("opts-dll-pill-{idx}"))
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded_full()
                                    .border_1()
                                    .border_color(colors.line)
                                    .bg(colors.card2)
                                    .flex()
                                    .items_center()
                                    .gap(px(6.))
                                    .text_size(px(12. * scale))
                                    .child(entry)
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("opts-dll-rm-{idx}")))
                                            .debug_selector(move || format!("opts-dll-rm-{idx}"))
                                            .cursor_pointer()
                                            .text_color(rgb(colors.muted))
                                            .hover(|d| d.text_color(rgb(0xf87171)))
                                            .child("×")
                                            .when(!blocked, |d| {
                                                d.on_click(cx.listener(move |shell, _, _, cx| {
                                                    let keep_on = !remaining.is_empty();
                                                    shell.save_dll_overrides(
                                                        remaining.clone(),
                                                        keep_on,
                                                        cx,
                                                    );
                                                }))
                                            }),
                                    )
                            }),
                        ))
                        .child(
                            div().flex().child(
                                details_mini_btn(
                                    cx,
                                    "opts-dll-reset",
                                    self.i18n.section("ui-wine-dll-priorities", "reset"),
                                    false,
                                    blocked,
                                )
                                .debug_selector(|| "opts-dll-reset".into())
                                .when(!blocked, |b| {
                                    b.on_click(cx.listener(|shell, _, _, cx| {
                                        shell.save_dll_overrides(String::new(), false, cx);
                                    }))
                                }),
                            ),
                        )
                    }),
            )
            .child(self.pelirun_card(cx))
            .child(details_action_feedback(s, scale))
    }

    fn render_options_game(&self, game: &LibraryGame, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let s = &self.details_runtime.settings;
        let blocked = s.busy;
        let external = game.external_id.is_some();
        let installation_blocked = blocked || external;
        let reserved = self
            .details_runtime
            .metadata
            .as_ref()
            .is_some_and(|m| m.copy.reserved());
        let can_uninstall = !blocked && !reserved;
        let name_input = s.name_input.clone().unwrap();
        let prefix_input = s.prefix_input.clone().unwrap();
        let executable_input = s.executable_input.clone().unwrap();

        let field_block = |label: String, bar: AnyElement, hint: Option<String>| {
            div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(12. * scale))
                        .text_color(rgb(colors.muted))
                        .child(label),
                )
                .child(bar)
                .children(hint.map(|text| {
                    div()
                        .text_size(px(12. * scale))
                        .line_height(relative(1.45))
                        .text_color(rgb(colors.text))
                        .opacity(0.9)
                        .child(text)
                }))
        };

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(self.options_section_header(self.options_category_label(OptionsCategory::Game), cx))
            .children((!external).then(|| {
                let prefix_picker =
                    details_path_picker_btn(cx, "opts-choose-prefix", installation_blocked)
                        .when(!installation_blocked, |b| {
                            b.on_click(cx.listener(|shell, _, _, cx| {
                                cx.stop_propagation();
                                shell.pick_game_prefix(cx);
                            }))
                        })
                        .into_any_element();
                let exe_picker =
                    details_path_picker_btn(cx, "opts-browse-exe", installation_blocked)
                        .when(!installation_blocked, |b| {
                            b.on_click(cx.listener(|shell, _, _, cx| {
                                cx.stop_propagation();
                                shell.pick_game_executable(cx);
                            }))
                        })
                        .into_any_element();

                let prefix_bar = div()
                    .w_full()
                    .min_w_0()
                    .on_key_down({
                        let input = prefix_input.clone();
                        cx.listener(move |shell, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.key == "enter" && !shell.details_runtime.settings.busy {
                                let value = input.read(cx).content.to_string();
                                shell.save_game_prefix(value, cx);
                                cx.stop_propagation();
                            }
                        })
                    })
                    .child(details_input_bar(
                        cx,
                        "opts-prefix-input-bar",
                        prefix_input,
                        false,
                        external,
                        Some(prefix_picker),
                    ))
                    .into_any_element();

                let executable_bar = div()
                    .w_full()
                    .min_w_0()
                    .on_key_down({
                        let input = executable_input.clone();
                        cx.listener(move |shell, e: &KeyDownEvent, _, cx| {
                            if e.keystroke.key == "enter" && !shell.details_runtime.settings.busy {
                                let value = input.read(cx).content.to_string();
                                shell.save_game_executable(value, cx);
                                cx.stop_propagation();
                            }
                        })
                    })
                    .child(details_input_bar(
                        cx,
                        "opts-executable-input-bar",
                        executable_input,
                        false,
                        external,
                        Some(exe_picker),
                    ))
                    .into_any_element();

                let choose_detected = details_mini_btn(
                    cx,
                    "opts-choose-exe",
                    self.i18n.section("gameInfo", "changeExecutable"),
                    false,
                    installation_blocked,
                )
                .h(px(38.))
                .debug_selector(|| "opts-choose-exe".into())
                .when(!blocked, |b| {
                    b.on_click(cx.listener(|shell, _, window, cx| {
                        if let Some(g) = shell.details_runtime.selected.clone() {
                            shell.open_executable_choice_modal(&g, window, cx);
                        }
                    }))
                });

                div()
                    .w_full()
                    .py(px(10.))
                    .border_b_1()
                    .border_color(colors.line)
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .text_size(px(14. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.i18n.section("installedSettings", "title")),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_start()
                            .gap(px(14.))
                            .child(div().flex_1().min_w_0().child(field_block(
                                self.i18n.section("gameModes", "gameName"),
                                details_input_bar(cx, "opts-name-input-bar", name_input, false, external, None)
                                    .into_any_element(),
                                None,
                            )))
                            .child(self.desktop_shortcut_field(blocked, cx)),
                    )
                    .child(field_block(
                        self.i18n.section("gameInfo", "prefixDirectory"),
                        prefix_bar,
                        Some(self.i18n.section(
                            "ui-installed-game-panels",
                            "select_an_existing_prefix_or_enter_a_new_or_empty_folder_the_prefix_is_created_with_the_",
                        )),
                    ))
                    .child(field_block(
                        self.i18n.section("gameModes", "executable"),
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(div().flex_1().min_w_0().child(executable_bar))
                            .child(choose_detected)
                            .into_any_element(),
                        None,
                    ))
            }))
            .children(external.then(|| self.external_game_fields(game, blocked, cx)))
            .child(
                details_row(cx, true)
                    .child(
                        div().text_size(px(14. * scale)).child(
                            self.i18n
                                .section("ui-modern-game-options", "uninstall_game"),
                        ),
                    )
                    .child(
                        details_mini_btn(
                            cx,
                            "opts-uninstall",
                            self.i18n.section("ui-modern-game-options", "uninstall"),
                            true,
                            !can_uninstall,
                        )
                        .debug_selector(|| "opts-uninstall".into())
                        .when(can_uninstall, |b| {
                            b.on_click(cx.listener(|shell, _, window, cx| {
                                if let Some(g) = shell.details_runtime.selected.clone() {
                                    shell.request_game_uninstall(&g, window, cx);
                                }
                            }))
                        }),
                    ),
            )
            .child(self.render_prefix_programs_section(game, cx))
            .child(details_action_feedback(s, scale))
    }

    /// The desktop shortcut is named after the game, so it is offered beside the name field.
    pub(super) fn desktop_shortcut_field(&self, blocked: bool, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(12. * scale))
                    .text_color(rgb(colors.muted))
                    .child(self.i18n.section("ui-modern-game-options", "desktop_shortcut")),
            )
            .child(
                div()
                    .w_full()
                    .h(px(38.))
                    .pl(px(12.))
                    .pr(px(3.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.card2)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(13. * scale))
                            .text_color(rgb(colors.muted))
                            .child(
                                self.i18n
                                    .section("ui-modern-game-options", "desktop_shortcut_uses_name"),
                            ),
                    )
                    .child(self.desktop_shortcut_button(blocked, cx)),
            )
    }

    fn desktop_shortcut_button(&self, blocked: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        details_mini_btn(
            cx,
            "opts-desktop-shortcut",
            self.i18n.section("ui-modern-game-options", "create"),
            false,
            blocked,
        )
        .debug_selector(|| "opts-desktop-shortcut".into())
        .when(!blocked, |b| {
            b.on_click(cx.listener(|shell, _, _, cx| {
                shell.create_details_desktop_shortcut(cx);
            }))
        })
    }

    fn render_prefix_programs_section(&self, game: &LibraryGame, cx: &mut Context<Self>) -> Stateful<Div> {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let s = &self.details_runtime.settings;
        let blocked = s.busy;
        let external = game.external_id.is_some();
        let native = game.platform.as_deref() == Some("native");
        let has_prefix = s
            .draft_prefix
            .as_deref()
            .is_some_and(|p| !p.trim().is_empty())
            || self
                .details_runtime
                .metadata
                .as_ref()
                .and_then(|m| m.prefix.as_deref())
                .is_some_and(|p| !p.trim().is_empty())
            || game.prefix.as_deref().is_some_and(|p| !p.trim().is_empty());
        let programs_blocked = blocked || native || !has_prefix;
        let toggle_disabled = programs_blocked || external;
        let programs_open = s.programs_panel_open && !external;
        let picker_open = s.program_picker_open;
        let programs_loading = programs_open && s.programs_loading;
        let action_icon = |name, loading| {
            if loading {
                crate::widgets::icons::loading_ring(cx, px(15.), self.preferences.reduce_motion)
            } else {
                icon(cx, name).size(px(15.)).into_any_element()
            }
        };

        let run_icon = action_icon("details-play", picker_open);
        let programs_icon = action_icon("menu-gamepad", programs_loading);
        let mut sec = div()
            .id("opts-prefix-actions")
            .debug_selector(|| "opts-prefix-actions".into())
            .w_full()
            .pt(px(14.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .text_size(px(14. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.i18n.section("installedSettings", "runTitle")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        details_mini_btn(
                            cx,
                            "opts-run-prefix-program",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(run_icon)
                                .child(self.i18n.section("installedSettings", "runProgram")),
                            false,
                            programs_blocked,
                        )
                        .debug_selector(|| "opts-run-prefix-program".into())
                        .h(px(34.))
                        .when(!programs_blocked && !picker_open, |b| {
                            b.on_click(cx.listener(|shell, _, _, cx| {
                                shell.pick_and_run_prefix_program(cx);
                            }))
                        }),
                    )
                    .child(
                        details_mini_btn(
                            cx,
                            "opts-toggle-prefix-programs",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(programs_icon)
                                .child(self.i18n.section("installedSettings", "programsButton")),
                            false,
                            toggle_disabled,
                        )
                        .debug_selector(|| "opts-toggle-prefix-programs".into())
                        .h(px(34.))
                        .when(programs_open, |b| {
                            b.border_color(Hsla::from(rgb(colors.accent)).opacity(0.6))
                        })
                        .when(!toggle_disabled, |b| {
                            b.on_click(cx.listener(|shell, _, _, cx| {
                                shell.toggle_details_programs_panel(cx);
                            }))
                        }),
                    ),
            );

        if programs_open {
            let mut panel = div()
                .id("opts-prefix-programs-panel")
                .debug_selector(|| "opts-prefix-programs-panel".into())
                .w_full()
                .p(px(14.))
                .rounded(px(14.))
                .border_1()
                .border_color(colors.line)
                .bg(colors.card)
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(icon(cx, "menu-gamepad").size(px(16.)))
                        .child(
                            div()
                                .text_size(px(14. * scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.i18n.section("installedSettings", "programsTitle")),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12. * scale))
                        .line_height(relative(1.45))
                        .text_color(rgb(colors.muted))
                        .child(self.i18n.section("installedSettings", "programsHint")),
                );

            if let Some(profile_opts) = s.profile_options {
                let path = game.id().to_string();
                let profile_btn = |id: &'static str, label: String, kind: Option<ProfileKind>, enabled: bool| {
                    details_segment_btn(cx, id, label, profile_opts.kind == kind, !enabled)
                        .when(enabled, |p| {
                            let p_path = path.clone();
                            p.on_click(cx.listener(move |shell, _, _, cx| {
                                let host = shell.services.clone();
                                let p_path = p_path.clone();
                                cx.spawn(async move |this, cx| {
                                    let next = cx
                                        .background_executor()
                                        .spawn(async move { host.set_profile_kind(&p_path, kind) })
                                        .await;
                                    let _ = this.update(cx, |s, cx| {
                                        if let Ok(opts) = next {
                                            s.details_runtime.settings.profile_options = Some(opts);
                                            cx.notify();
                                        }
                                    });
                                })
                                .detach();
                            }))
                        })
                };
                panel = panel.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(12. * scale))
                                .text_color(rgb(colors.muted))
                                .child(self.i18n.section("installedSettings", "profileKind")),
                        )
                        .child(
                            details_segmented(cx)
                                .child(profile_btn(
                                    "opts-profile-shared",
                                    self.i18n.section("installedSettings", "profileShared"),
                                    None,
                                    true,
                                ))
                                .child(profile_btn(
                                    "opts-profile-overlay",
                                    "Overlay".into(),
                                    Some(ProfileKind::Overlay),
                                    profile_opts.overlay,
                                ))
                                .child(profile_btn(
                                    "opts-profile-reflink",
                                    "Reflink".into(),
                                    Some(ProfileKind::Reflink),
                                    profile_opts.reflink,
                                )),
                        ),
                ).child(
                    div()
                        .text_size(px(12. * scale))
                        .line_height(relative(1.45))
                        .text_color(rgb(colors.muted))
                        .child(self.i18n.section("installedSettings", match profile_opts.kind {
                            None => "profileSharedHint",
                            Some(ProfileKind::Overlay) => "profileOverlayHint",
                            Some(ProfileKind::Reflink) => "profileReflinkHint",
                        })),
                );
            }

            if s.shortcuts.is_empty() {
                panel = panel.child(
                    div()
                        .text_size(px(12. * scale))
                        .line_height(relative(1.45))
                        .text_color(rgb(colors.muted))
                        .child(self.i18n.section("installedSettings", "programsEmpty")),
                );
            } else {
                for (idx, sc) in s.shortcuts.iter().enumerate() {
                    let sc_id = sc.id.clone();
                    let sc_name = sc.name.clone();
                    let in_lib = sc.in_library;
                    let parent_path = game.id().to_string();
                    panel = panel.child(
                        div()
                            .p(px(10.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(colors.line)
                            .bg(colors.card2)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .text_size(px(13. * scale))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(sc_name),
                                    )
                                    .children(sc.executable.clone().or_else(|| sc.url.clone()).map(
                                        |target| {
                                            div()
                                                .text_size(px(11. * scale))
                                                .text_color(rgb(colors.muted))
                                                .child(target)
                                        },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.))
                                    .child(
                                        details_mini_btn(
                                            cx,
                                            SharedString::from(format!("sc-play-{idx}")),
                                            self.i18n.section("installedSettings", "programsOpen"),
                                            false,
                                            programs_blocked,
                                        )
                                        .debug_selector(move || format!("sc-play-{idx}"))
                                        .when(!programs_blocked, |b| {
                                            let sc_id = sc_id.clone();
                                            let parent_path = parent_path.clone();
                                            b.on_click(cx.listener(move |shell, _, _, cx| {
                                                let host = shell.services.clone();
                                                let home = shell.isolated_home.clone();
                                                let parent_path = parent_path.clone();
                                                let sc_id = sc_id.clone();
                                                cx.spawn(async move |this, cx| {
                                                    let res = cx
                                                        .background_executor()
                                                        .spawn(async move {
                                                            host.launch_shortcut(
                                                                &home,
                                                                &parent_path,
                                                                &sc_id,
                                                            )
                                                        })
                                                        .await;
                                                    let _ = this.update(cx, |s, cx| {
                                                        match res {
                                                            Ok(maybe_status) => {
                                                                s.details_runtime.settings.error =
                                                                    None;
                                                                if let Some(status) = maybe_status {
                                                                    s.upsert_execution_status(
                                                                        status,
                                                                    );
                                                                    s.ensure_execution_poller(cx);
                                                                }
                                                            }
                                                            Err(err) => {
                                                                s.details_runtime.settings.error =
                                                                    Some(err);
                                                            }
                                                        }
                                                        cx.notify();
                                                    });
                                                })
                                                .detach();
                                            }))
                                        }),
                                    )
                                    .child(
                                        details_mini_btn(
                                            cx,
                                            SharedString::from(format!("sc-lib-{idx}")),
                                            self.i18n.section("installedSettings", if in_lib { "programsRemove" } else { "programsAdd" }),
                                            false,
                                            blocked,
                                        )
                                        .debug_selector(move || format!("sc-lib-{idx}"))
                                        .when(!blocked, |b| {
                                            b.on_click(cx.listener(move |shell, _, _, cx| {
                                                let host = shell.services.clone();
                                                let parent_path = parent_path.clone();
                                                let sc_id = sc_id.clone();
                                                cx.spawn(async move |this, cx| {
                                                    let res = cx
                                                        .background_executor()
                                                        .spawn(async move {
                                                            if in_lib {
                                                                host.remove_shortcut_from_library(
                                                                    &parent_path,
                                                                    &sc_id,
                                                                )?;
                                                            } else {
                                                                let _ = host
                                                                    .add_shortcut_to_library(
                                                                        &parent_path,
                                                                        &sc_id,
                                                                    )?;
                                                            }
                                                            let shortcuts = host
                                                                .launcher_shortcuts(&parent_path)?;
                                                            let games = host.library()?;
                                                            Ok::<_, String>((shortcuts, games))
                                                        })
                                                        .await;
                                                    let _ = this.update(cx, |s, cx| {
                                                        match res {
                                                            Ok((shortcuts, games)) => {
                                                                s.details_runtime
                                                                    .settings
                                                                    .shortcuts = shortcuts;
                                                                s.set_library_games(games);
                                                            }
                                                            Err(err) => {
                                                                s.details_runtime.settings.error =
                                                                    Some(err)
                                                            }
                                                        }
                                                        cx.notify();
                                                    });
                                                })
                                                .detach();
                                            }))
                                        }),
                                    ),
                            ),
                    );
                }
            }
            sec = sec.child(panel);
        }

        sec
    }

    fn render_options_maintenance(&self, game: &LibraryGame, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let s = &self.details_runtime.settings;
        let blocked = s.busy;
        let native = game.platform.as_deref() == Some("native");
        let metadata = self.details_runtime.metadata.as_ref();
        let current_proton = metadata.and_then(|m| m.proton.as_deref()).unwrap_or_default();
        let has_prefix = metadata
            .and_then(|m| m.prefix.as_deref())
            .is_some_and(|prefix| !prefix.trim().is_empty());

        let header = div().w_full().flex().items_center().justify_between().gap(px(10.))
            .child(div().text_size(px(15. * scale)).font_weight(FontWeight::SEMIBOLD)
                .child(self.i18n.section("ui-modern-game-options", "maintenance")))
            .child(self.feature_report_button(cx));
        let launching = match self.details_runtime.wine_tool_launch {
            Some(ToolLaunch::Opening(action)) => Some(action),
            _ => None,
        };
        let accent = Hsla::from(rgb(colors.accent));
        let wine_tool_btn = |action: &'static str, icon_name: &'static str, label: String| {
            let disabled =
                current_proton.trim().is_empty() || blocked || native || !has_prefix;
            let opening = launching == Some(action);
            let glyph = if opening {
                crate::widgets::icons::loading_ring(cx, px(15.), self.preferences.reduce_motion)
            } else {
                icon(cx, icon_name).size(px(15.)).into_any_element()
            };
            details_mini_btn(
                cx,
                SharedString::from(format!("opts-tool-{action}")),
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(glyph)
                    .child(label),
                false,
                disabled && !opening,
            )
            .debug_selector(move || format!("opts-tool-{action}"))
            .flex_1()
            .h(px(36.))
            .when(opening, |b| {
                b.text_color(accent).border_color(accent.opacity(0.5)).bg(accent.opacity(0.12))
            })
            .when(!disabled && launching.is_none(), |b| {
                b.on_click(cx.listener(move |shell, _, window, cx| {
                    if action == "winetricks-gui" {
                        shell.open_winetricks(window, cx);
                    } else {
                        shell.run_details_wine_tool(action, cx);
                    }
                }))
            })
        };

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .pb(px(14.))
                    .border_b_1()
                    .border_color(colors.line)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .mb(px(4.))
                            .text_size(px(14. * scale))
                            .child(self.i18n.section("ui-modern-game-options", "wine_tools")),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(wine_tool_btn("winecfg", "menu-settings", "Winecfg".into()))
                            .child(wine_tool_btn(
                                "winetricks-gui",
                                "menu-cube",
                                "Winetricks".into(),
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(wine_tool_btn("regedit", "menu-document", "Regedit".into()))
                            .child(wine_tool_btn(
                                "explorer",
                                "folder",
                                self.i18n.section("ui-modern-game-options", "file_explorer"),
                            )),
                    )
                    .when(current_proton.trim().is_empty(), |d| {
                        d.child(
                            div()
                                .mt(px(2.))
                                .text_size(px(12. * scale))
                                .text_color(rgb(colors.muted))
                                .child(self.i18n.section(
                                    "ui-modern-game-options",
                                    "select_a_proton_version_to_use_these_tools",
                                )),
                        )
                    }),
            )
            .child(self.render_prefix_programs_section(game, cx))
            .child(details_action_feedback(s, scale))
            .when_some(self.details_runtime.wine_tool_launch.as_ref(), |d, launch| {
                match launch {
                    ToolLaunch::Opening(_) => d,
                    ToolLaunch::Failed(error) => d.child(
                        div().pt(px(8.)).text_size(px(12. * scale))
                            .text_color(rgb(0xf87171)).child(error.clone()),
                    ),
                }
            })
    }
}
