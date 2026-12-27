//! GPUI entry point for the existing Mochizuki backend.
mod game_view;
mod launch;
mod lumenite_copy;
mod setup;

use super::{bounded, encode, error, game, runtime, RpcError, Service, Value};
use peligames_addon_kit::native_ui::{self as ui, Category, Choice, Control, Section, View};
use serde_json::json;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

const TITLE: &str = "DLSSNR · Mochizuki";

#[derive(Default)]
pub(super) struct State {
    latest: Arc<Mutex<Option<String>>>,
    setup: Arc<Mutex<BTreeMap<Option<String>, setup::Wizard>>>,
    games: Arc<Mutex<BTreeMap<PathBuf, game_view::Draft>>>,
}

struct Text(BTreeMap<String, String>);

impl Text {
    fn new(language: &str) -> Self {
        let source = if language.starts_with("pt") {
            include_str!("../../ui/locales/pt-BR.json")
        } else {
            include_str!("../../ui/locales/en.json")
        };
        Self(serde_json::from_str(source).expect("bundled DLSSNR translations"))
    }

    fn get(&self, key: &str) -> String {
        self.0.get(key).cloned().unwrap_or_else(|| key.into())
    }
}

pub(super) fn view(
    service: &Service,
    root: &Path,
    request: ui::Request,
) -> Result<Value, RpcError> {
    let context = request.context;
    let t = Text::new(&context.language);
    if context.overview {
        let view = View {
            title: TITLE.into(),
            categories: game_view::overview(service, root, &t, &context)?
                .into_iter()
                .collect(),
            ..Default::default()
        };
        ui::validate(&view).map_err(error)?;
        return encode(view);
    }
    let paths = runtime::state(root).map_err(error)?;
    let latest = service
        .native
        .latest
        .lock()
        .map_err(|_| error("DLSSNR state unavailable"))?;
    let mut categories = Vec::new();
    let game_scope = context.game_id.is_some() || context.directory.is_some();
    if game_scope {
        if setup::configured(&paths) {
            categories.extend(game_view::categories(service, root, &t, &context)?);
        } else {
            categories.extend(game_view::locked_categories(&t));
        }
    }
    categories.push(setup::management(
        service,
        root,
        &t,
        &paths,
        latest.as_deref(),
        &context,
    )?);
    categories.push(category(
        &t,
        "support",
        "support",
        "library-info",
        "support_hint",
        vec![Control::Link {
            label: t.get("report"),
            url: "https://github.com/pelicanux/PeliGames/issues".into(),
        }],
    ));
    let view = View {
        title: TITLE.into(),
        categories,
        ..Default::default()
    };
    ui::validate(&view).map_err(error)?;
    encode(view)
}

pub(super) fn action(
    service: &Service,
    root: PathBuf,
    request: ui::Request,
) -> Result<Value, RpcError> {
    let action = request
        .action
        .ok_or_else(|| error("Missing DLSSNR action"))?;
    let t = Text::new(&request.context.language);
    if request.context.running
        && !matches!(
            action.id.as_str(),
            game_view::REMOVE_CANCEL | game_view::REMOVE_DISMISS | setup::CLOSE
        )
    {
        return Err(error(t.get("running")));
    }
    service.jobs.idle()?;
    let value = action.value.unwrap_or_default();
    if let Some(result) = setup::action(service, &root, &request.context, &t, &action.id, &value)? {
        return Ok(result);
    }
    match action.id.as_str() {
        "runtime.download.primary" => service.dispatch("runtime.download", root, Value::Null),
        "runtime.remove" => service.dispatch("runtime.remove", root, Value::Null),
        "runtime.import" => {
            if value.is_empty() {
                return Err(error("Missing file selection"));
            }
            service.dispatch(&action.id, root, json!({"path": value}))
        }
        "runtime.check" => {
            let latest = service.native.latest.clone();
            let id = service.jobs.start(&service.runtime, move |_| async move {
                let version = runtime::latest().await.map_err(bounded)?;
                *latest.lock().map_err(|_| "DLSSNR state unavailable")? = Some(version);
                Ok(Value::Null)
            })?;
            Ok(json!({"job": id}))
        }
        lumenite_copy::REMOVE => {
            lumenite_copy::remove(&root)?;
            Ok(Value::Null)
        }
        _ => {
            if !setup::configured(&runtime::state(&root).map_err(error)?) {
                return Err(error(t.get("setup_required")));
            }
            game_view::action(service, root, request.context, &t, &action.id, value)
        }
    }
}

fn category(
    t: &Text,
    id: &str,
    key: &str,
    icon: &str,
    hint: &str,
    controls: Vec<Control>,
) -> Category {
    Category {
        id: id.into(),
        label: t.get(key),
        icon: icon.into(),
        hint: t.get(hint),
        enabled: true,
        hide_header: false,
        sections: vec![Section {
            controls,
            ..Default::default()
        }],
    }
}

fn text(label: String, text: String) -> Control {
    Control::Text { label, text }
}

fn button(t: &Text, id: &str, key: &str, enabled: bool, confirmation: Option<&str>) -> Control {
    Control::Button {
        id: id.into(),
        label: t.get(key),
        enabled,
        danger: confirmation.is_some(),
        confirmation: confirmation.map(|key| t.get(key)),
    }
}

fn choice(value: &str, label: String) -> Choice {
    Choice {
        value: value.into(),
        label,
    }
}

fn row(label: String, control: Control) -> Control {
    row_with_hint(label, String::new(), vec![control])
}

fn row_with_hint(label: String, hint: String, controls: Vec<Control>) -> Control {
    Control::SettingRow {
        label,
        hint,
        reorder: None,
        marker: None,
        icon: String::new(),
        controls,
    }
}
