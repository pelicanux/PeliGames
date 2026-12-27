//! Allowlisted, typed diagnostic settings; no arbitrary configuration dumps.
use super::privacy::select;
use serde_json::{json, Value};
pub(super) fn advanced(value: &Value) -> Value {
    let mut out = select(
        value,
        &[
            "schema_version",
            "overlay_enabled",
            "background_fps",
            "mangohud_enabled",
            "mangohud_fps_limit",
            "launch_backend",
        ],
    );
    // Integration payloads are opaque and may contain private values. Report only
    // bounded identifiers and activation metadata, never arbitrary module data.
    out["addons"] = value["addon_launch"].as_object().into_iter().flatten()
        .take(16).filter(|(id, _)| peligames_addon_kit::manifest::identifier(id).is_ok())
        .map(|(id, settings)| {
            let group=settings["group"].as_str().filter(|value| ["mods","frame-generation","captures"].contains(value));
            (id.clone(),json!({"enabled":settings["enabled"].as_bool(),"group":group}))
        })
        .collect::<serde_json::Map<String, Value>>().into();
    out["gamescope"] = select(
        &value["gamescope"],
        &[
            "enable_upscaling",
            "enable_limiter",
            "force_grab_cursor",
            "hdr",
            "adaptive_sync",
            "width",
            "height",
            "output_width",
            "output_height",
            "fps",
            "fps_unfocused",
            "filter",
            "window_type",
        ],
    );
    let catalog: Value =
        serde_json::from_str(include_str!("../../config/advancedOptions.json"))
            .unwrap_or_default();
    let mut flags = serde_json::Map::new();
    let mut values = serde_json::Map::new();
    for option in catalog.as_array().into_iter().flatten() {
        let Some(id) = option["id"].as_str() else {
            continue;
        };
        if let Some(flag) = value["options"][id].as_bool() {
            flags.insert(id.into(), flag.into());
        }
        if let Some(text) = value["option_values"][id].as_str() {
            let known = option["choices"]
                .as_array()
                .is_some_and(|choices| choices.iter().any(|c| c["value"].as_str() == Some(text)));
            if known || (option.get("min").is_some() && text.parse::<u32>().is_ok()) {
                values.insert(id.into(), text.into());
            }
        }
    }
    out["options"] = flags.into();
    out["option_values"] = values.into();
    out["custom_arguments_present"] = json!(value["launch_options"]
        .as_str()
        .is_some_and(|s| !s.is_empty()));
    out["custom_wrappers"] = json!(value["wrappers"].as_array().map_or(0, |a| a.len()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn advanced_report_excludes_free_arguments_sources_and_unknown_options() {
        let value = json!({"overlay_enabled":true,"launch_options":"--password hidden", "wrappers":[{"program":"/home/Alice/wrapper", "arguments":"token=hidden"}],"gamescope":{"fps":60,"additional_options":"secret"},"options":{"unknown_secret":true,"wayland":true},"option_values":{"unknown":"hidden"}});
        let out = advanced(&value).to_string();
        assert!(out.contains("overlay_enabled"));
        assert!(out.contains("60"));
        for value in ["Alice", "hidden", "secret", "additional_options", "program"] {
            assert!(!out.contains(value), "{out}");
        }
    }
    #[test]
    fn integration_reports_include_activation_but_never_opaque_module_payloads() {
        let value=json!({"addon_launch":{"fixture":{"enabled":true,"group":"frame-generation","data":{"token":"private-secret","username":"Alice"}},"malformed":{"enabled":"private-secret","group":{"token":"private-secret"}}}});
        let output=advanced(&value);
        assert_eq!(output["addons"]["fixture"],json!({"enabled":true,"group":"frame-generation"}));
        let text=output.to_string();
        assert!(!text.contains("private-secret")&&!text.contains("Alice")&&!text.contains("token"));
    }
}
