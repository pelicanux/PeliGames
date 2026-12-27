use peligames_addon_kit::{
    manifest::Manifest,
    native_ui::{Category, Control, Request, Section, View},
    protocol::{RpcError, ServiceCall},
    service::serve,
};
use serde_json::{json, Value};
use std::io;

fn main() -> io::Result<()> {
    let manifest: Manifest = serde_json::from_str(include_str!("../../manifest.json"))
        .expect("valid bundled example manifest");
    serve(
        io::stdin().lock(),
        io::stdout().lock(),
        &manifest,
        |method, params| match method {
            "native.view" => call::<Request>(params).map(|request| json!(view(&request))),
            "echo" => call::<Value>(params),
            _ => Err(RpcError {
                code: -32601,
                message: "Method not found".into(),
            }),
        },
    )
}

fn call<T: serde::de::DeserializeOwned>(params: Value) -> Result<T, RpcError> {
    serde_json::from_value::<ServiceCall<T>>(params)
        .map(|call| call.request)
        .map_err(|_| RpcError {
            code: -32602,
            message: "Invalid service call".into(),
        })
}

/// The launcher draws this screen; add controls with an `id` and answer `native.action`.
fn view(request: &Request) -> View {
    View {
        title: "Example add-on".into(),
        categories: vec![Category {
            id: "main".into(),
            label: "Example".into(),
            icon: "settings".into(),
            hint: String::new(),
            enabled: true,
            hide_header: false,
            sections: vec![Section {
                controls: vec![Control::Row {
                    label: "Interface language".into(),
                    text: request.context.language.clone(),
                    controls: Vec::new(),
                }],
                ..Default::default()
            }],
        }],
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_example_view_follows_the_contract() {
        let request: Request = serde_json::from_value(json!({
            "context": {"language": "en", "directory": null, "native_game": false},
            "action": null,
        }))
        .unwrap();
        peligames_addon_kit::native_ui::validate(&view(&request)).unwrap();
    }
}
