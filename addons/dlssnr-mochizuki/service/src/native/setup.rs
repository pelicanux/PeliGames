//! Shared backend management and inline model setup.
use super::{
    bounded, button, category, error, lumenite_copy, row_with_hint, runtime, Category, Control,
    RpcError, Service, Text, Value,
};
use peligames_addon_kit::{
    native_ui::{ChoiceFile, Context, RadioChoice, StatusTone},
    protocol::TransferProgress,
};
use serde_json::json;
use std::path::{Path, PathBuf};

const OPEN: &str = "model.setup.open";
pub(super) const CLOSE: &str = "model.setup.close";
const SOURCE: &str = "model.setup.source";
const PICK_BIN: &str = "model.setup.pick.bin";
const PICK_DLL: &str = "model.setup.pick.dll";
const BIN_EXTENSIONS: &[&str] = &["bin"];
const DLL_EXTENSIONS: &[&str] = &["dll", "zip"];
const CONTINUE: &str = "model.setup.continue.primary";
const CACHE: &str = "runtime.cache.clear";

#[derive(Clone, Default)]
pub(super) struct Wizard {
    extract: bool,
    dll: Option<PathBuf>,
    bin: Option<PathBuf>,
}

impl Wizard {
    fn selected<'a>(&'a self, cached: &'a [(String, PathBuf)]) -> Option<&'a Path> {
        if self.extract {
            self.dll.as_deref()
        } else {
            self.bin
                .as_deref()
                .or_else(|| cached.first().map(|(_, path)| path.as_path()))
        }
    }
}

pub(super) fn management(
    service: &Service,
    root: &Path,
    t: &Text,
    state: &runtime::State,
    latest: Option<&str>,
    context: &Context,
) -> Result<Category, RpcError> {
    let blocked = context.running;
    let wizard = service
        .native
        .setup
        .lock()
        .map_err(|_| error("DLSSNR setup unavailable"))?
        .get(&context.game_id)
        .cloned();
    if let Some(wizard) = wizard {
        let mut entry = category(
            t,
            "management",
            "manage",
            "settings",
            "next_model_hint",
            wizard_controls(
                t,
                state,
                latest,
                context,
                &wizard,
                &runtime::cached_models(root),
            ),
        );
        entry.hide_header = true;
        return Ok(entry);
    }
    if !configured(state) {
        return Ok(category(
            t,
            "management",
            "manage",
            "settings",
            "manage_backend_hint",
            vec![Control::StatusCard {
                icon: "mango-graphics".into(),
                tone: StatusTone::Accent,
                title: t.get("setup_required"),
                subtitle: t.get("setup_required_hint"),
                body: Vec::new(),
                actions: vec![button(t, OPEN, "configure", !blocked, None)],
            }],
        ));
    }
    let (badge, detail, success) = status(t, state, latest);
    let rows = vec![
        Control::StatusStrip {
            badge,
            detail,
            success,
            actions: vec![action_button(
                t,
                "runtime.check",
                "check",
                "repair",
                !blocked,
                None,
            )],
        },
        row(
            t,
            "backend_files",
            "backend_ready",
            if latest.is_some() && available_update(state, latest) {
                vec![action_button(
                    t,
                    "runtime.download.primary",
                    "update",
                    "download",
                    !blocked,
                    None,
                )]
            } else {
                Vec::new()
            },
        ),
        row(
            t,
            "local_backend",
            "local_backend_hint",
            vec![picker(t, "runtime.import", "import", true, &[], !blocked)],
        ),
        row(t, "component_folder", "component_hint", folder(t, state)),
        lumenite_copy::control(t, root, !blocked),
        row(
            t,
            "remove_local",
            "remove_local_hint",
            vec![action_button(
                t,
                "runtime.remove",
                "remove",
                "hub-trash",
                !blocked,
                Some("remove_hint"),
            )],
        ),
    ];
    Ok(category(
        t,
        "management",
        "manage",
        "settings",
        "manage_backend_hint",
        vec![
            Control::FormCard {
                heading: Box::new(heading(
                    "mango-graphics",
                    "DLSSNR-AMD".into(),
                    "RDNA 4 · RX 9000".into(),
                )),
                badge: String::new(),
                body: rows,
            },
            row(
                t,
                "next_model",
                "next_model_hint",
                vec![
                    action_button(t, OPEN, "reconfigure", "repair", !blocked, None),
                    action_button(
                        t,
                        CACHE,
                        "clear_cache",
                        "hub-trash",
                        !blocked,
                        Some("clear_cache_hint"),
                    ),
                ],
            ),
        ],
    ))
}

pub(super) fn configured(state: &runtime::State) -> bool {
    state.ready && state.models
}

