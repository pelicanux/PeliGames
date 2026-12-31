use super::*;
use crate::widgets::transfer::Report;
use std::{
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
enum Step {
    Progress(Progress),
    Done(Result<(), String>),
}
impl Manager {
    pub fn refresh_protons(&mut self, cx: &mut Context<Self>) {
        self.loaded = true;
        for d in &DISTRIBUTIONS {
            self.check_proton(d.family, cx);
        }
    }
    pub fn check_proton(&mut self, family: Family, cx: &mut Context<Self>) {
        let card = &mut self.cards[index(family)];
        if card.checking {
            return;
        }
        card.checking = true;
        card.message = None;
        let service = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.check_runner(family) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let card = &mut s.cards[index(family)];
                card.checking = false;
                match result {
                    Ok(release) => card.release = Some(release),
                    Err(error) => {
                        card.release = None;
                        card.message = Some(Message::Error(error));
                    }
                }
                if let Some(release) = &s.cards[index(family)].release {
                    let update = (release.needs_update
                        && release.current.as_ref().is_some_and(|v| v != &release.latest))
                    .then(|| release.latest.clone());
                    cx.emit(Event::Checked { family, update });
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub fn install_proton(&mut self, family: Family, cx: &mut Context<Self>) {
        let card = &mut self.cards[index(family)];
        if self.active.is_some()
            || self.removing
            || card.checking
            || !card.release.as_ref().is_some_and(|r| r.needs_update)
        {
            return;
        }
        self.background = false;
        self.begin_installation(family, cx);
    }
    /// Downloads the newest version of a family for a page that needs one to go on.
    pub(crate) fn set_up_proton(&mut self, family: Family, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.background = true;
        self.begin_installation(family, cx);
    }
    pub(crate) fn cancel_download(&mut self, cx: &mut Context<Self>) {
        self.cancelling = true;
        self.operations.cancel();
        cx.notify();
    }
    fn begin_installation(&mut self, family: Family, cx: &mut Context<Self>) {
        self.cards[index(family)].message = None;
        self.transfer = Transfer::default();
        let connecting = Report { phase: "connecting".into(), ..Default::default() };
        self.transfer.update(connecting, Instant::now());
        self.stopping = false;
        self.active = Some(family);
        self.progress = None;
        self.progress_family = Some(family);
        self.cancelling = false;
        let service = self.services.clone();
        let operations = self.operations.clone();
        let (tx, rx) = mpsc::channel();
        cx.background_executor()
            .spawn(async move {
                let progress = tx.clone();
                let result = service
                    .install_runner(
                        family,
                        &operations,
                        Arc::new(move |p| {
                            let _ = progress.send(Step::Progress(p));
                        }),
                    )
                    .map(|_| ());
                let _ = tx.send(Step::Done(result));
            })
            .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let events: Vec<_> = rx.try_iter().collect();
                if events.is_empty() {
                    // The speed goes down while nothing arrives.
                    let quiet = this.update(cx, |s, cx| {
                        let report = s.transfer.report().clone();
                        if s.transfer.update(report, Instant::now()) {
                            cx.notify();
                        }
                    });
                    if quiet.is_err() {
                        break;
                    }
                    continue;
                }
                let done = events.iter().any(|e| matches!(e, Step::Done(_)));
                if this
                    .update(cx, |s, cx| {
                        for event in events {
                            match event {
                                Step::Progress(p) => {
                                    s.transfer.update(report(&p), Instant::now());
                                    if p.phase != "complete" {
                                        s.progress = Some(p);
                                    }
                                }
                                Step::Done(result) => {
                                    s.active = None;
                                    let cancelled = std::mem::take(&mut s.cancelling);
                                    match result {
                                        Ok(()) => {
                                            let mut p =
                                                s.progress.take().unwrap_or(Progress {
                                                    family,
                                                    phase: "complete",
                                                    downloaded: 0,
                                                    total: 0,
                                                    speed_bytes_per_sec: 0.,
                                                });
                                            p.phase = "complete";
                                            p.speed_bytes_per_sec = 0.;
                                            s.progress = Some(p);
                                            s.cards[index(family)].message =
                                                Some(Message::Installed);
                                            cx.emit(Event::RunnersChanged);
                                            s.check_proton(family, cx);
                                            s.expire_proton_progress(family, cx);
                                        }
                                        Err(e) => {
                                            s.progress = None;
                                            s.cards[index(family)].message =
                                                Some(if cancelled { Message::Cancelled } else { Message::Error(e) });
                                        }
                                    }
                                }
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
                if done {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }
    fn expire_proton_progress(&mut self, family: Family, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2750))
                .await;
            let _ = this.update(cx, |s, cx| {
                if s.progress_family == Some(family) && s.active.is_none() {
                    s.progress = None;
                    let card = &mut s.cards[index(family)];
                    if card.message == Some(Message::Installed) {
                        card.message = None;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub fn remove_proton(&mut self, family: Family, version: String, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        self.removing = true;
        let service = self.services.clone();
        let operations = self.operations.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.uninstall_runner(family, &version, &operations) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.removing = false;
                s.confirmation = None;
                let card = &mut s.cards[index(family)];
                match result {
                    Ok(()) => {
                        if let Some(r) = &mut card.release {
                            r.current = None;
                            r.installed_path = None;
                            r.needs_update = true;
                        }
                        card.message = Some(Message::Uninstalled);
                        cx.emit(Event::RunnersChanged);
                    }
                    Err(e) => card.message = Some(Message::Error(e)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub fn toggle_steam_runners(&mut self, scan: bool, cx: &mut Context<Self>) {
        if self.busy() {
            return;
        }
        if scan {
            cx.emit(Event::ScanSteam(false));
        } else {
            self.confirmation = Some(Confirmation::Steam);
            cx.notify();
        }
    }
}

/// Only the download has a known end.
fn report(progress: &Progress) -> Report {
    let downloading = progress.phase == "downloading";
    Report {
        phase: progress.phase.into(),
        done: if downloading { progress.downloaded } else { 0 },
        total: downloading.then_some(progress.total),
    }
}
