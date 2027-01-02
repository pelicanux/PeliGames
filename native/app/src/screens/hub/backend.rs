use super::*;
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
enum Event {
    Progress(Progress),
    Done(Result<Overview, String>, Option<Overview>),
}
impl Shell {
    pub(crate) fn preload_addon_overview(&mut self, cx: &mut Context<Self>) {
        if self.hub.overview.is_some()
            || self.hub.overview_loading
            || self.hub.overview_error.is_some()
            || self.hub.busy
        {
            return;
        }
        self.hub.overview_loading = true;
        let service = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.addon_overview() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.hub.overview_loading = false;
                match result {
                    Ok(overview) => {
                        s.hub.overview = Some(overview);
                        if s.route == Route::AddonHub && !cfg!(test) {
                            s.refresh_hub_catalog(cx);
                        }
                    }
                    Err(error) => s.hub.overview_error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_hub_catalog(&mut self, cx: &mut Context<Self>) {
        if self.hub.catalog_refreshing || self.hub.overview.is_none() || self.hub.busy {
            return;
        }
        self.hub.catalog_refreshing = true;
        self.hub.error = None;
        let service = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.refresh_addon_catalog() })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.hub.catalog_refreshing = false;
                match result {
                    Ok(catalog) => {
                        if let Some(overview) = s.hub.overview.as_mut() {
                            overview.catalog = catalog;
                            overview.catalog_warning = false;
                            s.hub.catalog_revision += 1;
                        }
                    }
                    Err(error) => s.hub.error = Some(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn load_hub(&mut self, cx: &mut Context<Self>) {
        self.hub.loaded = true;
        self.hub.overview_error = None;
        self.preload_addon_overview(cx);
        if self.hub.overview.is_some() && !cfg!(test) {
            self.refresh_hub_catalog(cx);
        }
        self.hub.timer = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                if this
                    .update(cx, |s, cx| {
                        if s.route != Route::AddonHub
                            || !s.hub.banner_active
                            || s.hub.paused
                            || s.hub.hovered
                        {
                            s.hub.banner_since = Instant::now();
                        } else if s.hub.banner_since.elapsed() >= banners::ROTATION {
                            s.hub.change_banner(s.hub.banner + 1);
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
    /// Whether an operation could start now.
    pub(super) fn hub_idle(&self, cx: &App) -> bool {
        !self.hub.busy
            && !self.hub.inspecting
            && !self.hub.overview_loading
            && self.hub.native_panel.as_ref().is_none_or(|(_, panel)| !panel.read(cx).busy())
    }

    /// The first page of the store, whatever was open.
    fn hub_explore(&mut self, cx: &mut Context<Self>) {
        self.hub.enter();
        self.hub.view = View::Explore;
        self.hub.category = "all".into();
        self.hub.search.update(cx, |input, cx| input.clear(cx));
    }

    pub(super) fn hub_action(&mut self, a: Action, cx: &mut Context<Self>) {
        let panel_busy =
            self.hub.native_panel.as_ref().is_some_and(|(_, panel)| panel.read(cx).busy());
        if panel_busy || self.hub.blocks(&a) {
            return;
        }
        if !matches!(a, Action::Categories | Action::Versions(_)) {
            self.hub.close_popups();
        }
        match a {
            Action::Noop => {}
            Action::Details(id)=>{self.hub.configure=None;self.hub.native_panel=None;if self.hub.details.selected.is_some(){self.hub.search.update(cx,|i,cx|i.clear(cx));}self.hub.details=super::details::State{selected:Some(id),..Default::default()};self.hub.to_top();}
            Action::List=>{self.hub.details=Default::default();self.hub.configure=None;self.hub.native_panel=None;self.hub.to_top();}
            Action::Picture(delta)=>{self.hub.details.image=(self.hub.details.image as i32+delta).max(0)as usize;}
            Action::Report(id)=>self.open_hub_report(id,cx),

            Action::Open(url) => cx.open_url(&url),
            Action::Refresh => {
                if self.hub.overview.is_none() {
                    self.hub.error = None;
                    self.hub.overview_error = None;
                    self.preload_addon_overview(cx);
                } else {
                    self.refresh_hub_catalog(cx);
                }
            },
            Action::View(value) => {
                self.hub.view = value;
                self.hub.to_top();
            }
            Action::Category(value) => {
                self.hub.category = value;
                self.hub.to_top();
            }
            Action::Categories => {
                self.hub.menu = if self.hub.menu.as_deref() == Some("categories") {
                    None
                } else {
                    Some("categories".into())
                };
            }
            Action::Versions(id) => {
                self.hub.menu = if self.hub.menu.as_ref() == Some(&id) {
                    None
                } else {
                    Some(id)
                };
            }
            Action::Version(id, version) => {
                self.hub_run(Operation::Select(id.clone(), version), Some(id), cx);
            }
            Action::Install(ids) => self.hub_enqueue(ids, cx),
            Action::GiveUp(id) => self.hub_give_up(id.as_deref()),
            Action::Enable(id, enabled) => {
                self.hub_run(Operation::Enable(id.clone(), enabled), Some(id.clone()), cx);
                self.hub.switching = self.hub.busy.then_some((id, enabled));
            }
            Action::Remove(id) => {
                self.hub.confirming.insert(id);
            }
            Action::CancelRemove(id) => {
                self.hub.confirming.remove(&id);
            }
            Action::ConfirmRemove(id) => {
                self.hub.confirming.remove(&id);
                self.hub_run(Operation::Remove(id.clone()), Some(id), cx);
            }
            Action::Import => {
                self.hub.import = !self.hub.import;
                self.hub.local = None;
                self.hub.to_top();
            }
            Action::CancelImport => {
                self.hub.local = None;
                self.hub.error = None;
            }
            Action::Pick => self.hub_pick(cx),
            Action::ConfirmImport => {
                if let Some((path, plan)) = &self.hub.local {
                    self.hub_run(
                        Operation::Import(path.clone(), plan.sha256.clone()),
                        None,
                        cx,
                    );
                }
            }
            Action::Configure(id) => {
                self.hub.native_panel = None;
                self.hub.configure = Some(id);
                self.hub.to_top();
            }
            Action::Back => {
                self.hub.leave();
                self.hub.to_top();
            }
            Action::Guide => self.hub.guide.show(),
            Action::Banner(index) => self.hub.change_banner(index),
            Action::Move(direction) => self
                .hub
                .change_banner(
                    (self.hub.banner as i32 + direction).rem_euclid(banners::BANNERS.len() as i32)
                        as usize,
                ),
            Action::Pause => {
                self.hub.paused = !self.hub.paused;
                self.hub.banner_since = Instant::now();
            }
            Action::Visit(index) => {
                match index {
                    0 => cx.open_url("https://discord.gg/78XSB9bHst"),
                    1 => self.navigate(Route::Community, cx),
                    2 => self.activate_navigation(Route::Donate.into(), cx),
                    3 => self.activate_navigation(Route::Membership.into(), cx),
                    _ => cx.open_url("https://github.com/pelicanux/PeliGames/issues"),
                }
            }
            Action::Boost => cx.open_url("https://discord.gg/78XSB9bHst"),
            Action::Complete(open) => {
                self.hub.after_complete = Some(open);
                self.hub_run(Operation::Complete, None, cx);
            }
        };
        cx.notify();
    }
    pub(super) fn hub_run(&mut self, op: Operation, id: Option<String>, cx: &mut Context<Self>) {
        if self.hub.busy || self.hub.overview_loading {
            return;
        }
        self.hub.navigation_blocked = true;
        self.hub.busy = true;
        self.hub.busy_id = id;
        if !self.hub.queue.running() {
            self.hub.error = None;
        }
        let catalog_revision = self.hub.catalog_revision;
        let clear_import = matches!(&op, Operation::Import(..));
        let service = self.services.clone();
        let (tx, rx) = mpsc::channel();
        cx.background_executor()
            .spawn(async move {
                let progress = tx.clone();
                let result = service.addon_operation(
                    op,
                    Arc::new(move |p| {
                        let _ = progress.send(Event::Progress(p));
                    }),
                );
                // A failed uninstall can already have disabled a package. Reload actual state.
                let recovered = if result.is_err() {
                    service.addon_overview().ok()
                } else {
                    None
                };
                let _ = tx.send(Event::Done(result, recovered));
            })
            .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(80))
                    .await;
                let events: Vec<_> = rx.try_iter().collect();
                let done = events.iter().any(|e| matches!(e, Event::Done(..)));
                if this
                    .update(cx, |s, cx| {
                        for event in events {
                            match event {
                                Event::Progress(p) => s.hub.queue.report(p),
                                Event::Done(result, recovered) => {
                                    let queued = s.hub.queue.running();
                                    s.hub_job_done(result.as_ref().err());
                                    let snapshot = match result {
                                        Ok(overview) => Some(overview),
                                        Err(error) => {
                                            if !queued {
                                                s.hub.error = Some(error);
                                            }
                                            recovered
                                        }
                                    };
                                    if let Some(mut overview) = snapshot {
                                        // Operation results may have been queued before a catalog refresh.
                                        if s.hub.catalog_revision != catalog_revision
                                            && let Some(current) = s.hub.overview.as_ref()
                                        {
                                            overview.catalog = current.catalog.clone();
                                            overview.catalog_warning = current.catalog_warning;
                                        }
                                        s.hub.overview = Some(overview);
                                        s.review_achievements(cx);
                                        s.refresh_cover_mods(cx);
                                    }
                                    s.hub.busy = false;
                                    s.hub.navigation_blocked = false;
                                    s.hub.busy_id = None;
                                    s.hub.switching = None;
                                    if s.hub.error.is_none() {
                                        if clear_import {
                                            s.hub.local = None;
                                        }
                                        if let Some(open) = s.hub.after_complete.take() {
                                            if open {
                                                s.hub_explore(cx);
                                            } else {
                                                s.hub.guide.hide();
                                                s.navigate(Route::Library, cx);
                                            }
                                        }
                                    } else {
                                        s.hub.after_complete = None;
                                    }
                                    s.hub_next_job(cx);
                                }
                            }
                        }
                        cx.notify();
                    })
                    .is_err()
                    || done
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn hub_pick(&mut self, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: true,
            directories: false,
            multiple: false,
            accept_label: None,
            title: Some(self.ht("local_file").into()),
        });
        self.hub.inspecting = true;
        self.hub.error = None;
        let services = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        cx.background_executor()
                            .spawn(async move {
                                services
                                    .addon_inspect_local(&path)
                                    .map(|plan| Some((path, plan)))
                            })
                            .await
                    } else {
                        Ok(None)
                    }
                }
                Ok(Err(e)) => Err(e.to_string()),
                _ => Ok(None),
            };
            let _ = this.update(cx, |s, cx| {
                s.hub.inspecting = false;
                match result {
                    Ok(plan) => s.hub.local = plan,
                    Err(e) => s.hub.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
