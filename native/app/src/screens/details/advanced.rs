//! GameTab::Advanced view: categorized toggles, live accent-normalized search, Gamescope, and custom wrappers.

use super::{
    settings_state::{
        details_action_feedback, details_mini_btn, details_save_status_badge,
        details_segment_btn, details_segmented, details_switch,
    },
    *,
};
use gpui::{prelude::*, *};
use peligames_desktop::details_settings::{LaunchWrapper, advanced_option_catalog};

const GROUPS: &[(&str, &str, &str)] = &[
    ("cachyos", "Proton-CachyOS Tweaks", "bolt"),
    ("hardware", "AMD, Mesa e seleção de GPU", "mango-graphics"),
    ("nvidia", "NVIDIA", "mango-graphics"),
    ("intel", "Intel e XeSS", "mango-graphics"),
    ("input_audio", "Controles e áudio", "connection-platform"),
    ("diagnostics", "Diagnóstico e logs", "logs"),
    ("compatibility", "Compatibilidade Proton e Wine", "hub-puzzle"),
    ("display", "Exibição e ferramentas de execução", "connection-platform"),
    ("gamescope", "Gamescope", "connection-platform"),
    ("performance", "Desempenho e monitoramento", "details-chip"),
];

fn normalize_search(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|ch| match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            _ => ch,
        })
        .collect()
}

fn parse_u32_field(entity: &Option<Entity<crate::widgets::input::TextInput>>, cx: &App) -> u32 {
    entity
        .as_ref()
        .map(|e| e.read(cx).content.trim().parse::<u32>().unwrap_or(0))
        .unwrap_or(0)
}

