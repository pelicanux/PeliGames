//! What is being downloaded and what waits for its turn: one add-on at a time, in the order in
//! which they were asked for. A failure is kept with its add-on and the next one starts.
use super::*;
use crate::widgets::{
    progress_button::progress_button,
    progress_outline::Progress as Line,
    transfer::{Report, Transfer},
};
use peligames_desktop::addons::{CANCELLED, Cancel, Operation};
use std::{collections::VecDeque, sync::atomic::Ordering};

#[derive(Default)]
pub(super) struct Queue {
    waiting: VecDeque<String>,
    current: Option<String>,
    cancel: Cancel,
    transfer: Transfer,
    /// The add-on whose job button is under the pointer, and offers to give it up.
    pointed: Option<String>,
    /// What this visit brought up to date, which stays in the list of updates.
    updated: BTreeSet<String>,
    failed: BTreeSet<String>,
}

/// The place of an add-on in the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Job {
    Waiting,
    /// Downloading or being put in place.
    Running,
}

impl Queue {
    pub fn running(&self) -> bool {
        self.current.is_some()
    }

    pub fn current(&self) -> Option<&str> {
        self.current.as_deref()
    }

    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    pub fn job(&self, id: &str) -> Option<Job> {
        if self.current.as_deref() == Some(id) {
            Some(Job::Running)
        } else {
            self.waiting.iter().any(|waiting| waiting == id).then_some(Job::Waiting)
        }
    }

    pub fn updated(&self, id: &str) -> bool {
        self.updated.contains(id)
    }

    pub fn failed(&self, id: &str) -> bool {
        self.failed.contains(id)
    }

