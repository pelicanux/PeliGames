//! Tests of the pages, one module per screen.
mod catalog_pages;
mod copies;
mod download_queue;
mod game_pages;
mod log_page;
mod mod_list;

use super::*;
use crate::compat::paths;
use peligames_addon_kit::native_ui::View;
use serde_json::json;
use std::{fs, io::Write};

pub(super) fn fixture_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "peligames-nexus-native-{tag}-{}-{}",
        std::process::id(),
        uuid::Uuid::new_v4()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub(super) fn call_view(svc: &mut Service, host: &Value, ctx: &Value) -> View {
    let raw = svc
        .handle(
            "native.view",
            json!({
                "host": host,
                "request": { "context": ctx, "action": null }
            }),
        )
        .unwrap();
    let v: View = serde_json::from_value(raw).unwrap();
    ui::validate(&v).unwrap();
    v
}

pub(super) fn call_action(svc: &mut Service, host: &Value, ctx: &Value, id: &str, val: Option<&str>) {
    svc.handle(
        "native.action",
        json!({
            "host": host,
            "request": {
                "context": ctx,
                "action": { "id": id, "value": val }
            }
        }),
    )
    .unwrap();
}

/// Runs an action whose work continues in the background and returns its outcome.
pub(super) fn finish_job(svc: &mut Service, host: &Value, ctx: &Value, id: &str, val: &str) -> Value {
    let started = svc
        .handle(
            "native.action",
            json!({ "host": host, "request": { "context": ctx, "action": { "id": id, "value": val } } }),
        )
        .unwrap();
    let job = started["job"].as_u64().expect("background job");
    loop {
        let status = svc.handle("job.inspect", json!({ "id": job })).unwrap();
        if status["done"] == true {
            return status;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub(super) fn installed_rows(view: &View) -> Vec<(String, String, Option<ui::ReorderItem>)> {
    let Some(ui::Control::Split { left, .. }) = view.categories[0].sections[0].controls.first() else {
        panic!("mods dashboard expected");
    };
    left.iter()
        .find_map(|control| match control {
            ui::Control::ScrollList { items, .. } => Some(items),
            _ => None,
        })
        .unwrap()
        .iter()
        .filter_map(|item| match item {
            ui::Control::Item { badge, title, reorder, .. } => {
                Some((badge.clone().unwrap(), title.clone(), reorder.clone()))
            }
            _ => None,
        })
        .collect()
}
