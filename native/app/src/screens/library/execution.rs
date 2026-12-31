//! Runtime controller for starting, polling, timing, and stopping game executions.
use super::*;
use peligames_desktop::{execution::ExecutionStatus, launch_request};
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct State {
    pub statuses: Vec<ExecutionStatus>,
    pub pending_path: Option<String>,
    pub cancelling_path: Option<String>,
    /// Session already asked to stop while its start was still pending.
    stop_requested: Option<String>,
    pub started_at: HashMap<String, Instant>,
    pub errors_seen: HashSet<String>,
    /// Why the last run of each game failed, until it starts again.
    failures: HashMap<String, String>,
    _poller: Option<Task<()>>,
    /// Opens the monitor of the next start on the profile of a test.
    #[cfg(test)]
    pub(crate) test_monitor: Option<std::process::Command>,
}

impl State {
    pub fn active_status_for(&self, path: &str) -> Option<&ExecutionStatus> {
        self.statuses.iter().find(|s| s.path == path && s.active())
    }

    pub(crate) fn display_status(&self, path: &str) -> Option<&'static str> {
        if self.is_stopping(path) {
            return Some("stopping");
        }
        if self.pending_path.as_deref() == Some(path) {
            return Some("preparing");
        }
        self.active_status_for(path)
            .map(|status| match status.state.as_str() {
                "running" => "running",
                _ => "starting",
            })
    }

    pub(crate) fn failure(&self, path: &str) -> Option<&str> {
        self.failures.get(path).map(String::as_str)
    }

    pub fn is_active(&self, path: &str) -> bool {
        self.pending_path.as_deref() == Some(path) || self.active_status_for(path).is_some()
    }

    pub fn is_running(&self, path: &str) -> bool {
        self.active_status_for(path)
            .is_some_and(|s| s.state == "running")
    }

    pub fn is_stopping(&self, path: &str) -> bool {
        self.cancelling_path.as_deref() == Some(path)
            || self
                .active_status_for(path)
                .is_some_and(|s| s.state == "stopping")
    }

    pub fn any_active(&self) -> bool {
        self.pending_path.is_some()
            || self.cancelling_path.is_some()
            || self.statuses.iter().any(ExecutionStatus::active)
    }

    /// Published session of a start that is still pending and was asked to stop.
    fn pending_stop_id(&self) -> Option<String> {
        let path = self.pending_path.as_deref()?;
        (self.cancelling_path.as_deref() == Some(path))
            .then(|| self.active_status_for(path))
            .flatten()
            .map(|status| status.id.clone())
            .filter(|id| self.stop_requested.as_ref() != Some(id))
    }

    fn clear_completed_stop(&mut self) {
        if self.cancelling_path.as_deref().is_some_and(|path| {
            self.pending_path.as_deref() != Some(path) && self.active_status_for(path).is_none()
        }) {
            self.cancelling_path = None;
        }
    }

    /// What the clocks of the running games show, or nothing while a game starts or stops, which
    /// changes more than a clock.
    fn clocks(&self) -> Option<Vec<String>> {
        let settled = self.pending_path.is_none() && self.cancelling_path.is_none();
        let active = self.statuses.iter().filter(|status| status.active());
        settled.then(|| active.map(|status| self.formatted_elapsed(&status.path)).collect())?
    }

    pub fn is_any_running(&self) -> bool {
        self.statuses.iter().any(|status| status.active() && status.state == "running")
    }

    pub fn formatted_elapsed(&self, path: &str) -> Option<String> {
        if !self.is_running(path) {
            return None;
        }
        let started = self.started_at.get(path)?;
        let secs = started.elapsed().as_secs();
        let hours = secs / 3600;
        let minutes = (secs % 3600) / 60;
        let seconds = secs % 60;
        Some(if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        })
    }
}

impl Shell {
    pub(crate) fn start_or_stop_game(&mut self, game: &LibraryGame, cx: &mut Context<Self>) {
        // A pending start has no runtime id yet. Remember Stop and apply it
        // when the in-flight start returns, rather than silently ignoring it.
        if self.library_execution.pending_path.as_deref() == Some(game.id()) {
            self.library_execution.cancelling_path = Some(game.id().into());
            self.stop_pending_preparation(cx);
            cx.notify();
            return;
        }
        if let Some(active) = self.library_execution.active_status_for(game.id()).cloned() {
            self.stop_game_execution(active.id, active.path, cx);
            return;
        }
        if self.installation_busy || self.library_mutation_busy() {
            return;
        }
        self.launch_game(game.clone(), cx);
    }

    pub(crate) fn start_game_at(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.games.get(index).cloned() else {
            return;
        };
        self.start_or_stop_game(&game, cx);
    }