fn wizard_controls(
    t: &Text,
    state: &runtime::State,
    latest: Option<&str>,
    context: &Context,
    wizard: &Wizard,
    cached: &[(String, PathBuf)],
) -> Vec<Control> {
    let blocked = context.running;
    let mut controls = vec![Control::IconHeading {
        icon: "sliders".into(),
        title: t.get("setup_title"),
        subtitle: String::new(),
        actions: vec![action_button(t, CLOSE, "back", "hub-left", true, None)],
    }];
    if !context.graphics_devices.is_empty() {
        controls.push(note(
            "details-chip",
            format!(
                "{} · {}",
                t.get("detected_gpu"),
                context.graphics_devices.join(" · ")
            ),
        ));
    }
    controls.push(note("", t.get("backend_explainer")));
    let (label, enabled, icon) =
        if state.ready && !(latest.is_some() && available_update(state, latest)) {
            let (badge, _, _) = status(t, state, latest);
            (
                format!(
                    "{badge} · {}",
                    state.current.as_deref().unwrap_or("DLSSNR-AMD")
                ),
                false,
                "connection-check",
            )
        } else {
            (
                t.get(if state.ready { "update" } else { "download" }),
                !blocked,
                "download",
            )
        };
    controls.push(Control::Split {
        left: vec![Control::LabeledButton {
            id: "runtime.download.primary".into(),
            label,
            icon: icon.into(),
            enabled,
            danger: false,
            quiet: false,
            stretch: true,
            confirmation: None,
        }],
        right: vec![picker(
            t,
            "runtime.import",
            "local_files",
            true,
            &[],
            !blocked,
        )],
        left_percent: 50,
    });
    if Path::new(&state.directory).is_dir() {
        controls.push(Control::Path {
            label: String::new(),
            path: state.directory.clone().into(),
        });
    } else {
        controls.push(Control::Row {
            label: t.get("component_folder"),
            text: state.directory.clone(),
            controls: Vec::new(),
        });
    }
    let model = vec![
        note("", t.get("dll_notice")),
        Control::ChoiceCards {
            id: SOURCE.into(),
            icons: vec!["backend-model-bin".into(), "menu-document".into()],
            pickers: [(PICK_BIN, BIN_EXTENSIONS), (PICK_DLL, DLL_EXTENSIONS)]
                .into_iter()
                .map(|(id, extensions)| ChoiceFile {
                    id: id.into(),
                    extensions: extensions.iter().map(|ext| ext.to_string()).collect(),
                })
                .collect(),
            value: if wizard.extract { "dll" } else { "bin" }.into(),
            enabled: state.ready && !blocked,
            choices: vec![
                RadioChoice {
                    value: "bin".into(),
                    label: t.get("existing_model"),
                    detail: if let Some(file) = wizard.bin.as_deref().and_then(Path::file_name) {
                        file.to_string_lossy().into_owned()
                    } else if cached.is_empty() {
                        t.get("choose_bin_hint")
                    } else {
                        let paths = cached
                            .iter()
                            .map(|(bits, _)| format!("{bits} {}", t.get("bits")))
                            .collect::<Vec<_>>()
                            .join(" · ");
                        format!("{} · {paths}", t.get("cache_found"))
                    },
                    enabled: true,
                },
                RadioChoice {
                    value: "dll".into(),
                    label: t.get("extract_dll"),
                    detail: wizard.dll.as_deref().and_then(Path::file_name).map_or_else(
                        || t.get("extract_dll_hint"),
                        |file| file.to_string_lossy().into_owned(),
                    ),
                    enabled: true,
                },
            ],
        },
    ];
    controls.push(Control::FormCard {
        heading: Box::new(heading("menu-cube", t.get("model_source"), String::new())),
        badge: String::new(),
        body: model,
    });
    controls.push(button(
        t,
        CONTINUE,
        "continue",
        state.ready && !blocked && wizard.selected(cached).is_some(),
        None,
    ));
    controls
}

fn available_update(state: &runtime::State, latest: Option<&str>) -> bool {
    !state.ready
        || latest.is_none_or(|latest| {
            state
                .current
                .as_deref()
                .is_none_or(|local| !same_version(local, latest))
        })
}

fn same_version(left: &str, right: &str) -> bool {
    fn normalize(version: &str) -> &str {
        let version = version.trim().trim_start_matches('v');
        version.strip_suffix("-rdna4").unwrap_or(version)
    }
    normalize(left) == normalize(right)
}

fn status(t: &Text, state: &runtime::State, latest: Option<&str>) -> (String, String, bool) {
    let version = state.current.as_deref().unwrap_or("—");
    let detail = format!("{} {version}", t.get("installed_version"));
    match latest {
        Some(latest) if same_version(version, latest) => (t.get("up_to_date"), detail, true),
        Some(latest) => (
            t.get("update_available"),
            format!("{detail} · {latest}"),
            false,
        ),
        None => (t.get("installed"), detail, false),
    }
}

