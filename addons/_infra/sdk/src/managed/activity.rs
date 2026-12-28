//! What is happening to each component while the service runs. Nothing here is saved.
use super::Operation;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

/// How long the card says that a download has just ended or was stopped.
const RECENT: Duration = Duration::from_secs(30);
/// How long to wait before asking again, by itself, an origin that did not answer.
const RETRY: Duration = Duration::from_secs(300);

/// What the card of one component has to say besides its versions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// The download or repair in progress.
    pub working: Option<Operation>,
    pub checking: bool,
    /// The origin did not answer the last question.
    pub unanswered: bool,
    /// The download or repair that has just ended.
    pub finished: Option<Operation>,
    /// What the person has just stopped.
    pub cancelled: Option<Operation>,
    /// The download or repair that failed, with the reason in the language of the person.
    pub failed: Option<(Operation, String)>,
}

#[derive(Default)]
struct Entry {
    working: Option<Operation>,
    checking: bool,
    unanswered: Option<Instant>,
    finished: Option<(Instant, Operation)>,
    cancelled: Option<(Instant, Operation)>,
    failed: Option<(Operation, String)>,
}

/// Shared between the screen and the tasks that download.
#[derive(Clone, Default)]
pub struct Activity(Arc<Mutex<BTreeMap<String, Entry>>>);

impl Activity {
    fn entries(&self) -> MutexGuard<'_, BTreeMap<String, Entry>> {
        self.0.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Marks the operation as running until the returned value is finished or dropped. One
    /// question to the origin can be about several components.
    pub fn begin(&self, components: &[&str], operation: Operation) -> Work {
        let mut entries = self.entries();
        for component in components {
            let entry = entries.entry((*component).to_owned()).or_default();
            if operation == Operation::Check {
                entry.checking = true;
            } else {
                entry.working = Some(operation);
                entry.failed = None;
            }
            entry.finished = None;
            entry.cancelled = None;
        }
        Work {
            activity: self.clone(),
            components: components.iter().map(|own| (*own).to_owned()).collect(),
            operation,
        }
    }

    pub fn status(&self, component: &str) -> Status {
        let entries = self.entries();
        let Some(entry) = entries.get(component) else {
            return Status::default();
        };
        let recent = |ended: Option<(Instant, Operation)>| {
            let ended = ended.filter(|(at, _)| at.elapsed() < RECENT);
            ended.map(|(_, operation)| operation)
        };
        Status {
            working: entry.working,
            checking: entry.checking,
            unanswered: entry.unanswered.is_some(),
            finished: recent(entry.finished),
            cancelled: recent(entry.cancelled),
            failed: entry.failed.clone(),
        }
    }

    /// Whether a screen that opens may ask the origin by itself: not while something runs, nor
    /// soon after an origin that did not answer.
    pub fn may_check(&self, component: &str) -> bool {
        self.entries().get(component).is_none_or(|entry| {
            let waiting = entry.unanswered.is_some_and(|at| at.elapsed() < RETRY);
            entry.working.is_none() && !entry.checking && !waiting
        })
    }

    /// Something changes by itself: the screen should ask to be refreshed.
    pub fn running(&self) -> bool {
        let entries = self.entries();
        let mut entries = entries.values();
        entries.any(|entry| entry.checking || entry.working.is_some())
    }

    /// The component was removed: what was said about it no longer matters.
    pub fn forget(&self, component: &str) {
        if let Some(entry) = self.entries().get_mut(component) {
            entry.finished = None;
            entry.cancelled = None;
            entry.failed = None;
        }
    }
}

/// A running operation. A task that ends without finishing it does not leave the card waiting.
#[must_use = "the operation ends when this is dropped"]
pub struct Work {
    activity: Activity,
    components: Vec<String>,
    operation: Operation,
}

impl Work {
    /// The person stopped it: what was there before stays.
    pub fn cancel(self) {
        let mut entries = self.activity.entries();
        for component in &self.components {
            if let Some(entry) = entries.get_mut(component) {
                entry.cancelled = Some((Instant::now(), self.operation));
            }
        }
    }

    /// `result` has the reason of a failure, in the language of the person.
    pub fn finish(self, result: Result<(), String>) {
        let now = Instant::now();
        let mut entries = self.activity.entries();
        for component in &self.components {
            let Some(entry) = entries.get_mut(component) else {
                continue;
            };
            match (self.operation, &result) {
                (Operation::Check, Ok(())) => entry.unanswered = None,
                (Operation::Check, Err(_)) => entry.unanswered = Some(now),
                (operation, Ok(())) => {
                    entry.unanswered = None;
                    entry.finished = Some((now, operation));
                }
                (operation, Err(reason)) => entry.failed = Some((operation, reason.clone())),
            }
        }
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let mut entries = self.activity.entries();
        for component in &self.components {
            if let Some(entry) = entries.get_mut(component) {
                if self.operation == Operation::Check {
                    entry.checking = false;
                } else {
                    entry.working = None;
                }
            }
        }
    }
}
