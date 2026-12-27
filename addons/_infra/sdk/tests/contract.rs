//! Compares the format that add-ons and launcher exchange with the one recorded in
//! `contract.json`, so that it never changes by accident. See `docs/compatibility.md`.
mod common;

use common::{entries, error, expected, fields, kinds};
use peligames_addon_kit::{
    manifest::{
        self, Capability, Category as StoreCategory, Contribution, Entrypoints, Manifest, Target,
    },
    native_ui::*,
    protocol::{Initialize, LaunchContext, Response, RpcError, ServiceCall, ServiceContext},
    storefront::{Link, Presentation, Release, Screenshot},
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Map, Value};
use std::path::Path;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/contract.json");
const RECORD: &str = "cargo test --test contract -- --ignored";

/// Each field with its type, and what is assumed when an optional one is absent.
fn describe<T: DeserializeOwned + Serialize>(example: &Value) -> Value {
    let (required, optional) = fields::<T>(example);
    let mut smallest = example.clone();
    let object = smallest.as_object_mut().unwrap();
    object.retain(|name, _| !optional.contains(name));
    let assumed = serde_json::from_value::<T>(smallest)
        .unwrap_or_else(|error| panic!("{}: {error}", std::any::type_name::<T>()));
    let assumed = serde_json::to_value(assumed).unwrap();
    let kind = |name: &str| {
        let mut wrong = example.clone();
        wrong[name] = json!({"?": 0});
        match serde_json::from_value::<T>(wrong)
            .err()
            .map(|error| error.to_string())
        {
            None => "any value".into(),
            Some(error) if error.starts_with("unknown variant") => "one of its values".into(),
            Some(error) => match error.split_once("expected ") {
                Some((_, kind)) => kind.to_owned(),
                None => error,
            },
        }
    };
    let required = required
        .iter()
        .map(|name| (name, format!("required: {}", kind(name))));
    let optional = optional.iter().map(|name| {
        let absent = assumed.get(name).map_or("omitted".into(), Value::to_string);
        (name, format!("optional, {absent}: {}", kind(name)))
    });
    let all: Map<String, Value> = required
        .chain(optional)
        .map(|(name, text)| (name.clone(), text.into()))
        .collect();
    all.into()
}

fn values<T: DeserializeOwned>() -> Value {
    json!(expected(&error::<T>(json!("?"))))
}

/// What the launcher reads from an add-on. Additions keep existing add-ons working.
fn received() -> Value {
    let entries = entries(include_str!("../../docs/controls.md"));
    let example = |name: &str| entries[name].example.clone().unwrap();
    let mut types = Map::new();
    macro_rules! documented {
        ($($name:ident),* $(,)?) => {
            $(types.insert(stringify!($name).into(),
                describe::<$name>(&example(stringify!($name))));)*
        };
    }
    documented!(
        View,
        Category,
        Section,
        Subpage,
        Choice,
        RadioChoice,
        ChoiceFile,
        ActionTile,
        CalloutItem,
        StatusItem,
        DisclosureCard,
        MediaCard,
        ReorderItem,
        Comparison,
        ComparisonMetric,
        PreviewFrame,
        PreviewLine,
        PreviewStyle,
        PaletteChoice
    );
    macro_rules! more {
        ($($name:ident: $example:expr),* $(,)?) => {
            $(types.insert(stringify!($name).into(), describe::<$name>(&$example));)*
        };
    }
    let manifest: Value =
        serde_json::from_str(include_str!("../../template/manifest.json")).unwrap();
    let publishing = include_str!("../../docs/publishing.md");
    let (_, page) = publishing.split_once("```json\n").unwrap();
    let page: Value = serde_json::from_str(page.split_once("\n```").unwrap().0).unwrap();
    more!(
        Contribution: manifest["contributions"][0],
        Entrypoints: manifest["entrypoints"],
        Manifest: manifest,
        Presentation: page,
        Screenshot: json!({"image": "glyph:folder", "caption": {}}),
        Link: page["links"][0],
        Release: page["changes"][0],
        Descriptor: json!({"schema_version": 1}),
        Initialize: json!({"host_api": 1, "addon_id": "a", "addon_version": "1.0.0"}),
        Response: json!({"jsonrpc": "2.0", "id": 1, "result": 1}),
        RpcError: json!({"code": 1, "message": ""}),
    );
    let controls: Map<String, Value> = kinds()
        .into_iter()
        .map(|kind| {
            let fields = describe::<Control>(&example(&kind));
            (kind, fields)
        })
        .collect();
    json!({
        "controls": controls,
        "types": types,
        "values": {
            "Capability": values::<Capability>(),
            "StoreCategory": values::<StoreCategory>(),
            "RangePreview": values::<RangePreview>(),
            "RangeUnit": values::<RangeUnit>(),
            "StatusTone": values::<StatusTone>(),
            "SwitchStyle": values::<SwitchStyle>(),
            "Target": values::<Target>(),
        },
    })
}

