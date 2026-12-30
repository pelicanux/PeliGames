//! Versioned native view contract. Integrations own their categories, controls and operations.
//! The GPUI host renders these data models; packages contain no web frontend for this entrypoint.
mod controls;
mod covers;
mod launch;
mod validate;

pub use controls::{ActionTile, CalloutItem, ChoiceFile, Comparison, ComparisonMetric, Control, DisclosureCard, MediaCard, PaletteChoice, PreviewFrame, PreviewLine, PreviewStyle, RadioChoice, RangePreview, RangeUnit, ReorderItem, StatusTone};
pub use covers::{COVERS_METHOD, CoverAction, CoverGame, Covers, CoversRequest};
pub use launch::{Executable, GraphicsDevice, Launch, Selection};
pub use validate::{embedded_image, validate, LOG_TEXT_BYTES};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
    pub schema_version: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub language: String,
    pub directory: Option<std::path::PathBuf>,
    pub native_game: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub running: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overview: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optiscaler_recommended: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub menu_shortcuts: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub graphics_devices: Vec<String>,
    #[serde(default)]
    pub game_id: Option<String>,
    #[serde(default)]
    pub game_name: Option<String>,
    #[serde(default)]
    pub launcher: Option<String>,
    #[serde(default)]
    pub app_id: Option<String>,
    #[serde(default)]
    pub prefix: Option<std::path::PathBuf>,
    #[serde(default)]
    pub proton: Option<std::path::PathBuf>,
    #[serde(default)]
    pub executable: Option<std::path::PathBuf>,
    /// Present only for integrations that declare `native-launch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub launch: Option<Launch>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub context: Context,
    pub action: Option<Action>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub id: String,
    pub value: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    pub title: String,
    pub categories: Vec<Category>,
    pub notice: Option<String>,
    #[serde(default)]
    pub refresh_ms: Option<u64>,
    #[serde(default)]
    pub subpage: Option<Subpage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub select_category: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subpage {
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub breadcrumbs: Vec<Choice>,
    pub back_id: String,
    pub back_label: String,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub id: String,
    pub label: String,
    pub icon: String,
    pub hint: String,
    pub enabled: bool,
    #[serde(default)]
    pub hide_header: bool,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub title: String,
    pub controls: Vec<Control>,
    #[serde(default)]
    pub columns: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub value: String,
    pub label: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatusItem {
    pub label: String,
    pub value: String,
    pub present: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SwitchStyle {
    #[default]
    Round,
    Rail,
}

#[cfg(feature = "packages")]
#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub route: String,
    pub target: crate::manifest::Target,
    pub selection: crate::registry::SelectionSnapshot,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> View {
        View {
            title: "Example".into(),
            notice: None,
            refresh_ms: None,
            subpage: None,
            select_category: None,
            categories: vec![Category {
                id: "main".into(),
                label: "Settings".into(),
                icon: "settings".into(),
                hint: String::new(),
                enabled: true,
                hide_header: false,
                sections: vec![Section {
                    title: String::new(),
                    columns: true,
                    controls: vec![Control::Select {
                        id: "setting:Menu.Scale".into(),
                        label: "Scale".into(),
                        value: "1".into(),
                        enabled: true,
                        choices: vec![Choice {
                            value: "1".into(),
                            label: "100%".into(),
                        }],
                    }],
                }],
            }],
        }
    }

    #[test]
    fn native_contract_bounds_labels_ids_choices_links_and_nesting() {
        let mut v = sample();
        validate(&v).unwrap();
        let c = v.categories[0].sections[0].controls[0].clone();
        v.categories[0].sections[0].controls.push(c);
        assert!(validate(&v).is_err());

        let mut v = sample();
        v.categories[0].hint = "x".repeat(8193);
        assert!(validate(&v).is_err());

        let mut v = sample();
        v.categories[0].sections[0].controls = vec![Control::Link {
            label: "Project".into(),
            url: "file:///private".into(),
        }];
        assert!(validate(&v).is_err());

        let mut c = Control::Text {
            label: String::new(),
            text: String::new(),
        };
        for _ in 0..7 {
            c = Control::Row {
                label: String::new(),
                text: String::new(),
                controls: vec![c],
            };
        }
        v.categories[0].sections[0].controls = vec![c];
        assert!(validate(&v).is_err());

        let mut v = sample();
        v.refresh_ms = Some(500);
        v.categories[0].sections[0].controls.extend([
            Control::Input {
                id: "search".into(),
                label: "Search".into(),
                placeholder: "Mod...".into(),
                value: String::new(),
                submit_label: "Go".into(),
                enabled: true,
            },
            Control::Check {
                id: "opt".into(),
                label: "Option".into(),
                hint: "Help".into(),
                checked: true,
                enabled: true,
            },
            Control::Progress {
                label: "Downloading".into(),
                detail: "1/2 MB".into(),
                current: 50,
                total: 100,
            },
            Control::FilePicker {
                id: "pick".into(),
                label: "Archive".into(),
                hint: "Choose zip".into(),
                extensions: vec!["zip".into()],
                directory: false,
                enabled: true,
            },
            Control::PillTabs {
                id: "tabs".into(),
                value: "all".into(),
                choices: vec![Choice {
                    value: "all".into(),
                    label: "Todos".into(),
                }],
                enabled: true,
            },
            Control::TileGrid {
                stack: true,
                tiles: vec![ActionTile {
                    id: "tile.cat".into(),
                    label: "Catálogo".into(),
                    icon: "puzzle".into(),
                    enabled: true,
                    highlight: true,
                    extensions: Vec::new(),
                }],
            },
            Control::EmptyState {
                title: "Nenhum mod instalado".into(),
                subtitle: "Procure no catálogo do Nexus ou instale um arquivo baixado.".into(),
                actions: vec![
                    ActionTile {
                        id: "empty.cat".into(),
                        label: "Catálogo Nexus".into(),
                        icon: "hub-puzzle".into(),
                        enabled: true,
                        highlight: true,
                        extensions: Vec::new(),
                    },
                    ActionTile {
                        id: "empty.local".into(),
                        label: "Mod Local".into(),
                        icon: "plusCircle".into(),
                        enabled: true,
                        highlight: false,
                        extensions: vec!["zip".into()],
                    },
                ],
            },
            Control::Callout {
                icon: "connection-chainLinked".into(),
                title: "Conecte sua conta".into(),
                subtitle: "Necessário para acessar mods online.".into(),
                items: vec![CalloutItem {
                    icon: "hub-info".into(),
                    title: "Login no navegador".into(),
                    text: "Autenticação segura OAuth.".into(),
                }],
                actions: vec![Control::Button {
                    id: "callout.action".into(),
                    label: "Conectar".into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                }],
            },
            Control::Item {
                badge: Some("1".into()),
                leading: vec![],
                title: "Mod A".into(),
                subtitle: "v1.0 · 0.7 MB".into(),
                accent: Some(true),
                actions: vec![Control::IconButton {
                    id: "item.info".into(),
                    icon: "library-info".into(),
                    label: "Info".into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                }],
                reorder: Some(ReorderItem {
                    action: "item.reorder".into(),
                    group: "items".into(),
                    value: "mod-a".into(),
                }),
            },
            Control::Toolbar {
                text: "Selecione".into(),
                controls: vec![
                    Control::Button {
                        id: "batch.toggle".into(),
                        label: "Selecionar".into(),
                        enabled: true,
                        danger: false,
                        confirmation: None,
                    },
                    Control::ToolButton {
                        id: "mods.search.toggle".into(),
                        icon: "search".into(),
                        label: "Buscar".into(),
                        active: false,
                        enabled: true,
                    },
                ],
            },
            Control::MediaGrid {
                items: vec![MediaCard {
                    id: "card.1".into(),
                    title: "Mod".into(),
                    subtitle: "Author · 1.0".into(),
                    meta: "12 downloads".into(),
                    summary: "Summary".into(),
                    image_url: Some("https://media.nexusmods.com/a.jpg".into()),
                    badge: None,
                    loading: false,
                    enabled: true,
                }],
            },
            Control::RadioGroup {
                id: "main_file".into(),
                label: "Main file".into(),
                value: "1".into(),
                choices: vec![RadioChoice {
                    value: "1".into(),
                    label: "Primary".into(),
                    detail: "1.0 · 44 KB".into(),
                    enabled: true,
                }],
                enabled: true,
            },
            Control::LogViewer {
                text: "line 1\nError line".into(),
                copy_label: "Copy".into(),
                more_id: None,
                more_label: None,
                empty_text: "No logs".into(),
                actions: vec![Control::Button {
                    id: "logs.latest".into(),
                    label: "Latest".into(),
                    enabled: true,
                    danger: false,
                    confirmation: None,
                }],
            },
        ]);
        validate(&v).unwrap();
        let mut oversized_callout = v.clone();
        oversized_callout.categories[0].sections[0]
            .controls
            .push(Control::Callout {
                icon: "connection-chainLinked".into(),
                title: "Muitos itens".into(),
                subtitle: String::new(),
                items: (0..9)
                    .map(|i| CalloutItem {
                        icon: String::new(),
                        title: format!("Item {i}"),
                        text: String::new(),
                    })
                    .collect(),
                actions: Vec::new(),
            });
        assert!(validate(&oversized_callout).is_err());
        let mut selected = v.clone();
        selected.select_category = Some("downloads".into());
        validate(&selected).unwrap();
        selected.select_category = Some("Bad Category!".into());
        assert!(validate(&selected).is_err());
        v.refresh_ms = Some(50);
        assert!(validate(&v).is_err());
    }

    #[test]
    fn optional_numbers_step_by_one_unless_the_service_says_otherwise() {
        let field = |extra: &str| {
            let json = format!(r#"{{"kind":"optional-number-field","id":"rate","value":5000,"min":1000,"max":9000{extra},"placeholder":""}}"#);
            let mut view = sample();
            view.categories[0].sections[0].controls = vec![serde_json::from_str(&json).unwrap()];
            (validate(&view).is_ok(), serde_json::to_string(&view).unwrap())
        };
        let (valid, json) = field("");
        assert!(valid && !json.contains("\"step\""));
        let (valid, json) = field(r#","step":1000"#);
        assert!(valid && json.contains("\"step\":1000"));
        assert!(!field(r#","step":0"#).0);
        assert!(!field(r#","step":8001"#).0);
    }

    #[test]
    fn embedded_images_accept_only_png_and_jpeg_within_the_limit() {
        let check = |url: &str| {
            let mut view = sample();
            view.categories[0].sections[0].controls = vec![Control::MediaHero {
                title: "Clip".into(),
                subtitle: String::new(),
                hint: String::new(),
                image_url: Some(url.into()),
                actions: Vec::new(),
            }];
            validate(&view)
        };
        for accepted in [
            "https://example.com/a.jpg",
            "data:image/png;base64,AAAA",
            "data:image/jpeg;base64,AAAA",
        ] {
            check(accepted).unwrap();
        }
        for refused in [
            "data:image/svg+xml;base64,AAAA",
            "data:text/html;base64,AAAA",
            "file:///tmp/a.jpg",
        ] {
            assert!(check(refused).is_err(), "{refused}");
        }
        let oversized = format!("data:image/jpeg;base64,{}", "A".repeat(512 * 1024));
        assert!(check(&oversized).is_err());
    }
}