    pub fn downloading(&self) -> bool {
        self.transfer.report().phase == "downloading"
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Another visit does not show what the last one did.
    pub fn forget_results(&mut self) {
        self.updated.clear();
        self.failed.clear();
    }

    pub fn report(&mut self, progress: Progress) {
        let report = Report {
            phase: progress.phase.into(),
            done: progress.downloaded,
            total: Some(progress.total),
        };
        self.transfer.update(report, Instant::now());
    }

    fn add(&mut self, id: String) {
        if self.job(&id).is_none() {
            self.failed.remove(&id);
            self.updated.remove(&id);
            // The pointer that asked for it is not asking to give it up.
            self.pointed = self.pointed.take().filter(|pointed| *pointed != id);
            self.waiting.push_back(id);
        }
    }

    pub fn start(&mut self) -> Option<String> {
        let id = self.waiting.pop_front()?;
        self.cancel = Default::default();
        self.transfer = Default::default();
        self.current = Some(id.clone());
        Some(id)
    }

    fn give_up(&mut self, id: &str) {
        self.waiting.retain(|waiting| waiting != id);
        if self.current.as_deref() == Some(id) {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn give_all_up(&mut self) {
        self.waiting.clear();
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Ends the current job and returns the error that the person has to see.
    pub fn finish(&mut self, error: Option<String>, was_installed: bool) -> Option<String> {
        let id = self.current.take()?;
        match &error {
            None if was_installed => {
                self.updated.insert(id);
            }
            Some(error) if error != CANCELLED => {
                self.failed.insert(id);
            }
            _ => {}
        }
        error.filter(|error| error != CANCELLED)
    }
}

impl Shell {
    pub(super) fn hub_enqueue(&mut self, ids: Vec<String>, cx: &mut Context<Self>) {
        if !self.hub.queue.running() {
            self.hub.error = None;
        }
        for id in ids {
            self.hub.queue.add(id);
        }
        self.hub_next_job(cx);
    }

    pub(super) fn hub_next_job(&mut self, cx: &mut Context<Self>) {
        if !self.hub_idle(cx) {
            return;
        }
        if let Some(id) = self.hub.queue.start() {
            let cancel = self.hub.queue.cancel.clone();
            self.hub_run(Operation::Install(id.clone(), cancel), Some(id), cx);
        }
    }

    /// A failure says which add-on it is about: others may already be on their way.
    pub(super) fn hub_job_done(&mut self, error: Option<&String>) {
        let Some(id) = self.hub.queue.current().map(str::to_owned) else {
            return;
        };
        let entry = self.hub_catalog().into_iter().find(|entry| entry.manifest.id == id);
        let installed = entry.as_ref().is_some_and(|entry| self.hub_installed(entry));
        if let Some(error) = self.hub.queue.finish(error.cloned(), installed) {
            let name = entry.map_or(id, |entry| entry.manifest.name);
            self.hub.error = Some(format!("{name}: {error}"));
        }
    }

    pub(super) fn hub_give_up(&mut self, id: Option<&str>) {
        match id {
            Some(id) => self.hub.queue.give_up(id),
            None => self.hub.queue.give_all_up(),
        }
    }

    /// The button of an add-on in the queue, in the place of the one that put it there. Under the
    /// pointer it offers to give it up.
    pub(super) fn hub_job_button(
        &mut self,
        key: String,
        id: &str,
        job: Job,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let queue = &self.hub.queue;
        let pointed = queue.pointed.as_deref() == Some(id);
        let label = match job {
            Job::Running if queue.cancelled() => self.ht("cancelling"),
            _ if pointed => self.ht("cancel"),
            Job::Waiting => self.ht("waiting"),
            Job::Running => queue.transfer.text(self.preferences.language.starts_with("pt")),
        };
        let button = match job {
            Job::Waiting => button_frame(cx, SharedString::from(key.clone()))
                .debug_selector({
                    let key = key.clone();
                    move || key
                })
                .min_w(px(92.)),
            Job::Running => {
                let still = self.preferences.reduce_motion || palette(cx).performance;
                let unknown = Line::Unknown { since: self.animation_epoch };
                let line = queue.transfer.line().unwrap_or(unknown);
                progress_button(cx, key.clone(), label.clone(), line, still)
            }
        };
        let focus = self.hub.focus.entry(key).or_insert_with(|| cx.focus_handle()).clone();
        let [hovered, pressed, typed] = [(); 3].map(|()| id.to_owned());
        button
            .when(job == Job::Waiting, |d| d.child(label))
            .flex_shrink_0()
            .whitespace_nowrap()
            .track_focus(&focus)
            .tab_index(0)
            .cursor_pointer()
            .focus(|d| d.border_color(rgb(palette(cx).accent)))
            .on_hover(cx.listener(move |s, over: &bool, _, cx| {
                let pointed = &mut s.hub.queue.pointed;
                if *over {
                    *pointed = Some(hovered.clone());
                } else if pointed.as_ref() == Some(&hovered) {
                    *pointed = None;
                }
                cx.notify();
            }))
            .on_click(cx.listener(move |s, event: &ClickEvent, _, cx| {
                // A second click on the button that was here is not a wish to cancel.
                let offered = s.hub.queue.pointed.as_ref() == Some(&pressed);
                if offered && !matches!(event, ClickEvent::Keyboard(_)) {
                    s.hub_action(Action::GiveUp(Some(pressed.clone())), cx);
                }
                cx.stop_propagation();
            }))
            .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                if ["enter", "space"].contains(&event.keystroke.key.as_str()) {
                    s.hub_action(Action::GiveUp(Some(typed.clone())), cx);
                    cx.stop_propagation();
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[core::prelude::v1::test]
    fn the_jobs_follow_their_order_and_a_failure_does_not_stop_them() {
        let mut queue = Queue::default();
        for id in ["a", "b", "b", "c", "d"] {
            queue.add(id.into());
        }
        assert_eq!(queue.start().as_deref(), Some("a"));
        queue.add("a".into());
        assert_eq!((queue.job("a"), queue.job("b")), (Some(Job::Running), Some(Job::Waiting)));
        assert_eq!(queue.waiting(), 3);
        assert_eq!(queue.finish(None, true), None);
        assert!(queue.updated("a") && queue.job("a").is_none());

        assert_eq!(queue.start().as_deref(), Some("b"));
        assert_eq!(queue.finish(Some("network".into()), true).as_deref(), Some("network"));
        assert!(queue.failed("b"));
        queue.add("b".into());
        assert!(!queue.failed("b"), "another attempt forgets the failure");

        queue.give_up("c");
        assert_eq!(queue.start().as_deref(), Some("d"));
        queue.give_up("d");
        assert!(queue.cancelled());
        assert_eq!(queue.finish(Some(CANCELLED.into()), true), None);
        assert!(!queue.failed("d") && !queue.updated("d"));

        assert_eq!(queue.start().as_deref(), Some("b"));
        assert!(!queue.cancelled(), "each job is given up by itself");
        queue.add("c".into());
        queue.give_all_up();
        assert!(queue.cancelled() && queue.waiting() == 0);
        queue.finish(Some(CANCELLED.into()), true);
        assert!(queue.start().is_none() && !queue.running());
    }
}