impl Shell {
    pub(super) fn game_advanced_panel(
        &mut self,
        body_width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.details_runtime.settings.ensure_inputs(cx);
        let scale = self.preferences.scale;
        let colors = palette(cx);
        let s = &self.details_runtime.settings;
        let draft = &s.draft;
        let blocked = s.busy;
        let two_col = body_width >= 650.0;

        let search_input = s.advanced_search.clone().unwrap();
        let search_raw = search_input.read(cx).content.trim().to_string();
        let search_norm = normalize_search(&search_raw);
        let searching = !search_norm.is_empty();
        let active_group = s.group.as_deref();

        let search_for_clear = search_input.clone();
        let mut container = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                icon(cx, "sliders")
                                    .size(px(16.))
                                    .text_color(rgb(colors.accent)),
                            )
                            .child(
                                div()
                                    .text_size(px(15. * scale))
                                    .font_weight(FontWeight::BOLD)
                                    .child(self.i18n.section("installedSettings", "advancedTitle")),
                            ),
                    )
                    .child(
                        div()
                            .min_h(px(30.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .children(details_save_status_badge(cx, s, scale))
                            .child(
                                div()
                                    .id("details-advanced-search")
                                    .debug_selector(|| "details-advanced-search".into())
                                    .w(px(260_f32.min(body_width)))
                                    .max_w_full()
                                    .min_w(px(220_f32.min(body_width)))
                                    .h(px(40.))
                                    .px(px(12.))
                                    .rounded(px(11.))
                                    .border_1()
                                    .border_color(colors.line)
                                    .bg(colors.card2)
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(icon(cx, "search").size(px(14.)).text_color(rgb(colors.muted)))
                                    .child(div().flex_1().min_w_0().child(search_input))
                                    .when(searching, |d| {
                                        d.child(
                                            details_mini_btn(
                                                cx,
                                                "adv-search-clear",
                                                "×",
                                                false,
                                                false,
                                            )
                                            .px(px(8.))
                                            .debug_selector(|| "adv-search-clear".into())
                                            .on_click(cx.listener(move |_, _, _, cx| {
                                                search_for_clear.update(cx, |i, cx| i.clear(cx));
                                                cx.notify();
                                            })),
                                        )
                                    }),
                            )
                            .child(self.feature_report_button(cx)),
                    ),
            );

        if active_group.is_none() && !searching {
            let mut cat_list = div().flex().flex_col().gap(px(12.));
            let chunk_size = if two_col { 2 } else { 1 };
            for pair in GROUPS.chunks(chunk_size) {
                let mut row = div().flex().gap(px(12.));
                for &(id, title, icon_name) in pair {
                    let key=format!("adv-group-{id}");
                    let hover=self.detail_hover_amount(&key, 0.18);
                    row = row.child(
                        div()
                            .id(SharedString::from(format!("adv-group-{id}")))
                            .debug_selector(move || format!("adv-group-{id}"))
                            .flex_1()
                            .min_w_0()
                            .min_h(px(56.))
                            .p(px(14.))
                            .rounded(px(11.))
                            .border_1()
                            .border_color(motion::mix(colors.line, Rgba {a:0.4, ..rgb(colors.accent)}, hover))
                            .bg(motion::mix(super::material::panel_background(colors), Rgba {a:0.1, ..rgb(colors.accent)}, hover))
                            .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)))
                            .on_hover(cx.listener(move |s, over, _, cx| s.set_detail_hover(&format!("adv-group-{id}"), *over, cx)))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                icon(cx, icon_name)
                                    .size(px(17.))
                                    .text_color(rgb(colors.accent)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(13.5 * scale))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(16. * scale))
                                    .text_color(rgb(colors.muted))
                                    .child("›"),
                            )
                            .on_click(cx.listener(move |shell, _, _, cx| {
                                shell.set_detail_hover(&format!("adv-group-{id}"), false, cx);
                                shell.details_runtime.settings.group = Some(id.to_string());
                                shell.set_details_save_status(None, cx);
                                cx.notify();
                            })),
                    );
                }
                if two_col && pair.len() == 1 {
                    row = row.child(div().flex_1());
                }
                cat_list = cat_list.child(row);
            }
            return container
                .child(cat_list)
                .child(details_action_feedback(s, scale))
                .into_any_element();
        }

        let current_group = active_group.unwrap_or("");
        let group_title = if searching {
            "Resultados da busca".to_string()
        } else {
            GROUPS
                .iter()
                .find(|(id, _, _)| *id == current_group)
                .map(|(_, t, _)| *t)
                .unwrap_or(current_group)
                .to_string()
        };

        container = container.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    details_mini_btn(
                        cx,
                        "adv-back-categories",
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon(cx, "hub-left").size(px(13.)))
                            .child(self.i18n.section("welcome", "back")),
                        false,
                        false,
                    )
                    .debug_selector(|| "adv-back-categories".into())
                    .on_click(cx.listener(|shell, _, _, cx| {
                        if let Some(search) = &shell.details_runtime.settings.advanced_search {
                            search.update(cx, |i, cx| i.clear(cx));
                        }
                        shell.details_runtime.settings.group = None;
                        shell.set_details_save_status(None, cx);
                        cx.notify();
                    })),
                )
                .child(
                    div()
                        .text_size(px(13.5 * scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(group_title),
                ),
        );

        let all_specs = advanced_option_catalog();
        let specs: Vec<_> = all_specs
            .into_iter()
            .filter(|spec| {
                if spec.id == "dll_overrides" || spec.id == "mangohud" || spec.id == "mangohud_env" {
                    return false;
                }
                if searching {
                    normalize_search(&spec.title).contains(&search_norm)
                        || normalize_search(&spec.description).contains(&search_norm)
                        || normalize_search(&spec.key).contains(&search_norm)
                } else {
                    spec.group == current_group
                }
            })
            .collect();

        let show_gamescope = (!searching && current_group == "gamescope")
            || (searching && "gamescope hdr fsr nis scaling fps".contains(&search_norm));
        let show_wrappers = (!searching && current_group == "compatibility")
            || (searching && "wrapper wrappers executavel".contains(&search_norm));

        if specs.is_empty() && !show_gamescope && !show_wrappers {
            container = container.child(
                div()
                    .py(px(12.))
                    .text_size(px(13. * scale))
                    .text_color(rgb(colors.muted))
                    .child(format!("Nenhuma opção encontrada para “{search_raw}”.")),
            );
        }

        if show_gamescope {
            let g = &draft.gamescope;
            let gs_w = s.gs_width.clone().unwrap();
            let gs_h = s.gs_height.clone().unwrap();
            let gs_ow = s.gs_output_width.clone().unwrap();
            let gs_oh = s.gs_output_height.clone().unwrap();
            let gs_fps = s.gs_fps.clone().unwrap();
            let gs_fps_u = s.gs_fps_unfocused.clone().unwrap();
            let gs_extra = s.gs_additional.clone().unwrap();

            container = container.child(
                div()
                    .p(px(14.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.card2)
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(12.))
                            .child(self.gs_switch_row(cx, "gs-upscaling", "Permitir aprimoramento de escala (Upscaling)", g.enable_upscaling, blocked, |n| {
                                n.gamescope.enable_upscaling = !n.gamescope.enable_upscaling;
                                n.launch_backend = if n.gamescope.enabled() { "gamescope".into() } else { "system".into() };
                            }))
                            .child(self.gs_switch_row(cx, "gs-limiter", "Habilitar limitador de FPS", g.enable_limiter, blocked, |n| {
                                n.gamescope.enable_limiter = !n.gamescope.enable_limiter;
                                n.launch_backend = if n.gamescope.enabled() { "gamescope".into() } else { "system".into() };
                            }))
                            .child(self.gs_switch_row(cx, "gs-grab", "Habilitar captura forçada do cursor", g.force_grab_cursor, blocked, |n| {
                                n.gamescope.force_grab_cursor = !n.gamescope.force_grab_cursor;
                                n.launch_backend = if n.gamescope.enabled() { "gamescope".into() } else { "system".into() };
                            }))
                            .child(self.gs_switch_row(cx, "gs-hdr", "HDR pelo Gamescope", g.hdr, blocked, |n| {
                                n.gamescope.hdr = !n.gamescope.hdr;
                                n.launch_backend = if n.gamescope.enabled() { "gamescope".into() } else { "system".into() };
                            }))
                            .child(self.gs_switch_row(cx, "gs-vrr", "VRR pelo Gamescope", g.adaptive_sync, blocked, |n| {
                                n.gamescope.adaptive_sync = !n.gamescope.adaptive_sync;
                                n.launch_backend = if n.gamescope.enabled() { "gamescope".into() } else { "system".into() };
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(10.))
                            .child(labeled_field("Largura do jogo", gs_w, 108., scale, colors.muted))
                            .child(labeled_field("Altura do jogo", gs_h, 108., scale, colors.muted))
                            .child(labeled_field("Largura de saída", gs_ow, 108., scale, colors.muted))
                            .child(labeled_field("Altura de saída", gs_oh, 108., scale, colors.muted))
                            .child(labeled_field("Limite de FPS", gs_fps, 108., scale, colors.muted))
                            .child(labeled_field("FPS sem foco", gs_fps_u, 108., scale, colors.muted)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                details_segmented(cx).children(
                                    ["fsr", "nis", "integer", "stretch"].into_iter().map(|f| {
                                        details_segment_btn(
                                            cx,
                                            SharedString::from(format!("gs-filter-{f}")),
                                            f.to_uppercase(),
                                            g.filter == f,
                                            blocked,
                                        )
                                        .when(!blocked, |p| {
                                            p.on_click(cx.listener(move |shell, _, _, cx| {
                                                let mut next =
                                                    shell.details_runtime.settings.draft.clone();
                                                next.gamescope.filter = f.into();
                                                shell.commit_details_advanced(
                                                    next,
                                                    Some("Filtro Gamescope salvo."),
                                                    cx,
                                                );
                                            }))
                                        })
                                    }),
                                ),
                            )
                            .child(
                                details_segmented(cx).children(
                                    [
                                        ("fullscreen", "Tela cheia"),
                                        ("borderless", "Sem borda"),
                                        ("windowed", "Janela"),
                                    ]
                                    .into_iter()
                                    .map(|(w_mode, label)| {
                                        details_segment_btn(
                                            cx,
                                            SharedString::from(format!("gs-win-{w_mode}")),
                                            label.to_string(),
                                            g.window_type == w_mode,
                                            blocked,
                                        )
                                        .when(!blocked, |p| {
                                            p.on_click(cx.listener(move |shell, _, _, cx| {
                                                let mut next =
                                                    shell.details_runtime.settings.draft.clone();
                                                next.gamescope.window_type = w_mode.into();
                                                shell.commit_details_advanced(
                                                    next,
                                                    Some("Modo de janela salvo."),
                                                    cx,
                                                );
                                            }))
                                        })
                                    }),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .on_key_down(cx.listener(|shell, e: &KeyDownEvent, _, cx| {
                                        if e.keystroke.key == "enter"
                                            && !shell.details_runtime.settings.busy
                                        {
                                            shell.save_gamescope_fields(cx);
                                            cx.stop_propagation();
                                        }
                                    }))
                                    .child(gs_extra),
                            )
                            .child(
                                details_mini_btn(
                                    cx,
                                    "gs-apply-btn",
                                    "Salvar Gamescope",
                                    false,
                                    blocked,
                                )
                                .when(!blocked, |b| {
                                    b.on_click(cx.listener(|shell, _, _, cx| {
                                        shell.save_gamescope_fields(cx);
                                    }))
                                }),
                            ),
                    ),
            );
        }

        if !specs.is_empty() {
            let chunk_size = if two_col { 2 } else { 1 };
            let mut option_grid = div().flex().flex_col().gap(px(12.));
            for row_specs in specs.chunks(chunk_size) {
                let mut grid_row = div().flex().gap(px(12.));
                for spec in row_specs {
                    let spec_id = spec.id.clone();
                    let active = draft.on(&spec_id);
                    let value_str = draft
                        .option_values
                        .get(&spec_id)
                        .cloned()
                        .unwrap_or_else(|| spec.value.clone());
                    let capability_hint = s.capabilities.get(&spec_id).cloned();

                    let mut card = div()
                        .flex_1()
                        .min_w_0()
                        .p(px(14.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(super::material::panel_background(colors))
                        .when(!colors.opaque, |d| d.backdrop_blur(px(colors.panel_blur)))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .justify_between()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.))
                                        .when(searching, |d| {
                                            let grp = GROUPS
                                                .iter()
                                                .find(|(id, _, _)| *id == spec.group)
                                                .map(|(_, title, _)| *title)
                                                .unwrap_or(&spec.group);
                                            d.child(
                                                div()
                                                    .text_size(px(11. * scale))
                                                    .text_color(rgb(colors.accent))
                                                    .child(grp.to_string()),
                                            )
                                        })
                                        .child(
                                            div()
                                                .text_size(px(13.5 * scale))
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(spec.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12. * scale))
                                                .text_color(rgb(colors.muted))
                                                .child(spec.description.clone()),
                                        )
                                        .children(capability_hint.map(|msg| {
                                            div()
                                                .text_size(px(11.5 * scale))
                                                .text_color(rgb(colors.accent))
                                                .child(msg)
                                        }))
                                        .child(
                                            div()
                                                .text_size(px(11. * scale))
                                                .font_family("monospace")
                                                .text_color(rgb(colors.accent))
                                                .child(if spec.kind == "wrapper" {
                                                    spec.key.clone()
                                                } else {
                                                    format!("{}={value_str}", spec.key)
                                                }),
                                        ),
                                )
                                .child(
                                    details_switch(
                                        cx,
                                        SharedString::from(format!("adv-opt-{spec_id}")),
                                        active,
                                        blocked,
                                    )
                                    .debug_selector({
                                        let spec_id = spec_id.clone();
                                        move || format!("adv-opt-{spec_id}")
                                    })
                                    .when(!blocked, |sw| {
                                        let spec_id = spec_id.clone();
                                        sw.on_click(cx.listener(move |shell, _, _, cx| {
                                            let mut next =
                                                shell.details_runtime.settings.draft.clone();
                                            let new_val = !next.on(&spec_id);
                                            next.options.insert(spec_id.clone(), new_val);
                                            shell.commit_details_advanced(next, None, cx);
                                        }))
                                    }),
                                ),
                        );

                    if !spec.choices.is_empty() {
                        card = card.child(
                            div()
                                .pt(px(10.))
                                .border_t_1()
                                .border_color(colors.line)
                                .flex()
                                .flex_wrap()
                                .gap(px(6.))
                                .child(
                                    details_segmented(cx).children(
                                        spec.choices.iter().enumerate().map(|(c_idx, ch)| {
                                            let c_label = if ch.label.is_empty() {
                                                ch.value.clone()
                                            } else {
                                                ch.label.clone()
                                            };
                                            let c_val = ch.value.clone();
                                            let s_id = spec_id.clone();
                                            details_segment_btn(
                                                cx,
                                                SharedString::from(format!(
                                                    "adv-choice-{spec_id}-{c_idx}"
                                                )),
                                                c_label,
                                                value_str == c_val,
                                                blocked,
                                            )
                                            .when(!blocked, |p| {
                                                p.on_click(cx.listener(move |shell, _, _, cx| {
                                                    let mut next = shell
                                                        .details_runtime
                                                        .settings
                                                        .draft
                                                        .clone();
                                                    next.option_values
                                                        .insert(s_id.clone(), c_val.clone());
                                                    shell.commit_details_advanced(next, None, cx);
                                                }))
                                            })
                                        }),
                                    ),
                                ),
                        );
                    } else if spec.min.is_some()
                        && let Some(input) = s.option_inputs.get(&spec_id).cloned()
                    {
                        let s_id = spec_id.clone();
                        card = card.child(
                            div()
                                .pt(px(10.))
                                .border_t_1()
                                .border_color(colors.line)
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(div().w(px(110.)).child(input))
                                .child(
                                    details_mini_btn(
                                        cx,
                                        SharedString::from(format!("adv-apply-{spec_id}")),
                                        "Aplicar",
                                        false,
                                        blocked,
                                    )
                                    .when(!blocked, |b| {
                                        b.on_click(cx.listener(move |shell, _, _, cx| {
                                            let val = shell
                                                .details_runtime
                                                .settings
                                                .option_inputs
                                                .get(&s_id)
                                                .map(|e| e.read(cx).content.trim().to_string())
                                                .unwrap_or_default();
                                            let mut next =
                                                shell.details_runtime.settings.draft.clone();
                                            next.option_values.insert(s_id.clone(), val);
                                            shell.commit_details_advanced(
                                                next,
                                                Some("Valor atualizado."),
                                                cx,
                                            );
                                        }))
                                    }),
                                ),
                        );
                    }

                    grid_row = grid_row.child(card);
                }
                if two_col && row_specs.len() == 1 {
                    grid_row = grid_row.child(div().flex_1());
                }
                option_grid = option_grid.child(grid_row);
            }
            container = container.child(option_grid);
        }

        if show_wrappers {
            let w_prog = s.wrapper_program.clone().unwrap();
            let w_args = s.wrapper_args.clone().unwrap();
            container = container.child(
                div()
                    .p(px(14.))
                    .rounded(px(12.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.card2)
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(14. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Comando do wrapper"),
                    )
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .child("Executa antes do Proton. Seu script deve repassar o comando recebido para iniciar o jogo."),
                    )
                    .children(draft.wrappers.iter().enumerate().map(|(idx, wrapper)| {
                        div()
                            .p(px(10.))
                            .rounded(px(10.))
                            .border_1()
                            .border_color(colors.line)
                            .bg(colors.card)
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
                                    .child(
                                        div()
                                            .text_size(px(13. * scale))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(wrapper.program.clone()),
                                    )
                                    .when(!wrapper.arguments.is_empty(), |d| {
                                        d.child(
                                            div()
                                                .text_size(px(11. * scale))
                                                .text_color(rgb(colors.muted))
                                                .child(wrapper.arguments.clone()),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        details_switch(
                                            cx,
                                            SharedString::from(format!("wrap-en-{idx}")),
                                            wrapper.enabled,
                                            blocked,
                                        )
                                        .when(!blocked, |sw| {
                                            sw.on_click(cx.listener(move |shell, _, _, cx| {
                                                let mut next =
                                                    shell.details_runtime.settings.draft.clone();
                                                if let Some(w) = next.wrappers.get_mut(idx) {
                                                    w.enabled = !w.enabled;
                                                }
                                                shell.commit_details_advanced(next, None, cx);
                                            }))
                                        }),
                                    )
                                    .child(
                                        details_mini_btn(
                                            cx,
                                            SharedString::from(format!("wrap-del-{idx}")),
                                            "Remover",
                                            true,
                                            blocked,
                                        )
                                        .when(!blocked, |b| {
                                            b.on_click(cx.listener(move |shell, _, _, cx| {
                                                let mut next =
                                                    shell.details_runtime.settings.draft.clone();
                                                if idx < next.wrappers.len() {
                                                    next.wrappers.remove(idx);
                                                }
                                                shell.commit_details_advanced(
                                                    next,
                                                    Some("Wrapper removido."),
                                                    cx,
                                                );
                                            }))
                                        }),
                                    ),
                            )
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().flex_1().child(w_prog))
                            .child(div().flex_1().child(w_args))
                            .child(
                                details_mini_btn(cx, "wrap-add-btn", "Adicionar", false, blocked)
                                    .when(!blocked, |b| {
                                        b.on_click(cx.listener(|shell, _, _, cx| {
                                            shell.add_custom_wrapper(cx);
                                        }))
                                    }),
                            ),
                    ),
            );
        }

        container
            .child(details_action_feedback(s, scale))
            .into_any_element()
    }

    fn save_gamescope_fields(&mut self, cx: &mut Context<Self>) {
        let st = &self.details_runtime.settings;
        let mut next = st.draft.clone();
        next.gamescope.width = parse_u32_field(&st.gs_width, cx);
        next.gamescope.height = parse_u32_field(&st.gs_height, cx);
        next.gamescope.output_width = parse_u32_field(&st.gs_output_width, cx);
        next.gamescope.output_height = parse_u32_field(&st.gs_output_height, cx);
        next.gamescope.fps = parse_u32_field(&st.gs_fps, cx);
        next.gamescope.fps_unfocused = parse_u32_field(&st.gs_fps_unfocused, cx);
        next.gamescope.additional_options = st
            .gs_additional
            .as_ref()
            .map(|e| e.read(cx).content.trim().to_string())
            .unwrap_or_default();
        next.launch_backend = if next.gamescope.enabled() {
            "gamescope".into()
        } else {
            "system".into()
        };
        self.commit_details_advanced(next, Some("Configuração do Gamescope salva."), cx);
    }

    fn add_custom_wrapper(&mut self, cx: &mut Context<Self>) {
        let prog = self
            .details_runtime
            .settings
            .wrapper_program
            .as_ref()
            .map(|e| e.read(cx).content.trim().to_string())
            .unwrap_or_default();
        if prog.is_empty() {
            self.details_runtime.settings.error =
                Some("Informe o programa ou comando do wrapper.".into());
            cx.notify();
            return;
        }
        let args = self
            .details_runtime
            .settings
            .wrapper_args
            .as_ref()
            .map(|e| e.read(cx).content.trim().to_string())
            .unwrap_or_default();
        let mut next = self.details_runtime.settings.draft.clone();
        next.wrappers.push(LaunchWrapper {
            program: prog,
            arguments: args,
            enabled: true,
        });
        if let Some(e) = &self.details_runtime.settings.wrapper_program {
            e.update(cx, |i, cx| i.clear(cx));
        }
        if let Some(e) = &self.details_runtime.settings.wrapper_args {
            e.update(cx, |i, cx| i.clear(cx));
        }
        self.commit_details_advanced(next, Some("Wrapper adicionado."), cx);
    }

    fn gs_switch_row(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        label: &'static str,
        on: bool,
        blocked: bool,
        mutate: impl Fn(&mut peligames_desktop::details_settings::AdvancedSettings) + 'static,
    ) -> impl IntoElement {
        let colors = palette(cx);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                details_switch(cx, id, on, blocked).when(!blocked, |sw| {
                    sw.on_click(cx.listener(move |shell, _, _, cx| {
                        let mut next = shell.details_runtime.settings.draft.clone();
                        mutate(&mut next);
                        shell.commit_details_advanced(next, Some("Gamescope atualizado."), cx);
                    }))
                }),
            )
            .child(div().text_size(px(12.)).text_color(rgb(colors.text)).child(label))
    }
}

fn labeled_field(
    label: &'static str,
    input: Entity<crate::widgets::input::TextInput>,
    width: f32,
    scale: f32,
    muted: u32,
) -> impl IntoElement {
    div()
        .w(px(width))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(div().text_size(px(11. * scale)).text_color(rgb(muted)).child(label))
        .child(input)
}
