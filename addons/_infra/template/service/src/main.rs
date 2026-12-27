//! Talks to PeliGames over stdin and stdout. To print something for yourself, use `eprintln!`.
mod screen;
mod settings;
mod text;

use peligames_addon_kit::{
    manifest::Manifest,
    native_ui::{validate, Request},
    protocol::{RpcError, ServiceCall},
    service::serve,
};
use serde_json::Value;
use settings::Settings;
use std::io;
use text::Text;

fn main() -> io::Result<()> {
    let manifest: Manifest =
        serde_json::from_str(include_str!("../../manifest.json")).expect("valid manifest.json");
    serve(
        io::stdin().lock(),
        io::stdout().lock(),
        &manifest,
        |method, params| answer(&manifest.name, method, params),
    )
}

fn answer(title: &str, method: &str, params: Value) -> Result<Value, RpcError> {
    if !["native.view", "native.action"].contains(&method) {
        return Err(RpcError {
            code: -32601,
            message: format!("Method not found: {method}"),
        });
    }
    let call: ServiceCall<Request> =
        serde_json::from_value(params).map_err(|error| failure(error.to_string()))?;
    // The folder PeliGames reserves for what this add-on saves.
    let folder = call.host.component_directory;
    let text = Text::new(&call.request.context.language);

    if method == "native.action" {
        let action = call
            .request
            .action
            .ok_or_else(|| failure("Missing action"))?;
        let settings = Settings::load(&folder).map_err(failure)?;
        screen::action(&text, settings, action)
            .and_then(|changed| changed.save(&folder))
            .map_err(failure)?;
        // PeliGames asks for the screen again after every action.
        return Ok(Value::Null);
    }

    let settings = Settings::load(&folder).map_err(failure)?;
    let view = screen::view(title, &text, &settings);
    validate(&view).map_err(failure)?;
    serde_json::to_value(view).map_err(|error| failure(error.to_string()))
}

/// PeliGames shows this message to the person using the add-on.
fn failure(message: impl Into<String>) -> RpcError {
    RpcError {
        code: -32000,
        message: message.into(),
    }
}

#[cfg(test)]
mod tests;
