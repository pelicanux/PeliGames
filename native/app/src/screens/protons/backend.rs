use super::*;
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
enum Event {
    Progress(Progress),
    Done(Result<(), String>),
}
impl Shell {
    pub fn refresh_protons(&mut self, cx: &mut Context<Self>) {
        self.protons.loaded = true;
        for d in &DISTRIBUTIONS {
            self.check_proton(d.family, cx);
        }
    }
    pub fn check_proton(&mut self, family: Family, cx: &mut Context<Self>) {
        let card = &mut self.protons.cards[index(family)];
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
                let card = &mut s.protons.cards[index(family)];
                card.checking = false;
                match result {
                    Ok(release) => card.release = Some(release),
                    Err(error) => {
                        card.release = None;
                        card.message = Some(error);
                    }
                }
                let target = match family {
                    Family::GeProton => Some("ge-proton"),
                    Family::CachyosProton => Some("cachyos-proton"),
                    _ => None,
                };
                if let Some(target) = target {
                    let version = s.protons.cards[index(family)]
                        .release
                        .as_ref()
                        .filter(|r| {
                            r.needs_update && r.current.as_ref().is_some_and(|v| v != &r.latest)
                        })
                        .map(|r| r.latest.clone());
                    if s.protons.cards[index(family)].release.is_some() {
                        s.notify_component_update(target, version.as_deref(), cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub fn install_proton(&mut self, family: Family, cx: &mut Context<Self>) {
        let card = &mut self.protons.cards[index(family)];
        if self.protons.active.is_some()
            || self.protons.removing
            || card.checking
            || !card.release.as_ref().is_some_and(|r| r.needs_update)
        {
            return;
        }
        card.message = None;
        self.protons.active = Some(family);
        self.protons.progress = None;
        self.protons.progress_family = Some(family);
        self.protons.cancelling = false;
        let service = self.services.clone();
        let operations = self.protons.operations.clone();
        let (tx, rx) = mpsc::channel();
        cx.background_executor()
            .spawn(async move {
                let progress = tx.clone();
                let result = service
                    .install_runner(
                        family,
                        &operations,
                        Arc::new(move |p| {
                            let _ = progress.send(Event::Progress(p));
                        }),
                    )
                    .map(|_| ());
                let _ = tx.send(Event::Done(result));
            })
            .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let events: Vec<_> = rx.try_iter().collect();
                if events.is_empty() {
                    continue;
                }
                let done = events.iter().any(|e| matches!(e, Event::Done(_)));
                if this
                    .update(cx, |s, cx| {
                        for event in events {
                            match event {
                                Event::Progress(p) => {
                                    if p.phase != "complete" {
                                        s.protons.progress = Some(p);
                                    }
                                }
                                Event::Done(result) => {
                                    s.protons.active = None;
                                    s.protons.cancelling = false;
                                    match result {
                                        Ok(()) => {
                                            let mut p =
                                                s.protons.progress.take().unwrap_or(Progress {
                                                    family,
                                                    phase: "complete",
                                                    downloaded: 0,
                                                    total: 0,
                                                    speed_bytes_per_sec: 0.,
                                                });
                                            p.phase = "complete";
                                            p.speed_bytes_per_sec = 0.;
                                            s.protons.progress = Some(p);
                                            s.protons.cards[index(family)].message =
                                                Some(s.i18n.section("runners", "installed"));
                                            s.check_proton(family, cx);
                                            s.expire_proton_progress(family, cx);
                                        }
                                        Err(e) => {
                                            s.protons.progress = None;
                                            s.protons.cards[index(family)].message = Some(e);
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
                if s.protons.progress_family == Some(family) && s.protons.active.is_none() {
                    s.protons.progress = None;
                    let installed = s.i18n.section("runners", "installed");
                    let card = &mut s.protons.cards[index(family)];
                    if card.message.as_ref() == Some(&installed) {
                        card.message = None;
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub fn remove_proton(&mut self, family: Family, version: String, cx: &mut Context<Self>) {
        if self.protons.busy() {
            return;
        }
        self.protons.removing = true;
        let service = self.services.clone();
        let operations = self.protons.operations.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.uninstall_runner(family, &version, &operations) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.protons.removing = false;
                s.protons.confirmation = None;
                let card = &mut s.protons.cards[index(family)];
                match result {
                    Ok(()) => {
                        if let Some(r) = &mut card.release {
                            r.current = None;
                            r.installed_path = None;
                            r.needs_update = true;
                        }
                        card.message = Some(s.i18n.section("runners", "uninstalled"));
                    }
                    Err(e) => card.message = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(super) fn set_steam_runner_scan(&mut self, enabled: bool, cx: &mut Context<Self>) {
        let mut next = self.preferences.clone();
        next.scan_steam_protons = enabled;
        match self.services.save_preferences(&next) {
            Ok(()) => self.preferences = next,
            Err(error) => self.message = Some(error),
        }
        cx.notify();
    }
    pub fn toggle_steam_runners(&mut self, cx: &mut Context<Self>) {
        if self.protons.busy() {
            return;
        }
        if self.preferences.scan_steam_protons {
            self.set_steam_runner_scan(false, cx);
        } else {
            self.protons.confirmation = Some(Confirmation::Steam);
            cx.notify();
        }
    }
}
