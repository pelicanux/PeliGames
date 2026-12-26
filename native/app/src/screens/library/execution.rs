//! Runtime controller for starting, polling, timing, and stopping game executions.
use super::*;
use peligames_desktop::execution::ExecutionStatus;
use std::{
    collections::{HashMap, HashSet},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct State {
    pub statuses: Vec<ExecutionStatus>,
    pub pending_path: Option<String>,
    pub cancelling_path: Option<String>,
    pub started_at: HashMap<String, Instant>,
    pub errors_seen: HashSet<String>,
    _poller: Option<Task<()>>,
}

impl State {
    pub fn active_status_for(&self, path: &str) -> Option<&ExecutionStatus> {
        self.statuses.iter().find(|s| s.path == path && s.active())
    }

    pub(super) fn display_status(&self, path: &str) -> Option<&'static str> {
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

    fn clear_completed_stop(&mut self) {
        if self.cancelling_path.as_deref().is_some_and(|path| {
            self.pending_path.as_deref() != Some(path) && self.active_status_for(path).is_none()
        }) {
            self.cancelling_path = None;
        }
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
            return;
        }
        self.library_execution.pending_path = Some(path.clone());
        self.message = None;
        self.ensure_execution_poller(cx);
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { peligames_desktop::launch_request::start_monitor(&game) })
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
                        s.upsert_execution_status(status);
                        if cancel {
                            s.library_execution.cancelling_path = None;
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
                        s.report_execution_error(&path, error, cx);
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
                                s.report_execution_error(&path, error.clone(), cx);
                            }
                            s.upsert_execution_status(status);
                        }
                        Err(error) => s.report_execution_error(&path, error, cx),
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
                        cx.notify();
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
                self.report_execution_error(&status.path, error.clone(), cx);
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
        if was_active && !now_active {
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
    use super::State;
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