/// What the launcher sends. Packages refuse fields that their kit did not know, except inside
/// `launch`, so nothing can be added here without a new minimum version.
fn sent() -> Value {
    let call = |context: Context, action| {
        serde_json::to_value(ServiceCall {
            host: ServiceContext {
                component_directory: "/components/example".into(),
            },
            request: Request { context, action },
        })
        .unwrap()
    };
    let minimal = Context {
        language: "en".into(),
        ..Default::default()
    };
    let complete = Context {
        language: "pt-BR".into(),
        directory: Some("/games/example".into()),
        native_game: true,
        running: true,
        overview: true,
        optiscaler_recommended: true,
        menu_shortcuts: [("menu".into(), "0x2D".into())].into(),
        graphics_devices: vec!["GPU".into()],
        game_id: Some("id".into()),
        game_name: Some("Example".into()),
        launcher: Some("steam".into()),
        app_id: Some("1".into()),
        prefix: Some("/prefix".into()),
        proton: Some("/proton".into()),
        executable: Some("/games/example/game.exe".into()),
        launch: Some(Launch {
            supported: true,
            selection: Some(Selection {
                enabled: true,
                data: json!({"any": 1}),
            }),
            directory: Some("/games/example".into()),
            flatpak: true,
            gamescope: true,
            monitoring: true,
            options: vec!["option".into()],
            competing: vec!["Other".into()],
            executable: Executable {
                bits: Some(64),
                windows: true,
            },
            graphics_devices: vec![GraphicsDevice {
                name: "GPU".into(),
                pci_address: "0000:01:00.0".into(),
            }],
            steam_libraries: vec!["/steam".into()],
        }),
    };
    let action = Action {
        id: "style".into(),
        value: Some("formal".into()),
    };
    json!({
        "native.view": call(minimal, None),
        "native.action": call(complete, Some(action)),
        "launch entrypoint": LaunchContext {
            component_directory: "/components/example".into(),
            settings: json!({"any": 1}),
            gamescope: true,
            monitoring: true,
            options: vec!["option".into()],
        },
    })
}

fn contract() -> Value {
    json!({
        "schema_version": manifest::FORMAT_VERSION,
        "host_api": manifest::HOST_API,
        "host_version": manifest::HOST_VERSION,
        "received": received(),
        "sent": sent(),
    })
}

/// Lists what changed, separating what add-ons already published would notice.
#[derive(Default)]
struct Changes {
    breaking: Vec<String>,
    additions: Vec<String>,
}
impl Changes {
    fn compare(&mut self, path: &str, old: &Value, new: &Value) {
        if let (Value::Object(old), Value::Object(new)) = (old, new) {
            for (name, value) in old {
                let path = format!("{path}/{name}");
                match new.get(name) {
                    Some(current) => self.compare(&path, value, current),
                    None => self.breaking.push(format!("removed {path}")),
                }
            }
            for (name, value) in new.iter().filter(|(name, _)| !old.contains_key(*name)) {
                self.add(&format!("{path}/{name}"), value);
            }
        } else if let (Value::Array(old), Value::Array(new)) = (old, new) {
            let has = |list: &[Value], item| list.contains(item);
            for item in old.iter().filter(|item| !has(new, item)) {
                self.breaking.push(format!("removed {path}: {item}"));
            }
            for item in new.iter().filter(|item| !has(old, item)) {
                self.add(&format!("{path}: {item}"), item);
            }
        } else if old != new {
            let change = format!("changed {path}: {old} is now {new}");
            if path == "/host_version" {
                self.additions.push(change);
            } else {
                self.breaking.push(change);
            }
        }
    }
    fn add(&mut self, path: &str, value: &Value) {
        let refused = path.starts_with("/sent/") && !path.contains("/launch/");
        let required = value
            .as_str()
            .is_some_and(|text| text.starts_with("required"));
        if refused || required {
            self.breaking.push(format!("added {path}"));
        } else {
            self.additions.push(format!("added {path}"));
        }
    }
}

