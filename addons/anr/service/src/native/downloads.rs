//! Downloading, checking, repairing and removing the packages, from any page that offers it.
use super::{
    Failure, Outcome, Screen, Text,
    controls::{button, card},
    game_view,
    messages::{explain, translated},
    record,
};
use crate::{
    Service,
    component::Package,
    download::{self, Wanted},
};
use peligames_addon_kit::{
    managed::Operation,
    native_ui::{Control, StatusTone},
    protocol::{RpcError, TransferProgress},
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const ANR: &str = "management.anr";
const RECORDER: &str = "management.recorder";

/// The beginning of the `id` of the buttons of a package in Manage.
pub(super) fn component(package: Package) -> &'static str {
    match package {
        Package::Anr => ANR,
        Package::Recorder => RECORDER,
    }
}

/// What a button asks for, when it is about a package.
pub(super) fn requested(id: &str) -> Option<(Package, Operation)> {
    match id {
        game_view::DOWNLOAD => return Some((Package::Anr, Operation::Download)),
        record::DOWNLOAD => return Some((Package::Recorder, Operation::Download)),
        _ => {}
    }
    let (name, operation) = Operation::of(id)?;
    let package = Package::ALL.into_iter().find(|own| component(*own) == name);
    Some((package?, operation))
}

pub(super) fn start(
    service: &Service,
    root: PathBuf,
    t: Text,
    package: Package,
    operation: Operation,
) -> Outcome<Value> {
    service.jobs.idle().map_err(|_| Failure::Busy)?;
    let name = component(package);
    let wanted = match operation {
        Operation::Download => Wanted::Newest,
        Operation::Repair => Wanted::Stored,
        Operation::Check => return follow(service, t, check(service, root)),
        Operation::Remove => {
            package.remove(&root)?;
            service.activity.forget(name);
            return Ok(Value::Null);
        }
    };
    let origin = service.origin.clone();
    let work = service.activity.begin(&[name], operation);
    let job = service
        .jobs
        .start(&service.runtime, move |progress| async move {
            let progress = translated(t, progress);
            let fetched = download::fetch(&*origin, &root, package, wanted, progress).await;
            let result = fetched.map_err(|e| explain(t, &e));
            work.finish(result.clone());
            result.map(|()| Value::Null)
        });
    answer(job)
}

/// One question is enough for every package: they come from the same releases.
fn check(service: &Service, root: PathBuf) -> impl Future<Output = Outcome<()>> + Send + 'static {
    let origin = service.origin.clone();
    let work = service
        .activity
        .begin(&Package::ALL.map(component), Operation::Check);
    async move {
        let answer = download::check(&*origin, &root).await;
        // The card says that there was no answer; the reason goes to whoever asked.
        work.finish(answer.clone().map_err(|_| String::new()));
        answer
    }
}

fn follow(
    service: &Service,
    t: Text,
    check: impl Future<Output = Outcome<()>> + Send + 'static,
) -> Outcome<Value> {
    let job = service
        .jobs
        .start(&service.runtime, move |progress| async move {
            translated(t, progress)(TransferProgress {
                phase: "checking",
                ..Default::default()
            });
            let result = check.await;
            result.map(|()| Value::Null).map_err(|e| explain(t, &e))
        });
    answer(job)
}

/// The launcher follows the job, and asks for the screen again to show that it started.
fn answer(job: Result<u64, RpcError>) -> Outcome<Value> {
    let job = job.map_err(|_| Failure::Busy)?;
    Ok(json!({"job": job, "refresh": true}))
}

/// Opening Manage in the Hub asks for the newest versions when the last answer is old.
pub(super) fn check_if_old(service: &Service, root: &Path) {
    let recent = download::versions(root).is_some_and(|versions| versions.is_recent());
    let may = |package| service.activity.may_check(component(package));
    if !recent && Package::ALL.into_iter().all(may) {
        let check = check(service, root.to_owned());
        service.runtime.spawn(check);
    }
}

/// The card of a page that cannot go on without the package.
pub(super) fn needed(
    screen: &Screen,
    package: Package,
    id: &str,
    [title, text]: [&'static str; 2],
) -> Control {
    let t = screen.t;
    let status = screen.activity.status(component(package));
    let (icon, tone, text, label) = match &status.failed {
        Some((_, reason)) => (
            "runner-warning",
            StatusTone::Danger,
            reason.as_str(),
            "retry",
        ),
        None => ("download", StatusTone::Accent, t.get(text), "download"),
    };
    let button = button(id, t.get(label), status.working.is_none());
    card(icon, tone, t.get(title), text, Some(button))
}