fn action_button(
    t: &Text,
    id: &str,
    key: &str,
    icon: &str,
    enabled: bool,
    confirmation: Option<&str>,
) -> Control {
    Control::LabeledButton {
        id: id.into(),
        label: t.get(key),
        icon: icon.into(),
        enabled,
        danger: id == "runtime.remove",
        quiet: matches!(id, "runtime.check" | "runtime.remove" | CACHE),
        stretch: false,
        confirmation: confirmation.map(|key| t.get(key)),
    }
}

fn heading(icon: &str, title: String, subtitle: String) -> Control {
    Control::IconHeading {
        icon: icon.into(),
        title,
        subtitle,
        actions: Vec::new(),
    }
}

fn note(icon: &str, text: String) -> Control {
    Control::AccentNote {
        icon: icon.into(),
        text,
    }
}

fn folder(t: &Text, state: &runtime::State) -> Vec<Control> {
    if Path::new(&state.directory).is_dir() {
        vec![Control::FolderButton {
            label: t.get("open"),
            path: state.directory.clone().into(),
        }]
    } else {
        Vec::new()
    }
}

fn picker(
    t: &Text,
    id: &str,
    key: &str,
    directory: bool,
    extensions: &[&str],
    enabled: bool,
) -> Control {
    Control::FilePicker {
        id: id.into(),
        label: t.get(key),
        hint: String::new(),
        extensions: extensions.iter().map(|ext| ext.to_string()).collect(),
        directory,
        enabled,
    }
}

fn row(t: &Text, key: &str, hint: &str, controls: Vec<Control>) -> Control {
    row_with_hint(t.get(key), t.get(hint), controls)
}

pub(super) fn action(
    service: &Service,
    root: &Path,
    context: &Context,
    t: &Text,
    id: &str,
    value: &str,
) -> Result<Option<Value>, RpcError> {
    if !matches!(id, OPEN | CLOSE | PICK_BIN | PICK_DLL | CONTINUE | CACHE) {
        return Ok(None);
    }
    if id == CACHE {
        return Ok(Some(json!({"clear_game_info_cache": true})));
    }
    let key = context.game_id.clone();
    let state = service.native.setup.clone();
    let mut drafts = state
        .lock()
        .map_err(|_| error("DLSSNR setup unavailable"))?;
    if id == OPEN {
        drafts.insert(key, Wizard::default());
        return Ok(Some(Value::Null));
    }
    if id == CLOSE {
        drafts.remove(&key);
        return Ok(Some(Value::Null));
    }
    let wizard = drafts
        .get_mut(&key)
        .ok_or_else(|| error(t.get("setup_open_first")))?;
    if matches!(id, PICK_BIN | PICK_DLL) {
        let path = PathBuf::from(value);
        let extract = id == PICK_DLL;
        let extensions = if extract {
            DLL_EXTENSIONS
        } else {
            BIN_EXTENSIONS
        };
        if !path.is_absolute()
            || !path.is_file()
            || !path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    extensions
                        .iter()
                        .any(|allowed| ext.eq_ignore_ascii_case(allowed))
                })
        {
            return Err(error(t.get("setup_invalid_file")));
        }
        wizard.extract = extract;
        if extract {
            wizard.dll = Some(path);
        } else {
            wizard.bin = Some(path);
        }
    } else {
        if !runtime::state(root).map_err(error)?.ready {
            return Err(error(t.get("missing_architecture")));
        }
        let cached = runtime::cached_models(root);
        let selected = wizard
            .selected(&cached)
            .ok_or_else(|| error(t.get("setup_invalid_file")))?
            .to_owned();
        let extract = wizard.extract;
        drop(drafts);
        let root = root.to_owned();
        let job = service
            .jobs
            .start(&service.runtime, move |progress| async move {
                progress(TransferProgress {
                    phase: if extract {
                        "extracting-model"
                    } else {
                        "importing-model"
                    },
                    ..Default::default()
                });
                tokio::task::spawn_blocking(move || {
                    let result = if extract {
                        runtime::extract(&root, &selected)
                    } else {
                        runtime::import_models(&root, &selected)
                    }
                    .map_err(bounded)?;
                    if !result.models {
                        return Err("The backend did not produce the required model".into());
                    }
                    state
                        .lock()
                        .map_err(|_| "DLSSNR setup unavailable")?
                        .remove(&key);
                    Ok(Value::Null)
                })
                .await
                .map_err(|e| e.to_string())?
            })?;
        return Ok(Some(json!({"job": job})));
    }
    Ok(Some(Value::Null))
}
