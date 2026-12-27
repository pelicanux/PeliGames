//! What the add-on shows, and what changes when someone uses a control.
use crate::{settings::Settings, text::Text};
use peligames_addon_kit::native_ui::{Action, Category, Choice, Control, Section, View};

/// Each style has a `style_` and a `message_` text in `ui/locales/`.
pub const STYLES: [&str; 2] = ["casual", "formal"];

pub fn view(title: &str, text: &Text, settings: &Settings) -> View {
    let choices = STYLES.map(|style| Choice {
        value: style.into(),
        label: text.get(&format!("style_{style}")),
    });
    View {
        title: title.into(),
        categories: vec![Category {
            id: "greeting".into(),
            label: text.get("tab"),
            icon: "settings".into(),
            hint: String::new(),
            enabled: true,
            hide_header: false,
            sections: vec![Section {
                controls: vec![
                    Control::Select {
                        id: "style".into(),
                        label: text.get("style"),
                        value: settings.style.clone(),
                        choices: choices.into(),
                        enabled: true,
                    },
                    Control::Text {
                        label: String::new(),
                        text: text.get(&format!("message_{}", settings.style)),
                    },
                ],
                ..Default::default()
            }],
        }],
        ..Default::default()
    }
}

/// Returns the settings after the change; `action.id` is the `id` of the control that was used.
pub fn action(text: &Text, mut settings: Settings, action: Action) -> Result<Settings, String> {
    let value = action.value.unwrap_or_default();
    match action.id.as_str() {
        "style" if STYLES.contains(&value.as_str()) => settings.style = value,
        _ => return Err(text.get("unknown_action")),
    }
    Ok(settings)
}
