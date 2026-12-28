//! Calls that a panel makes to its service besides the action itself: the screen, and the long
//! task that an action started.
use super::{Panel, Session, View, transfer::Report, ui};
use gpui::{AsyncApp, Context, WeakEntity};
use peligames_desktop::{
    DesktopServices,
    library::{LibraryGame, Sources},
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Who stops the running job.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Way {
    /// An action that the service told together with the progress of the job.
    Action(String),
    /// A part of the system that PeliGames itself installs.
    SystemComponent,
}

/// Whether the running job can be stopped, and whether the person asked for it.
#[derive(Debug, Default, PartialEq)]
pub(super) enum Stop {
    #[default]
    Unavailable,
    Possible(Way),
    /// Until the next time the service is asked about the job.
    Asked(String),
    Sent,
}

impl Stop {
    /// What the job offers now. What the person asked for stays until the job goes on.
    pub(super) fn offer(&mut self, way: Option<Way>, went_on: bool) {
        if matches!(self, Self::Unavailable | Self::Possible(_)) || (*self == Self::Sent && went_on) {
            *self = way.map_or(Self::Unavailable, Self::Possible);
        }
    }

    pub(super) fn asked(&self) -> bool {
        matches!(self, Self::Asked(_) | Self::Sent)
    }

    fn take(&mut self) -> Option<String> {
        let Self::Asked(action) = self else {
            return None;
        };
        let action = std::mem::take(action);
        *self = Self::Sent;
        Some(action)
    }
}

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
        context: &ui::Context,
        panel: &WeakEntity<Panel>,
        cx: &mut AsyncApp,
    ) -> Result<Value, String> {
        let interval = Duration::from_millis(if self.id == "nexus" { 120 } else { 250 });
        loop {
            let asked = panel.update(cx, |panel, _| panel.stop.take()).map_err(|_| "View closed")?;
            if let Some(action) = asked {
                self.act(action, context, cx).await?;
            }
            let service = self.clone();
            let mut status = cx
                .background_executor()
                .spawn(async move {
                    service.host.native_addon_call(&service.session, "job.inspect", json!({"id": job}))
                })
                .await?;
            let cancel = status["cancel"].as_str().map(|action| Way::Action(action.into()));
            let progress = status.get("progress").filter(|progress| !progress.is_null());
            let report = progress.map(|progress| Report {
                phase: progress["phase"].as_str().unwrap_or_default().into(),
                done: progress["downloaded"].as_u64().unwrap_or(0),
                total: progress["total"].as_u64(),
            });
            panel
                .update(cx, |panel, cx| panel.job_reported(report, cancel, cx))
                .map_err(|_| "View closed")?;
            if status["done"] == true {
                return match status["error"].as_str() {
                    Some(error) => Err(error.into()),
                    None => Ok(status["result"].take()),
                };
            }
            cx.background_executor().timer(interval).await;
        }
    }

    async fn act(&self, action: String, context: &ui::Context, cx: &AsyncApp) -> Result<Value, String> {
        let service = self.clone();
        let request = json!({"context": context, "action": {"id": action, "value": null}});
        cx.background_executor()
            .spawn(async move {
                service.host.native_addon_call(&service.session, "native.action", request)
            })
            .await
    }
}

impl Panel {
    pub(super) fn job_reported(&mut self, report: Option<Report>, stop: Option<Way>, cx: &mut Context<Self>) {
        let mut changed = false;
        let mut went_on = false;
        if let Some(report) = report {
            let progress = self.progress.get_or_insert_default();
            went_on = progress.report().phase != report.phase;
            changed = progress.update(report, Instant::now());
        }
        let could = matches!(self.stop, Stop::Possible(_));
        self.stop.offer(stop, went_on);
        if changed || could != matches!(self.stop, Stop::Possible(_)) {
            cx.notify();
        }
    }

    pub(super) fn stop_job(&mut self, cx: &mut Context<Self>) {
        match std::mem::take(&mut self.stop) {
            Stop::Possible(Way::Action(action)) => self.stop = Stop::Asked(action),
            Stop::Possible(Way::SystemComponent) => {
                let _ = self.host.monitoring_cancel();
                self.stop = Stop::Sent;
            }
            other => self.stop = other,
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
