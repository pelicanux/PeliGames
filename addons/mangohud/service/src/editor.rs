use crate::{
    Service,
    view::{button, choice, section, select, t},
};
use peligames_addon_kit::native_ui::{
    Control, PaletteChoice, PreviewStyle, RangePreview, RangeUnit, ReorderItem, Section,
    SwitchStyle,
};
use peligames_desktop::{
    DesktopServices,
    monitoring::{self as model, Settings, Spec},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum EditorTab {
    #[default]
    Basic,
    Advanced,
    Installation,
}

pub(super) fn editor_tabs(tab: EditorTab, in_game: bool, pt: bool) -> Control {
    let mut choices = vec![
        choice("basic", t(pt, "Básico", "Basic")),
        choice("advanced", t(pt, "Avançado", "Advanced")),
    ];
    if !in_game {
        choices.push(choice("installation", t(pt, "Instalação", "Installation")));
    }
    let value = match tab {
        EditorTab::Basic => "basic",
        EditorTab::Advanced => "advanced",
        EditorTab::Installation => "installation",
    };
    segments("editor.mode", value, choices)
}

impl Service {
    pub(super) fn editor(
        &self,
        desktop: &DesktopServices,
        settings: &Settings,
        installed: bool,
        advanced: bool,
        pt: bool,
    ) -> Result<Section, String> {
        let specs = model::specs();
        let data = model::editor();
        let mut left = vec![
            Control::SettingRow {
                label: t(pt, "Mostrar nos jogos", "Show in games").into(),
                hint: format!(
                    "{} {}.",
                    t(
                        pt,
                        "Nos jogos abertos pelo PeliGames. Mostre ou oculte com",
                        "In games launched through PeliGames. Show or hide with"
                    ),
                    model::shortcut_label(&model::text(settings, "toggle_hud"), pt),
                ),
                reorder: None,
                marker: None,
                icon: "mango-pulse".into(),
                controls: vec![switch("launcher_enabled", settings)],
            },
            row(
                t(
                    pt,
                    "Aplicar também ao MangoHUD do sistema",
                    "Apply to the system MangoHUD",
                ),
                t(
                    pt,
                    "Atualiza a configuração usada fora do launcher e guarda um backup da anterior.",
                    "Update the configuration used outside the launcher and keep a backup.",
                ),
                vec![switch("launcher_sync_system", settings)],
            ),
        ];
        self.preset_rows(&mut left, desktop, pt)?;

        if advanced {
            self.advanced_rows(&mut left, settings, pt);
        } else {
            let styles = data
                .PRESETS
                .into_iter()
                .map(|builtin| {
                    let style = model::apply_preset(&builtin.id, settings);
                    let selected = model::text(settings, "launcher_hud_custom_order").is_empty()
                        && ["position", "launcher_hud_order", "fps_metrics"]
                            .iter()
                            .all(|key| style.get(*key) == settings.get(*key))
                        && specs
                            .iter()
                            .filter(|spec| spec.kind == "toggle")
                            .all(|spec| style[&spec.key] == settings[&spec.key]);
                    let (label, description) = if pt {
                        (builtin.name, builtin.description)
                    } else {
                        match builtin.id.as_str() {
                            "basic" => ("Essential".into(), "FPS, CPU, GPU and memory.".into()),
                            "full" => ("Detailed".into(), "Sensors, clocks and graph.".into()),
                            "horizontal" => ("Strip".into(), "Everything on one line.".into()),
                            _ => ("FPS only".into(), "Title and frame rate.".into()),
                        }
                    };
                    PreviewStyle {
                        value: builtin.id,
                        label,
                        description,
                        selected,
                        frame: super::preview::frame(&style, pt),
                    }
                })
                .collect();
            left.extend([
                heading(
                    t(pt, "Escolha um estilo", "Choose a style"),
                    t(
                        pt,
                        "Um ponto de partida pronto. Depois ajuste o que quiser.",
                        "Start with a style and adjust it below.",
                    ),
                    "1",
                ),
                Control::PreviewGrid {
                    id: "profile.style".into(),
                    styles,
                },
                heading(
                    t(pt, "O que mostrar", "What to show"),
                    t(
                        pt,
                        "Escolha as métricas e organize a ordem do painel.",
                        "Choose your metrics and arrange the HUD.",
                    ),
                    "2",
                ),
                gpu_row(self.gpus.as_deref().unwrap_or_default(), settings, pt),
            ]);
            left.extend(metrics(settings, pt));
            left.extend([
                heading(
                    t(pt, "Aparência", "Appearance"),
                    t(
                        pt,
                        "Para mudar a posição, clique no lugar desejado na prévia.",
                        "Click a position on the preview to move the HUD.",
                    ),
                    "3",
                ),
                row(
                    t(pt, "Formato", "Layout"),
                    "",
                    vec![segments(
                        "profile.layout",
                        if model::enabled(settings, "horizontal") {
                            "horizontal"
                        } else if model::enabled(settings, "hud_compact") {
                            "compact"
                        } else {
                            "vertical"
                        },
                        [
                            choice("vertical", t(pt, "Coluna", "Column")),
                            choice("horizontal", t(pt, "Linha", "Row")),
                            choice("compact", t(pt, "Compacto", "Compact")),
                        ],
                    )],
                ),
                row(
                    t(pt, "Ordem das informações", "Information order"),
                    t(
                        pt,
                        "Hardware antes ou depois do FPS",
                        "Hardware before or after FPS",
                    ),
                    vec![segments(
                        "profile.order",
                        model::text(settings, "launcher_hud_order"),
                        [
                            choice("fps-first", t(pt, "FPS primeiro", "FPS first")),
                            choice(
                                "hardware-first",
                                t(pt, "Hardware primeiro", "Hardware first"),
                            ),
                        ],
                    )],
                ),
            ]);
            left.extend([
                range_row(
                    settings,
                    "font_size",
                    t(pt, "Tamanho do texto", "Text size"),
                    "",
                    (14., 40., 1.),
                    RangeUnit::Pixels,
                    RangePreview::Font,
                ),
                range_row(
                    settings,
                    "background_alpha",
                    t(pt, "Fundo", "Background"),
                    t(
                        pt,
                        "Quanto o painel esconde o jogo",
                        "How much of the game the panel covers",
                    ),
                    (0., 1., 0.05),
                    RangeUnit::Percent,
                    RangePreview::BackgroundOpacity,
                ),
                range_row(
                    settings,
                    "round_corners",
                    t(pt, "Cantos arredondados", "Rounded corners"),
                    "",
                    (0., 20., 1.),
                    RangeUnit::Number,
                    RangePreview::Corners,
                ),
            ]);
            left.push(row(
                t(pt, "Cores", "Colors"),
                "",
                vec![Control::PaletteChoices {
                    id: "profile.palette".into(),
                    choices: data
                        .PALETTES
                        .into_iter()
                        .map(|palette| {
                            let selected = ["text_color", "gpu_color", "cpu_color"]
                                .into_iter()
                                .zip(&palette.colors)
                                .all(|(key, value)| {
                                    model::text(settings, key).eq_ignore_ascii_case(value)
                                });
                            PaletteChoice {
                                name: palette.name,
                                selected,
                                colors: palette
                                    .colors
                                    .iter()
                                    .skip(1)
                                    .filter_map(|color| u32::from_str_radix(color, 16).ok())
                                    .collect(),
                            }
                        })
                        .collect(),
                }],
            ));
            for (key, label, hint) in [
                (
                    "gpu_load_change",
                    t(pt, "Cor pelo uso da GPU", "Color by GPU load"),
                    t(
                        pt,
                        "Muda a cor do percentual conforme a carga",
                        "Color the percentage according to load",
                    ),
                ),
                (
                    "gpu_load_value",
                    t(pt, "Faixas de uso da GPU", "GPU load thresholds"),
                    t(
                        pt,
                        "Limites de carga média e alta",
                        "Medium and high load thresholds",
                    ),
                ),
                (
                    "gpu_load_color",
                    t(pt, "Cores por uso da GPU", "GPU load colors"),
                    t(pt, "Carga baixa, média e alta", "Low, medium and high load"),
                ),
                (
                    "text_outline",
                    t(pt, "Contorno no texto", "Text outline"),
                    t(
                        pt,
                        "Ajuda a ler em cenas claras",
                        "Improves readability in bright scenes",
                    ),
                ),
            ] {
                let mut item = option_row(&specs, settings, key, pt);
                if let Control::SettingRow {
                    label: title,
                    hint: help,
                    controls,
                    ..
                } = &mut item
                {
                    *title = label.into();
                    *help = hint.into();
                    if let Some(Control::Select { enabled, .. }) = controls.first_mut() {
                        *enabled = model::enabled(settings, "gpu_load_change");
                    }
                }
                left.push(item);
            }
            let limit = model::number(settings, "fps_limit") as u32;
            let custom = !data.LIMITS.iter().any(|(value, _)| *value == limit);
            let mut limits = data
                .LIMITS
                .into_iter()
                .map(|(n, label)| {
                    choice(
                        n.to_string(),
                        if n == 0 {
                            t(pt, "Sem limite", "Unlimited").into()
                        } else {
                            label
                        },
                    )
                })
                .collect::<Vec<_>>();
            limits.push(choice("other", t(pt, "Outro", "Custom")));
            let current_limit = if !model::text(settings, "launcher_fps_limits").is_empty() {
                String::new()
            } else if custom {
                "other".into()
            } else {
                limit.to_string()
            };
            left.extend([
                heading(
                    t(pt, "Limitar FPS", "Frame rate limit"),
                    t(
                        pt,
                        "Menos FPS reduz o calor, o ruído e o consumo de bateria.",
                        "A lower frame rate reduces heat, noise and battery use.",
                    ),
                    "ϟ",
                ),
                segments("profile.fps-limit", current_limit, limits),
            ]);
            if custom {
                left.push(row(
                    t(pt, "Limite personalizado", "Custom limit"),
                    "",
                    vec![Control::NumberField {
                        id: "field.fps_limit".into(),
                        value: f64::from(limit),
                        min: 1.,
                        max: 1000.,
                        step: 1.,
                    }],
                ));
            }
            left.extend([
                row(
                    t(pt, "Alternar limites durante o jogo", "Cycle limits in game"),
                    t(pt, "Use 0 para sem limite. A lista substitui o limite único.", "Use 0 for unlimited. The list replaces the single limit."),
                    vec![Control::PlainField {
                        id: "field.launcher_fps_limits".into(),
                        value: model::text(settings, "launcher_fps_limits").into(),
                        placeholder: t(pt, "Ex.: 30,60,120,0", "E.g. 30,60,120,0").into(),
                    }],
                ),
                segments(
                    "profile.fps-cycle",
                    model::text(settings, "launcher_fps_limits"),
                    [
                        choice("30,60,120", "30 → 60 → 120"),
                        choice("60,120,144", "60 → 120 → 144"),
                        choice(
                            "30,60,0",
                            t(pt, "30 → 60 → Sem limite", "30 → 60 → Unlimited"),
                        ),
                    ],
                ),
                option_row(&specs, settings, "toggle_fps_limit", pt),
                Control::Text {
                    label: String::new(),
                    text: t(pt, "O limite configurado nas opções de um jogo tem prioridade.", "A limit set in a game's options takes priority.").into(),
                },
                heading(
                    t(pt, "Atalhos no jogo", "In-game shortcuts"),
                    t(pt, "Clique no atalho e pressione a combinação desejada. Esc cancela a captura.", "Click a shortcut and press the desired combination. Esc cancels recording."),
                    "",
                ),
                option_row(&specs, settings, "toggle_hud", pt),
                option_row(&specs, settings, "toggle_logging", pt),
                option_row(&specs, settings, "reset_fps_metrics", pt),
            ]);
        }

        let mut right = vec![Control::PositionPreview {
            id: "preview.position".into(),
            hint: t(
                pt,
                "Passe o mouse e clique para posicionar",
                "Hover and click to position",
            )
            .into(),
            positions: data
                .POSITIONS
                .into_iter()
                .map(|(value, label)| {
                    let label = if pt { label } else { value.replace('-', " ") };
                    choice(value, label)
                })
                .collect(),
            frame: super::preview::frame(settings, pt),
            actions: vec![Control::Button {
                id: "preview.toggle".into(),
                label: if self.preview_task.is_some() {
                    if self.preview {
                        t(pt, "Fechando teste…", "Closing test…")
                    } else {
                        t(pt, "Abrindo teste…", "Starting test…")
                    }
                } else if self.preview {
                    t(pt, "Fechar teste", "Close test")
                } else {
                    t(pt, "Testar no sistema", "Test on this system")
                }
                .into(),
                enabled: installed && self.preview_task.is_none(),
                danger: false,
                confirmation: None,
            }],
            footer: vec![button(
                "profile.reset-appearance",
                t(pt, "Restaurar aparência", "Reset appearance"),
            )],
            status: t(pt, "Salvo automaticamente", "Saved automatically").into(),
        }];
        if let Some(error) = &self.preview_error {
            right.push(Control::Text {
                label: t(pt, "Falha no teste", "Test failed").into(),
                text: error.clone(),
            });
        }
        Ok(section(
            "",
            vec![
                if advanced {
                    heading(
                        t(pt, "Configuração avançada", "Advanced setup"),
                        t(
                            pt,
                            "Todas as opções do MangoHUD, organizadas por categoria.",
                            "All MangoHUD options, organized by category.",
                        ),
                        "",
                    )
                } else {
                    heading(
                        t(pt, "Configuração simples", "Basic setup"),
                        t(
                            pt,
                            "Estilos prontos e ajustes essenciais para o seu painel.",
                            "Ready-to-use styles and essential HUD settings.",
                        ),
                        "",
                    )
                },
                Control::Split {
                    left_percent: 58,
                    left: vec![Control::ScrollList {
                        id: if advanced {
                            "editor-advanced"
                        } else {
                            "editor-basic"
                        }
                        .into(),
                        max_height: 900,
                        items: left,
                    }],
                    right,
                },
                Control::Text {
                    label: String::new(),
                    text: t(
                        pt,
                        "As alterações do MangoHUD são salvas automaticamente.",
                        "MangoHUD changes are saved automatically.",
                    )
                    .into(),
                },
            ],
        ))
    }

    fn preset_rows(
        &self,
        rows: &mut Vec<Control>,
        desktop: &DesktopServices,
        pt: bool,
    ) -> Result<(), String> {
        let saved = desktop.monitoring_presets()?;
        let selected = saved
            .iter()
            .any(|preset| preset.name == self.selected_preset);
        rows.push(row(
            t(pt, "Meus presets", "My presets"),
            "",
            vec![if self.saving_preset {
                button("profile.cancel-save", t(pt, "Cancelar", "Cancel"))
            } else {
                button(
                    "profile.open-save",
                    t(pt, "Salvar preset atual", "Save current preset"),
                )
            }],
        ));
        if self.saving_preset {
            rows.push(Control::Input {
                id: "profile.save".into(),
                label: String::new(),
                placeholder: t(pt, "Nome do preset", "Preset name").into(),
                value: String::new(),
                submit_label: t(pt, "Salvar", "Save").into(),
                enabled: true,
            });
        }
        let mut choices = vec![choice("", t(pt, "Escolha um preset", "Choose a preset"))];
        choices.extend(
            saved
                .iter()
                .map(|preset| choice(&preset.name, &preset.name)),
        );
        rows.push(Control::Inline {
            controls: vec![
                Control::Select {
                    id: "profile.select-preset".into(),
                    label: String::new(),
                    value: if selected {
                        self.selected_preset.clone()
                    } else {
                        String::new()
                    },
                    choices,
                    enabled: !saved.is_empty(),
                },
                Control::Button {
                    id: "profile.apply".into(),
                    label: t(pt, "Carregar", "Load").into(),
                    enabled: selected,
                    danger: false,
                    confirmation: None,
                },
                Control::Button {
                    id: "profile.remove".into(),
                    label: t(pt, "Excluir", "Delete").into(),
                    enabled: selected,
                    danger: false,
                    confirmation: Some(
                        t(
                            pt,
                            "Excluir o preset selecionado?",
                            "Delete the selected preset?",
                        )
                        .into(),
                    ),
                },
            ],
        });
        Ok(())
    }

    fn advanced_rows(&self, left: &mut Vec<Control>, settings: &Settings, pt: bool) {
        let options = if self.search.is_empty() {
            model::specs()
        } else {
            model::search_options(&self.search)
        };
        let sections = model::editor().SECTION_NAMES;
        left.push(heading(
            t(pt, "Todas as opções", "All options"),
            t(
                pt,
                "Use a busca para localizar uma opção específica.",
                "Search for a specific setting.",
            ),
            "",
        ));
        left.push(live(
            "profile.search",
            &self.search,
            t(
                pt,
                "Buscar opção (ex.: vsync, bateria, ventoinha)",
                "Find an option (e.g. vsync, battery, fan)",
            ),
        ));
        if options.is_empty() {
            left.push(Control::Text {
                label: String::new(),
                text: t(pt, "Nenhuma opção encontrada.", "No matching options.").into(),
            });
        }
        for (key, en) in [
            ("fps", "FPS and frames"),
            ("visual", "Appearance"),
            ("gpu", "GPU"),
            ("cpu", "CPU"),
            ("extras", "System and extras"),
            ("logs", "Performance logging"),
            ("launcher", "Launcher"),
        ] {
            let group: Vec<_> = options
                .iter()
                .filter(|spec| {
                    spec.section == key
                        && !["launcher_enabled", "launcher_sync_system", "gpu_list"]
                            .contains(&spec.key.as_str())
                })
                .collect();
            if group.is_empty() {
                continue;
            }
            left.push(Control::SettingsHeading {
                title: if pt {
                    sections.get(key).map(String::as_str).unwrap_or(en)
                } else {
                    en
                }
                .into(),
                hint: String::new(),
                badge: String::new(),
                accent: true,
            });
            left.extend(group.into_iter().map(|spec| {
                if spec.key == "pci_dev" {
                    gpu_row(self.gpus.as_deref().unwrap_or_default(), settings, pt)
                } else {
                    spec_row(spec, settings, pt)
                }
            }));
        }
    }
}

fn heading(title: &str, hint: &str, badge: &str) -> Control {
    Control::SettingsHeading {
        title: title.into(),
        hint: hint.into(),
        badge: badge.into(),
        accent: false,
    }
}
fn row(label: &str, hint: &str, controls: Vec<Control>) -> Control {
    Control::SettingRow {
        label: label.into(),
        hint: hint.into(),
        reorder: None,
        marker: None,
        icon: String::new(),
        controls,
    }
}
fn live(id: &str, value: &str, placeholder: &str) -> Control {
    Control::Input {
        id: id.into(),
        label: String::new(),
        placeholder: placeholder.into(),
        value: value.into(),
        submit_label: String::new(),
        enabled: true,
    }
}
fn segments(
    id: &str,
    value: impl Into<String>,
    choices: impl IntoIterator<Item = peligames_addon_kit::native_ui::Choice>,
) -> Control {
    Control::Segmented {
        id: id.into(),
        value: value.into(),
        choices: choices.into_iter().collect(),
    }
}
fn switch(key: &str, settings: &Settings) -> Control {
    Control::Switch {
        appearance: SwitchStyle::Rail,
        id: format!("config.{key}"),
        label: String::new(),
        hint: String::new(),
        checked: model::enabled(settings, key),
        enabled: true,
        on: "true".into(),
        off: "false".into(),
    }
}
fn spec_row(spec: &Spec, settings: &Settings, pt: bool) -> Control {
    let id = format!("field.{}", spec.key);
    let label = if pt {
        spec.label.clone()
    } else {
        spec.key.replace('_', " ")
    };
    let value = settings.get(&spec.key).unwrap_or(&spec.default);
    let control = match spec.kind.as_str() {
        "toggle" => switch(&spec.key, settings),
        "shortcut" => Control::KeyBinding {
            id,
            label: String::new(),
            value: value.as_str().unwrap_or_default().into(),
            default: spec.default.as_str().unwrap_or_default().into(),
            enabled: true,
        },
        "select" => {
            let data = model::editor();
            select(
                id,
                "",
                value.as_str().unwrap_or_default(),
                spec.values
                    .iter()
                    .flatten()
                    .map(|value| {
                        let localized = pt
                            .then(|| {
                                data.SELECT_LABELS
                                    .get(&spec.key)
                                    .and_then(|labels| labels.get(value))
                            })
                            .flatten();
                        choice(
                            value,
                            localized
                                .map(String::as_str)
                                .unwrap_or(if value.is_empty() {
                                    t(pt, "Nenhum", "None")
                                } else {
                                    value
                                }),
                        )
                    })
                    .collect(),
            )
        }
        "color" => Control::ColorField {
            id,
            value: value.as_str().unwrap_or("FFFFFF").into(),
            enabled: true,
        },
        "number" => {
            let min = spec.min.unwrap_or(0.);
            let max = spec.max.unwrap_or(1000.);
            Control::NumberField {
                id,
                value: value.as_f64().unwrap_or(min).clamp(min, max),
                min,
                max,
                step: spec.step.unwrap_or(1.),
            }
        }
        _ => Control::PlainField {
            id,
            value: value.as_str().unwrap_or_default().into(),
            placeholder: String::new(),
        },
    };
    row(&label, "", vec![control])
}

fn range_row(
    settings: &Settings,
    key: &str,
    label: &str,
    hint: &str,
    (min, max, step): (f64, f64, f64),
    unit: RangeUnit,
    preview: RangePreview,
) -> Control {
    row(
        label,
        hint,
        vec![Control::Range {
            id: format!("field.{key}"),
            value: model::number(settings, key).clamp(min, max),
            min,
            max,
            step,
            unit,
            preview: Some(preview),
        }],
    )
}

fn option_row(specs: &[Spec], settings: &Settings, key: &str, pt: bool) -> Control {
    spec_row(
        specs
            .iter()
            .find(|spec| spec.key == key)
            .expect("known monitoring option"),
        settings,
        pt,
    )
}
fn gpu_row(gpus: &[model::GpuInfo], settings: &Settings, pt: bool) -> Control {
    let mut choices = vec![choice("", t(pt, "Automática", "Automatic"))];
    let mut seen = std::collections::BTreeSet::new();
    for gpu in gpus {
        if seen.insert(gpu.pci_address.clone()) {
            choices.push(choice(&gpu.pci_address, &gpu.model));
        }
    }
    let current = model::text(settings, "pci_dev");
    if !choices.iter().any(|choice| choice.value == current) {
        choices.push(choice(&current, &current));
    }
    row(
        t(pt, "GPU monitorada", "Monitored GPU"),
        "",
        vec![select("config.pci_dev", "", current, choices)],
    )
}
fn metrics(settings: &Settings, pt: bool) -> Vec<Control> {
    let blocks = model::blocks();
    let order = model::order(settings);
    let index = |id: &str| order.iter().position(|x| x == id).unwrap_or(usize::MAX);
    let mut groups = model::editor().GROUPS;
    groups.sort_by_key(|group| group.blocks.iter().map(|id| index(id)).min());
    let group_ids: Vec<_> = groups.iter().map(|group| group.id.clone()).collect();
    let mut out = Vec::new();
    for (i, mut group) in groups.into_iter().enumerate() {
        let buttons = [(i.checked_sub(1), "↑"), (i.checked_add(1), "↓")]
            .into_iter()
            .filter_map(|(target, label)| {
                group_ids
                    .get(target?)
                    .map(|to| button(&format!("group.{}.{}", group.id, to), label))
            })
            .collect();
        let title = match group.id.as_str() {
            "cpu" => "CPU",
            "gpu" => "GPU",
            "memory" => "Memory",
            "performance" => "Performance",
            _ => "System",
        };
        let marker = u32::from_str_radix(group.color.trim_start_matches('#'), 16).ok();
        out.push(Control::SettingRow {
            label: if pt { group.title.as_str() } else { title }.to_uppercase(),
            hint: String::new(),
            marker,
            icon: String::new(),
            controls: buttons,
            reorder: Some(ReorderItem {
                action: "profile.move-group".into(),
                group: "groups".into(),
                value: group.id.clone(),
            }),
        });
        group.items.sort_by_key(|item| {
            blocks
                .iter()
                .find(|block| block.keys.contains(&item[0]))
                .map(|block| index(&block.id))
        });
        out.push(Control::Inline {
            controls: group
                .items
                .into_iter()
                .map(|item| {
                    let key = &item[0];
                    let selected = item.get(2).map_or_else(
                        || model::enabled(settings, key),
                        |value| model::text(settings, key).contains(value),
                    );
                    Control::TogglePill {
                        id: format!("metric.{key}"),
                        label: item[1].clone(),
                        selected,
                        reorder: [
                            "fps",
                            "frame_timing",
                            "fps_metrics",
                            "gpu_stats",
                            "vram",
                            "cpu_stats",
                            "core_load",
                            "ram",
                            "resolution",
                            "time",
                            "wine",
                            "gamemode",
                            "battery",
                        ]
                        .contains(&key.as_str())
                        .then(|| blocks.iter().find(|block| block.keys.contains(key)))
                        .flatten()
                        .map(|block| ReorderItem {
                            action: "profile.move-block".into(),
                            group: group.id.clone(),
                            value: block.id.clone(),
                        }),
                    }
                })
                .collect(),
        });
    }
    out
}
