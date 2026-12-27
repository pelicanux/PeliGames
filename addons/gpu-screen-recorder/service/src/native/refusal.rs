//! A refused action answers with one sentence of the catalogs. What the core or the system
//! said about it stays behind an icon, in the tab where the action is.
use super::{capture_errors::tail, row, Text};
use crate::service::{error, Service};
use peligames_addon_kit::{
    native_ui::{Category, Control},
    protocol::RpcError,
};
use std::sync::{Arc, Mutex};

/// Technical detail of the last refused action, with the id of its tab.
#[derive(Clone, Default)]
pub(super) struct Refusal(Arc<Mutex<Option<(&'static str, String)>>>);

impl Refusal {
    pub(super) fn note(&self, tab: &'static str, detail: impl ToString) {
        *self.0.lock().unwrap() = Some((tab, detail.to_string()));
    }

    /// The person moved on to another action.
    pub(super) fn forget(&self) {
        *self.0.lock().unwrap() = None;
    }

    pub(super) fn show(&self, t: &Text, category: &mut Category) {
        let refusal = self.0.lock().unwrap();
        let Some((tab, detail)) = refusal.as_ref() else {
            return;
        };
        let detail = tail(detail);
        if *tab != category.id || !category.enabled || detail.is_empty() {
            return;
        }
        if let Some(section) = category.sections.last_mut() {
            section.controls.push(row(
                t.get("technical_detail"),
                String::new(),
                vec![Control::Info {
                    id: format!("{tab}.detail"),
                    text: detail,
                }],
            ));
        }
    }
}

pub(super) fn refuse(
    service: &Service,
    t: &Text,
    tab: &'static str,
    key: &str,
    detail: impl ToString,
) -> RpcError {
    service.native.refusal.note(tab, detail);
    error(t.get(key))
}