    fn launch_game(&mut self, game: LibraryGame, cx: &mut Context<Self>) {
        let path = game.id().to_string();
        if self.library_execution.pending_path.is_some() {
            // Starting may include a download, too long to ignore the click silently.
            let busy = peligames_desktop::execution::BUSY.to_string();
            self.report_execution_error(&path, busy, cx);
            return;
        }
        self.library_execution.pending_path = Some(path.clone());
        self.library_execution.stop_requested = None;
        self.library_execution.failures.remove(&path);
        self.message = None;
        self.ensure_execution_poller(cx);
        cx.notify();
        let command = launch_request::monitor_command();
        #[cfg(test)]
        let command = self.library_execution.test_monitor.take().map_or(command, Ok);

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { launch_request::start_monitor(command?, &game) })
                .await;
            let mut monitor = None;
            let _ = this.update(cx, |s, cx| {
                s.library_execution.pending_path = None;
                match result {
                    Ok(Some((status, worker))) => {
                        monitor = Some(worker);
                        let cancel =
                            s.library_execution.cancelling_path.as_deref() == Some(path.as_str());
                        let id = status.id.clone();
                        let must_stop = cancel
                            && status.active()
                            && s.library_execution.stop_requested.as_ref() != Some(&id);
                        s.upsert_execution_status(status);
                        if cancel {
                            s.library_execution.cancelling_path = None;
                        }
                        if must_stop {
                            s.stop_game_execution(id, path.clone(), cx);
                        } else {
                            s.ensure_execution_poller(cx);
                        }
                    }
                    Ok(None) => {
                        s.library_execution.clear_completed_stop();
                    }
                    Err(error) => {
                        if s.library_execution.cancelling_path.as_deref() == Some(path.as_str()) {
                            s.library_execution.cancelling_path = None;
                        }
                        s.report_failed_run(&path, error, cx);
                        s.refresh_steam_setup(cx);
                    }
                }
                cx.notify();
            });
            if let Some(monitor) = monitor {
                let result = monitor.finish().await;
                let _ = this.update(cx, |s, cx| {
                    match result {
                        Ok(status) => {
                            if let Some(error) = status.error.as_ref()
                                && s.library_execution.errors_seen.insert(status.id.clone())
                            {
                                s.report_failed_run(&path, error.clone(), cx);
                            }
                            s.upsert_execution_status(status);
                        }
                        Err(error) => s.report_failed_run(&path, error, cx),
                    }
                    s.library_execution.clear_completed_stop();
                    s.sync_matrix_game_activity(cx);
                    s.refresh_execution_activity(cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// A start that first downloads its runtime is already published by its monitor,
    /// so Stop reaches it right away. The remembered request still covers a session
    /// that begins in the meantime, which makes a late refusal here harmless.
    fn stop_pending_preparation(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.library_execution.pending_stop_id() else {
            return;
        };
        self.library_execution.stop_requested = Some(id.clone());
        let host = self.services.clone();
        let home = self.library_sources.home.clone();
        cx.background_executor()
            .spawn(async move {
                let _ = host.stop_execution(&home, &id);
            })
            .detach();
    }

    fn stop_game_execution(&mut self, id: String, path: String, cx: &mut Context<Self>) {
        if self.library_execution.cancelling_path.as_deref() == Some(path.as_str()) {
            return;
        }
        self.library_execution.cancelling_path = Some(path.clone());
        if let Some(status) = self
            .library_execution
            .statuses
            .iter_mut()
            .find(|s| s.id == id)
        {
            status.state = "stopping".into();
        }
        self.ensure_execution_poller(cx);
        cx.notify();

        let host = self.services.clone();
        let home = self.library_sources.home.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.stop_execution(&home, &id) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.library_execution.cancelling_path = None;
                match result {
                    Ok(status) => {
                        s.upsert_execution_status(status);
                        s.ensure_execution_poller(cx);
                    }
                    Err(error) => s.report_execution_error(&path, error, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn upsert_execution_status(&mut self, status: ExecutionStatus) {
        if status.state == "running" {
            self.library_execution
                .started_at
                .entry(status.path.clone())
                .or_insert_with(Instant::now);
        }
        self.library_execution
            .statuses
            .retain(|s| s.id != status.id);
        self.library_execution.statuses.push(status);
    }

    /// The screen of the game keeps the reason after the notice is gone. A start refused
    /// because of another game says nothing about this one.
    fn report_failed_run(&mut self, path: &str, error: String, cx: &mut Context<Self>) {
        if error != peligames_desktop::execution::BUSY {
            self.library_execution
                .failures
                .insert(path.to_owned(), error.clone());
        }
        self.report_execution_error(path, error, cx);
    }

    fn report_execution_error(&mut self, path: &str, error: String, cx: &mut Context<Self>) {
        let name = self
            .games
            .iter()
            .find(|game| game.id() == path)
            .map(|game| game.info.name.clone());
        self.push_execution_notice(name.as_deref(), error, cx);
    }

    pub(crate) fn ensure_execution_poller(&mut self, cx: &mut Context<Self>) {
        if self.library_execution._poller.is_some() {
            return;
        }
        let host = self.services.clone();
        let home = self.library_sources.home.clone();
        self.library_execution._poller = Some(cx.spawn(async move |this, cx| {
            let mut shown = None;
            loop {
                let fetched = cx
                    .background_executor()
                    .spawn({
                        let host = host.clone();
                        let home = home.clone();
                        async move { host.execution_statuses(&home) }
                    })
                    .await;
                let Ok(interval) = this.update(cx, |s, cx| {
                    let active = s.library_execution.any_active();
                    if let Ok(statuses) = fetched
                        && statuses != s.library_execution.statuses
                    {
                        s.apply_execution_statuses(statuses, cx);
                        cx.notify();
                    } else if active {
                        let clocks = s.library_execution.clocks();
                        if clocks.is_none() || clocks != shown {
                            cx.notify();
                        }
                        shown = clocks;
                    }
                    Duration::from_millis(if s.library_execution.any_active() {
                        250
                    } else {
                        2_000
                    })
                }) else {
                    break;
                };
                cx.background_executor().timer(interval).await;
            }
        }));
    }

    fn apply_execution_statuses(&mut self, statuses: Vec<ExecutionStatus>, cx: &mut Context<Self>) {
        let was_active = self
            .library_execution
            .statuses
            .iter()
            .any(ExecutionStatus::active);
        let running_paths: HashSet<String> = statuses
            .iter()
            .filter(|s| s.state == "running")
            .map(|s| s.path.clone())
            .collect();
        for path in &running_paths {
            self.library_execution
                .started_at
                .entry(path.clone())
                .or_insert_with(Instant::now);
        }
        self.library_execution
            .started_at
            .retain(|path, _| running_paths.contains(path));

        for status in &statuses {
            if status.state == "failed"
                && let Some(error) = &status.error
                && self.library_execution.errors_seen.insert(status.id.clone())
            {
                self.report_failed_run(&status.path, error.clone(), cx);
            }
        }

        let prev_active_paths: std::collections::BTreeSet<String> = self
            .library_execution
            .statuses
            .iter()
            .filter(|s| s.active())
            .map(|s| s.path.clone())
            .collect();
        self.library_execution.statuses = statuses;
        self.stop_pending_preparation(cx);
        self.library_execution.clear_completed_stop();
        let now_active = self
            .library_execution
            .statuses
            .iter()
            .any(ExecutionStatus::active);
        let now_active_paths: std::collections::BTreeSet<String> = self
            .library_execution
            .statuses
            .iter()
            .filter(|s| s.active())
            .map(|s| s.path.clone())
            .collect();
        if prev_active_paths != now_active_paths {
            self.sync_matrix_game_activity(cx);
        }
        // A launcher that was closed may have installed games.
        let launcher_closed = prev_active_paths.difference(&now_active_paths).any(|path| {
            self.games.iter().any(|game| {
                game.id() == path && game.category.as_deref() == Some("Launchers")
            })
        });
        if launcher_closed && !self.installation_busy {
            self.rescan_library(cx);
        } else if was_active && !now_active {
            self.refresh_execution_activity(cx);
        }
    }

    fn refresh_execution_activity(&mut self, cx: &mut Context<Self>) {
        let host = self.services.clone();
        let sources = self.library_sources.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.library_activity_from_sources(&sources) })
                .await;
            if let Ok(updated) = result {
                let _ = this.update(cx, |s, cx| {
                    s.games = updated;
                    s.details_runtime.refresh_selected(&s.games);
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod stop_tests {
    use super::{ExecutionStatus, State};
    #[test]
    fn stop_reaches_a_pending_start_once_its_preparation_is_published() {
        let mut state = State {
            pending_path: Some("fixture/game".into()),
            cancelling_path: Some("fixture/game".into()),
            ..Default::default()
        };
        assert_eq!(state.pending_stop_id(), None, "nothing published yet");
        let status = |id: &str, path: &str| ExecutionStatus {
            id: id.into(),
            path: path.into(),
            state: "starting".into(),
            log: String::new(),
            error: None,
        };
        state.statuses = vec![
            status("other", "fixture/other"),
            status("download", "fixture/game"),
        ];
        assert_eq!(state.pending_stop_id().as_deref(), Some("download"));
        state.stop_requested = Some("download".into());
        assert_eq!(state.pending_stop_id(), None, "requested only once");
        state.stop_requested = None;
        state.cancelling_path = None;
        assert_eq!(state.pending_stop_id(), None, "not asked to stop");
        state.cancelling_path = Some("fixture/game".into());
        state.pending_path = None;
        assert_eq!(state.pending_stop_id(), None, "already started");
    }
    #[test]
    fn empty_status_poll_does_not_forget_stop_for_pending_start() {
        let mut state = State {
            pending_path: Some("fixture/game".into()),
            cancelling_path: Some("fixture/game".into()),
            ..Default::default()
        };
        state.clear_completed_stop();
        assert_eq!(state.cancelling_path.as_deref(), Some("fixture/game"));
        state.pending_path = None;
        state.clear_completed_stop();
        assert!(state.cancelling_path.is_none());
    }
}
