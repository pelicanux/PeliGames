//! Calls that a panel makes to its service besides the action itself: the screen, and the long
//! task that an action started.
use super::{Panel, Session, View, transfer::Report, ui};
use gpui::{AsyncApp, WeakEntity};
use peligames_desktop::{
    DesktopServices,
    library::{LibraryGame, Sources},
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// What identifies the screen of a panel, for the requests made in the background.
#[derive(Clone)]
pub(super) struct Service {
    pub(super) host: DesktopServices,
    pub(super) id: String,
    pub(super) session: Session,
    pub(super) game: Option<(Sources, LibraryGame)>,
}

impl Service {
    pub(super) async fn view(&self, mut context: ui::Context, cx: &AsyncApp) -> Result<View, String> {
        let service = self.clone();
        let raw = cx
            .background_executor()
            .spawn(async move {
                super::launch::describe(&service.host, &service.id, service.game.as_ref(), &mut context)?;
                let request = json!({"context": context, "action": null});
                service.host.native_addon_call(&service.session, "native.view", request)
            })
            .await?;
        let view: View = serde_json::from_value(raw).map_err(|e| e.to_string())?;
        ui::validate(&view)?;
        Ok(view)
    }

    /// Follows a job until it ends and returns its answer.
    pub(super) async fn follow(
        &self,
        job: u64,
        panel: &WeakEntity<Panel>,
        cx: &mut AsyncApp,
    ) -> Result<Value, String> {
        let interval = Duration::from_millis(if self.id == "nexus" { 120 } else { 250 });
        loop {
            let service = self.clone();
            let mut status = cx
                .background_executor()
                .spawn(async move {
                    service.host.native_addon_call(&service.session, "job.inspect", json!({"id": job}))
                })
                .await?;
            if let Some(progress) = status.get("progress").filter(|progress| !progress.is_null()) {
                let report = Report {
                    phase: progress["phase"].as_str().unwrap_or_default().into(),
                    done: progress["downloaded"].as_u64().unwrap_or(0),
                    total: progress["total"].as_u64(),
                };
                panel
                    .update(cx, |panel, cx| {
                        if panel.progress.get_or_insert_default().update(report, Instant::now()) {
                            cx.notify();
                        }
                    })
                    .map_err(|_| "View closed")?;
            }
            if status["done"] == true {
                return match status["error"].as_str() {
                    Some(error) => Err(error.into()),
                    None => Ok(status["result"].take()),
                };
            }
            cx.background_executor().timer(interval).await;
        }
    }
}

#[cfg(test)]
mod tests;
