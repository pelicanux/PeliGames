//! Lifecycle of an asynchronous install or mod activation.
use super::{install_sequence, Service};
use crate::commands::nexus_progress;
use peligames_addon_kit::{jobs::Status, protocol::RpcError};
use serde_json::{json, Value};
use std::future::Future;

pub(super) fn start(
    service: &mut Service,
    advance_sequence: bool,
    work: impl Future<Output = Result<(), String>> + Send + 'static,
) -> Result<Option<Value>, RpcError> {
    let id = service.jobs.start(&service.rt, move |report| async move {
        nexus_progress::track(report, work).await?;
        Ok(json!({ "ok": true }))
    })?;
    if advance_sequence {
        service.install_job = Some(id);
    }
    Ok(Some(json!({ "job": id })))
}

pub(super) fn settle(service: &mut Service, status: &Status) {
    if status.done && service.install_job == Some(status.id) {
        service.install_job = None;
        if status.error.is_none() {
            install_sequence::finished_step(service);
        }
    }
}