#[test]
fn the_format_is_the_recorded_one() {
    let recorded = serde_json::from_str(include_str!("contract.json")).unwrap();
    let mut changes = Changes::default();
    changes.compare("", &recorded, &contract());
    let list = |items: &[String]| {
        items
            .iter()
            .map(|item| format!("\n  {item}"))
            .collect::<String>()
    };
    assert!(
        changes.breaking.is_empty(),
        "This breaks add-ons that people already use:{}\nSee docs/compatibility.md before going on.",
        list(&changes.breaking)
    );
    assert!(
        changes.additions.is_empty(),
        "New in the format:{}\nIf it is intended, follow docs/compatibility.md and record it with\n  {RECORD}",
        list(&changes.additions)
    );
}

/// Not a check: writes the current format in `contract.json`.
#[test]
#[ignore = "records the current format"]
fn record() {
    let text = serde_json::to_string_pretty(&contract()).unwrap();
    std::fs::write(FILE, text + "\n").unwrap();
}

#[test]
fn additions_and_breaking_changes_are_told_apart() {
    let old = json!({
        "received": {"text": {"label": "required: a string"}, "tones": ["a", "b"]},
        "sent": {"view": {"language": "en", "launch": {"flatpak": true}}},
    });
    let compare = |change: &dyn Fn(&mut Value)| {
        let mut new = old.clone();
        change(&mut new);
        let mut changes = Changes::default();
        changes.compare("", &old, &new);
        (changes.breaking.len(), changes.additions.len())
    };
    assert_eq!(compare(&|_| {}), (0, 0));
    assert_eq!(
        compare(&|v| v["received"]["text"]["hint"] = "optional, \"\": a string".into()),
        (0, 1)
    );
    assert_eq!(
        compare(&|v| v["received"]["new"] = json!({"label": "required: a string"})),
        (0, 1)
    );
    assert_eq!(
        compare(&|v| v["received"]["tones"] = json!(["a", "b", "c"])),
        (0, 1)
    );
    assert_eq!(
        compare(&|v| v["sent"]["view"]["launch"]["new"] = true.into()),
        (0, 1)
    );
    assert_eq!(
        compare(&|v| v["received"]["text"]["hint"] = "required: a string".into()),
        (1, 0)
    );
    assert_eq!(
        compare(&|v| v["received"]["text"]["label"] = "required: u8".into()),
        (1, 0)
    );
    assert_eq!(
        compare(&|v| v["received"]["tones"] = json!(["a", "c"])),
        (1, 1)
    );
    assert_eq!(compare(&|v| v["sent"]["view"]["new"] = true.into()), (1, 0));
    assert_eq!(
        compare(&|v| drop(
            v["sent"]["view"]
                .as_object_mut()
                .unwrap()
                .remove("language")
        )),
        (1, 0)
    );
}

/// The kit also works outside the repository, where the launcher's file does not exist.
#[test]
fn the_version_of_the_contract_is_the_one_the_launcher_offers() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../native/launch-runtime/src/host_version.rs");
    if let Ok(source) = std::fs::read_to_string(file) {
        assert!(
            source.contains(&format!("\"{}\"", manifest::HOST_VERSION)),
            "{source}"
        );
    }
}

/// Whatever the launcher sends has a line in the tables of the guide.
#[test]
fn the_context_is_documented() {
    let action = &sent()["native.action"]["request"]["context"];
    let guide = include_str!("../../docs/protocol.md");
    let launch = include_str!("../../docs/launch.md");
    for (page, fields) in [(guide, action), (launch, &action["launch"])] {
        for field in fields.as_object().unwrap().keys() {
            let row = |line: &str| line.starts_with('|') && line.contains(&format!("`{field}`"));
            assert!(page.lines().any(row), "{field}");
        }
    }
    let types = &received()["types"];
    let publishing = include_str!("../../docs/publishing.md");
    for (page, name) in [(guide, "Manifest"), (publishing, "Presentation")] {
        for field in types[name].as_object().unwrap().keys() {
            assert!(page.contains(&format!("`{field}`")), "{name}: {field}");
        }
    }
}
