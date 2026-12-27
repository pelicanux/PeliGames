use super::*;
use serde_json::json;

pub(super) struct Request {
    pub(super) id: Option<String>,
    pub(super) job: bool,
    pub(super) started: std::time::Instant,
}
pub(super) struct QueuedAction {
    pub(super) action: Action,
    silent: bool,
    subpage: Option<(String, String)>,
}

fn subpage_key(view: &View) -> Option<(String, String)> {
    view.subpage.as_ref().map(|page| (page.title.clone(), page.back_id.clone()))
}

impl Panel {
    pub(super) fn load(&mut self, action: Option<Action>, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.error = None;
        // Dispatch edits still waiting for debounce before an explicit action can change page.
        let debouncing = std::mem::take(&mut self.debounce_tasks);
        for (id, _) in debouncing {
            if let Some(value) = self.input_seed.get(&id).cloned() {
                self.load_inner(Some(Action { id, value: Some(value) }), true, cx);
            }
        }
        self.load_inner(action, false, cx);
    }
    pub(super) fn load_inner(&mut self, action: Option<Action>, silent: bool, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if action.as_ref().is_some_and(|a| a.id == "proxy") {
            let action = action.unwrap();
            self.selected
                .insert(action.id, action.value.unwrap_or_default());
            self.menu = None;
            cx.notify();
            return;
        }
        let mut action = action;
        if let Some(action) = action.as_mut() {
            if action.id == "install" && action.value.is_none() {
                action.value = Some(
                    self.selected
                        .get("proxy")
                        .cloned()
                        .unwrap_or_else(|| "dxgi.dll".into()),
                );
            }
        }
        if self.request.is_some() {
            if let Some(action) = action {
                if !silent && action.value.is_none() && self.action_pending(&action.id) {
                    return;
                }
                let subpage = self.view.as_deref().and_then(subpage_key);
                if silent
                    && let Some(last) = self.queued_actions.back_mut()
                    && last.silent && last.action.id == action.id && last.subpage == subpage
                {
                    last.action = action;
                } else {
                    self.queued_actions.push_back(QueuedAction { action, silent, subpage });
                }
                cx.notify();
            }
            return;
        }
        let action_id = action.as_ref().map(|action| action.id.clone());
        let preview_request = self.id == "mangohud" && action_id.as_deref() == Some("preview.toggle");
        self.request = Some(Request { id: action_id, job: false, started: std::time::Instant::now() });
        self.busy = self.view.is_none();
        if !silent || action.is_some() {
            self.progress = None;
            self.cancel_mangohud_download = false;
            self.menu = None;
            self.confirmation = None;
        }
        self.refresh_task = None;
        let (host, id, target, route, context) = (
            self.host.clone(),
            self.id.clone(),
            self.target.clone(),
            self.route.clone(),
            self.context.clone(),
        );
        let current = self.session.clone();
        let submitted = action.clone();
        let mutated = action.is_some();
        let changed_settings = mutated && !preview_request;
        let mochi = id == "dlssnr-mochizuki";
        let resolve_exe_dir = should_resolve_executable_directory(&target, context.native_game)
            || (mochi && !context.native_game);
        let binding = self.game.clone();
        // Keep submitted edits alive if their tab closes while a save is in flight.
        let keep_alive = cx.entity();
        self.task = Some(cx.spawn(async move |this, cx| {
            let _keep_alive = keep_alive;
            // The executable lookup and native session verification are independent reads.
            let directory = binding
                .as_ref()
                .filter(|_| !mutated && resolve_exe_dir)
                .cloned()
                .map(|(sources, game)| {
                    let host = host.clone();
                    cx.background_executor()
                        .spawn(async move {
                            let destination = host.addon_game_destination(&sources, &game)?;
                            let shortcuts = if mochi {
                                destination.dlss_destination.as_deref()
                                    .and_then(|dir| host.dlssnr_menu_shortcuts(&game, std::path::Path::new(dir)).ok())
                                    .unwrap_or_default()
                            } else {
                                Default::default()
                            };
                            Ok::<_, String>((destination, shortcuts))
                        })
                });
            let result = async {
                let session = match current {
                    Some(session) => session,
                    None => {
                        let host = host.clone();
                        let session_id = id.clone();
                        cx.background_executor()
                            .spawn(async move { host.native_addon_session(&session_id, target, &route) })
                            .await?
                    }
                };
                let mut context = context;
                if let Some(directory) = directory {
                    context.directory = match directory.await {
                        Ok((destination, shortcuts)) => {
                            context.menu_shortcuts = shortcuts;
                            if mochi {
                                context.executable = destination.executable.map(Into::into);
                            }
                            destination.dlss_destination.map(Into::into)
                        },
                        Err(error) if mochi && error == "Game directory unavailable" => None,
                        Err(error) => return Err(error),
                    };
                    if context.directory.is_none() && !mochi {
                        return Err("Selecione a pasta do executável do jogo.".into());
                    }
                    let directory = context.directory.clone();
                    let executable = context.executable.clone();
                    let menu_shortcuts = context.menu_shortcuts.clone();
                    let _ = this.update(cx, |s, _| {
                        s.context.directory = directory;
                        s.context.executable = executable;
                        s.context.menu_shortcuts = menu_shortcuts;
                    });
                }
                if let Some(action) = action {
                    let install_mangohud = id == "mangohud" && action.id == "component.install";
                    let pt = context.language.starts_with("pt");
                    let mochi_shortcut = mochi && action.id == "game.shortcut";
                    let mochi_setup_open = mochi && action.id == "model.setup.open";
                    let mochi_cache_clear = mochi && action.id == "runtime.cache.clear";
                    let request = json!({"context":context,"action":action});
                    let mut result =
                            cx.background_executor()
                                .spawn({
                                    let host = host.clone();
                                    let session = session.clone();
                                    async move {
                                        host.native_addon_call(&session, "native.action", request)
                                    }
                                })
                                .await?;
                    if mochi_setup_open {
                        context.graphics_devices = cx.background_executor().spawn({
                            let host = host.clone();
                            async move {
                                host.monitoring_gpus().unwrap_or_default().into_iter()
                                    .take(8).map(|gpu| gpu.model).collect::<Vec<_>>()
                            }
                        }).await;
                        let graphics = context.graphics_devices.clone();
                        let _ = this.update(cx, |s, _| s.context.graphics_devices = graphics);
                    }
                    if mochi_cache_clear && result["clear_game_info_cache"] == true {
                        cx.background_executor().spawn({
                            let host = host.clone();
                            async move { host.clear_cached_game_information() }
                        }).await?;
                    }
                    if install_mangohud && result["install_system_component"] == "mangohud" {
                        let _ = this.update(cx, |s, cx| s.mark_job(cx));
                        let status = std::sync::Arc::new(std::sync::Mutex::new(None));
                        let (sender, receiver) = std::sync::mpsc::channel();
                        let worker = cx.background_executor().spawn({
                            let host = host.clone();
                            let status = status.clone();
                            async move {
                                let report = std::sync::Arc::new(move |progress: peligames_desktop::monitoring::Progress| {
                                    if let Ok(mut status) = status.lock() {
                                        *status = Some(progress);
                                    }
                                });
                                let result = host.install_missing_mangohud(report);
                                let _ = sender.send(());
                                result
                            }
                        });
                        let mut can_cancel = false;
                        while let Err(std::sync::mpsc::TryRecvError::Empty) = receiver.try_recv() {
                            if let Ok(mut status) = status.lock()
                                && let Some(progress) = status.take()
                            {
                                let downloading = progress.phase == "downloading";
                                let _ = this.update(cx, |s, cx| {
                                    if downloading != can_cancel {
                                        s.cancel_mangohud_download = downloading;
                                    }
                                    s.progress = Some((
                                        mangohud_phase(progress.phase, pt).into(),
                                        progress.downloaded,
                                        (progress.total > 0).then_some(progress.total),
                                    ));
                                    cx.notify();
                                });
                                can_cancel = downloading;
                            }
                            cx.background_executor().timer(std::time::Duration::from_millis(250)).await;
                        }
                        worker.await?;
                    }
                    if let Some(url) = result
                        .get("open_url")
                        .and_then(serde_json::Value::as_str)
                        .filter(|u| u.starts_with("https://"))
                        .map(str::to_owned)
                    {
                        let _ = this.update(cx, |_, cx| cx.open_url(&url));
                    }
                    if let Some(path) = result.get("open_file").and_then(serde_json::Value::as_str) {
                        let path = path.to_owned();
                        let _ = this.update(cx, |s, cx| s.open_local_file(path, cx));
                    }
                    if let Some(job) = result.get("job").and_then(serde_json::Value::as_u64) {
                        let _ = this.update(cx, |s, cx| s.mark_job(cx));
                        let poll_ms = if id == "nexus" { 120 } else { 250 };
                        loop {
                            let status = cx
                                .background_executor()
                                .spawn({
                                    let host = host.clone();
                                    let session = session.clone();
                                    async move {
                                        host.native_addon_call(
                                            &session,
                                            "job.inspect",
                                            json!({"id":job}),
                                        )
                                    }
                                })
                                .await?;
                            if let Some(progress) = status.get("progress").filter(|p| !p.is_null())
                            {
                                let phase = progress["phase"].as_str().unwrap_or("").to_owned();
                                let downloaded = progress["downloaded"].as_u64().unwrap_or(0);
                                let total = progress["total"].as_u64();
                                if this
                                    .update(cx, |s, cx| {
                                        let progress = (phase, downloaded, total);
                                        if s.progress.as_ref() != Some(&progress) {
                                            s.progress = Some(progress);
                                            cx.notify();
                                        }
                                    })
                                    .is_err()
                                {
                                    return Err("View closed".into());
                                }
                            }
                            if status["done"] == true {
                                if let Some(error) = status["error"].as_str() {
                                    return Err(error.to_string());
                                }
                                if let Some(payload) = status.get("result") {
                                    result = payload.clone();
                                }
                                break;
                            }
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(poll_ms))
                                .await;
                        }
                    }
                    if mochi_shortcut && let Some(shortcut) = result.get("dlssnr_menu_shortcut") {
                        let (_, game) = binding.clone().ok_or("Game context unavailable")?;
                        let menu = shortcut["menu"].as_str().ok_or("Invalid DLSSNR menu")?.to_owned();
                        let key = shortcut["key"].as_str().ok_or("Invalid DLSSNR menu shortcut")?.to_owned();
                        let host = host.clone();
                        let selected = cx.background_executor().spawn(async move {
                            host.save_dlssnr_menu_shortcut(&game, &menu, &key)?;
                            Ok::<_, String>((menu, key))
                        }).await?;
                        context.menu_shortcuts.insert(selected.0, selected.1);
                        let shortcuts = context.menu_shortcuts.clone();
                        let _ = this.update(cx, |s, _| s.context.menu_shortcuts = shortcuts);
                    }
                    if let Some(launch) = result.get("launch") {
                        let (sources, game) = binding.clone().ok_or("Game context unavailable")?;
                        let directory = context
                            .directory
                            .clone()
                            .ok_or("Game directory unavailable")?;
                        let line = launch
                            .get("line")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_owned);
                        cx.background_executor()
                            .spawn({
                                let host = host.clone();
                                let addon_id = id.clone();
                                async move {
                                    host.synchronize_addon_launch(
                                        &addon_id,
                                        &sources,
                                        &game,
                                        &directory,
                                        line.as_deref(),
                                    )
                                }
                            })
                            .await?;
                    }
                }
                let raw = cx
                    .background_executor()
                    .spawn({
                        let host = host.clone();
                        let session = session.clone();
                        async move {
                            host.native_addon_call(
                                &session,
                                "native.view",
                                json!({"context":context,"action":null}),
                            )
                        }
                    })
                    .await?;
                let view: View = serde_json::from_value(raw).map_err(|e| e.to_string())?;
                ui::validate(&view)?;
                Ok::<_, String>((session, view))
            }
            .await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                if s.metric_drop.as_ref().is_some_and(|drop| {
                    s.request.as_ref().and_then(|request| request.id.as_deref()) == Some(drop.action_id())
                }) {
                    s.metric_drop = None;
                }
                let model_setup = s.mochi_setup_working().is_some();
                let request = s.request.take();
                // A failed job may already have applied part of its work.
                let failed = result.is_err();
                if failed && let Some(action) = &submitted {
                    s.restore_refused_number(action, cx);
                }
                let refresh_failed_job = !model_setup && failed && request.as_ref().is_some_and(|request| request.job);
                if let Some(id) = request.and_then(|request| request.id) {
                    s.pending_ranges.remove(&id);
                }
                s.cancel_mangohud_download = false;
                match result {
                    Ok((session, view)) => {
                        let requested = s.requested_category.take();
                        s.category = resolve_category_selection(
                            &s.category,
                            s.view.is_some(),
                            requested.as_deref(),
                            &view,
                        );
                        let refresh_ms = view.refresh_ms;
                        let next_fs = view.subpage.as_ref().is_some_and(|sp| sp.fullscreen);
                        s.session = Some(session);
                        let subpage_changed = s.view.as_deref().and_then(subpage_key) != subpage_key(&view);
                        if subpage_changed {
                            s.open_disclosures.clear();
                            s.expanded_items.clear();
                        }
                        s.view = Some(view.into());
                        if subpage_changed && next_fs {
                            cx.emit(Event::SubpageChanged);
                        }
                        if next_fs != s.fullscreen {
                            s.fullscreen = next_fs;
                            cx.emit(Event::Fullscreen(next_fs));
                        }
                        if mutated && !silent {
                            s.retain_view_inputs();
                            s.focus_new_live = true;
                        }
                        if changed_settings && !silent {
                            cx.emit(Event::Changed);
                        }
                        if let Some(ms) = refresh_ms {
                            s.schedule_refresh(ms, cx);
                        }
                    }
                    Err(error) if model_setup => s.error = Some(error),
                    Err(error) if mutated => cx.emit(Event::ActionFailed(error)),
                    Err(error) if !silent => s.error = Some(error),
                    Err(_) => {}
                }
                // One failure does not end the periodic refresh of the view.
                if failed && let Some(ms) = s.view.as_ref().and_then(|view| view.refresh_ms) {
                    s.schedule_refresh(ms, cx);
                }
                let current_page = s.view.as_deref().and_then(subpage_key);
                while let Some(queued) = s.queued_actions.pop_front() {
                    if queued.subpage == current_page {
                        s.load_inner(Some(queued.action), queued.silent, cx);
                        break;
                    }
                    s.pending_ranges.remove(&queued.action.id);
                    s.error.get_or_insert_with(|| if s.context.language.starts_with("pt") {
                        "A página mudou antes de esta ação ser aplicada.".into()
                    } else {
                        "The page changed before this action could be applied.".into()
                    });
                }
                if refresh_failed_job && s.request.is_none() {
                    s.load_inner(None, true, cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn debounce_live_input(
        &mut self,
        id: String,
        value: String,
        cx: &mut Context<Self>,
    ) {
        self.input_seed.insert(id.clone(), value.clone());
        let field = id.clone();
        // Match the original catalog's debounce for requests to Nexus.
        let delay_ms = if id == "catalog.search" { 350 } else { 75 };
        let keep_alive = cx.entity();
        self.debounce_tasks.insert(field, cx.spawn(async move |this, cx| {
            let _keep_alive = keep_alive;
            cx.background_executor()
                .timer(std::time::Duration::from_millis(delay_ms))
                .await;
            let _ = this.update(cx, |s, cx| {
                s.debounce_tasks.remove(&id);
                let latest = s.input_seed.get(&id).cloned().unwrap_or(value);
                s.load_inner(Some(Action { id, value: Some(latest) }), true, cx);
            });
        }));
    }

    /// The desktop may take long to answer, so the panel does not wait for it.
    pub(super) fn open_local_file(&self, path: String, cx: &mut Context<Self>) {
        let host = self.host.clone();
        let failed = self.label(
            "Não consegui abrir o arquivo. Confira se ele ainda existe e se há um programa instalado para esse tipo de arquivo.",
            "The file could not be opened. Check that it still exists and that a program for this type of file is installed.",
        );
        cx.spawn(async move |this, cx| {
            let opened = cx
                .background_executor()
                .spawn(async move { host.open_local_file(&path).await })
                .await;
            if opened.is_err() {
                let _ = this.update(cx, |_, cx| cx.emit(Event::ActionFailed(failed)));
            }
        })
        .detach();
    }

    fn mark_job(&mut self, cx: &mut Context<Self>) {
        if let Some(request) = &mut self.request {
            request.job = true;
            cx.notify();
        }
    }

    pub fn suspend_refresh(&mut self) {
        self.refresh_suspended = true;
        self.refresh_task = None;
    }

    pub fn resume_refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_suspended = false;
        if let Some(ms) = self.view.as_ref().and_then(|view| view.refresh_ms) {
            self.schedule_refresh(ms, cx);
        }
    }

    fn schedule_refresh(&mut self, ms: u64, cx: &mut Context<Self>) {
        if self.refresh_suspended {
            return;
        }
        self.refresh_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(ms.clamp(250, 60_000)))
                .await;
            let _ = this.update(cx, |s, cx| {
                if !s.busy {
                    s.load_inner(None, true, cx);
                }
            });
        }));
    }
    pub(super) fn choose_control_path(
        &mut self,
        id: String,
        title: String,
        directory: bool,
        extensions: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if self.busy {
            return;
        }
        let patterns: Vec<_> = extensions.iter().flat_map(|ext| {
            [format!("*.{}", ext.to_ascii_lowercase()), format!("*.{}", ext.to_ascii_uppercase())]
        }).collect();
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            file_filter: (!directory && !patterns.is_empty()).then(|| (title.clone().into(), patterns)),
            files: !directory,
            directories: directory,
            multiple: false,
            accept_label: None,
            title: Some(title.into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = prompt.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |s, cx| {
                s.load(
                    Some(Action {
                        id,
                        value: Some(path.to_string_lossy().into_owned()),
                    }),
                    cx,
                );
            });
        })
        .detach();
    }
    pub(super) fn choose_directory(&mut self, cx: &mut Context<Self>) {
        if self.busy || self.request.is_some() || !self.debounce_tasks.is_empty() {
            return;
        }
        let Some((sources, game)) = self.game.clone() else {
            return;
        };
        let host = self.host.clone();
        let prompt = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: false,
            directories: true,
            multiple: false,
            accept_label: None,
            title: Some(
                self.label("Pasta do executável", "Executable directory")
                    .into(),
            ),
        });
        self.busy = true;
        self.task = Some(cx.spawn(async move |this, cx| {
            let result = async {
                let selected = prompt
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|e| e.to_string())?;
                let Some(path) = selected.and_then(|paths| paths.into_iter().next()) else {
                    return Ok(None);
                };
                cx.background_executor()
                    .spawn(async move {
                        host.save_addon_game_directory(&sources, &game, &path)
                            .map(Some)
                    })
                    .await
            }
            .await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                match result {
                    Ok(Some(path)) => {
                        s.context.directory = Some(path);
                        s.load(None, cx);
                    }
                    Ok(None) => cx.notify(),
                    Err(error) => {
                        s.error = Some(error);
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }

    /// Text fields of the current view, in every tab and in the open page.
    pub(super) fn view_input_ids(&self) -> std::collections::BTreeSet<String> {
        let mut keep = std::collections::BTreeSet::new();
        if let Some(view) = &self.view {
            for cat in &view.categories {
                for sec in &cat.sections {
                    for ctrl in &sec.controls {
                        collect_input_ids(ctrl, &mut keep);
                    }
                }
            }
            if let Some(sub) = &view.subpage {
                for sec in &sub.sections {
                    for ctrl in &sec.controls {
                        collect_input_ids(ctrl, &mut keep);
                    }
                }
            }
        }
        keep
    }

    pub(super) fn retain_view_inputs(&mut self) {
        let keep = self.view_input_ids();
        self.inputs.retain(|id, _| keep.contains(id));
        self.input_seed.retain(|id, _| keep.contains(id));
        self.input_synced.retain(|id, _| keep.contains(id));
        self.input_subs.retain(|id, _| keep.contains(id));
    }
}

fn collect_input_ids(control: &Control, out: &mut std::collections::BTreeSet<String>) {
    match control {
        Control::Input { id, .. } | Control::ColorField { id, .. }
        | Control::NumberField { id, .. }
        | Control::OptionalNumberField { id, .. }
        | Control::PlainField { id, .. } => {
            out.insert(id.clone());
        }
        Control::Row { controls, .. }
        | Control::Inline { controls }
        | Control::SettingRow { controls, .. }
        | Control::Toolbar { controls, .. }
        => {
            for c in controls {
                collect_input_ids(c, out);
            }
        }
        Control::Dialog { controls, footer, .. } => {
            for control in controls.iter().chain(footer) {
                collect_input_ids(control, out);
            }
        }
        Control::FormCard { heading, body, .. } => {
            collect_input_ids(heading, out);
            for control in body {
                collect_input_ids(control, out);
            }
        }
        Control::Comparison(comparison) => {
            collect_input_ids(&comparison.mode, out);
            for control in comparison.actions.iter().chain(comparison.pickers.iter().flatten()) {
                collect_input_ids(control, out);
            }
        }
        Control::Split { left, right, .. } => {
            for c in left.iter().chain(right.iter()) {
                collect_input_ids(c, out);
            }
        }
        Control::ExpandableItem { header, body, .. } => {
            collect_input_ids(header, out);
            for control in body.iter().flatten() {
                collect_input_ids(control, out);
            }
        }
        Control::Item {
            leading, actions, ..
        } => {
            for c in leading.iter().chain(actions.iter()) {
                collect_input_ids(c, out);
            }
        }
        Control::StatusCard { body, actions, .. } => {
            for control in body.iter().chain(actions) {
                collect_input_ids(control, out);
            }
        }
        Control::PositionPreview { actions, footer, .. } => {
            for control in actions.iter().chain(footer) {
                collect_input_ids(control, out);
            }
        }
        Control::ScrollList { items, .. } => {
            for c in items {
                collect_input_ids(c, out);
            }
        }
        Control::MediaHero { actions, .. }
        | Control::Callout { actions, .. }
        | Control::FileRow { actions, .. }
        | Control::PageFooter { actions } => {
            for c in actions {
                collect_input_ids(c, out);
            }
        }
        _ => {}
    }
}

pub(super) fn resolve_category_selection(
    current: &str,
    had_view: bool,
    requested: Option<&str>,
    view: &View,
) -> String {
    if let Some(cat) = view
        .select_category
        .as_deref()
        .filter(|id| view.categories.iter().any(|c| c.id == *id && c.enabled))
    {
        return cat.to_string();
    }
    if let Some(cat) = requested.filter(|id| view.categories.iter().any(|c| c.id == *id && c.enabled))
    {
        return cat.to_string();
    }
    if !had_view
        || !view
            .categories
            .iter()
            .any(|c| c.id == current && c.enabled)
    {
        if let Some(first) = view
            .categories
            .iter()
            .find(|c| c.enabled)
            .or_else(|| view.categories.first())
        {
            return first.id.clone();
        }
    }
    current.to_string()
}

fn mangohud_phase(phase: &str, pt: bool) -> &str {
    match (phase, pt) {
        ("downloading", true) => "Baixando MangoHud",
        ("downloading", false) => "Downloading MangoHud",
        ("verifying", true) => "Verificando o pacote",
        ("verifying", false) => "Verifying package",
        ("authorizing" | "installing", true) => "Aguardando autorização e instalação do sistema",
        ("authorizing" | "installing", false) => "Waiting for system authorization and installation",
        (_, true) => "Preparando MangoHud",
        (_, false) => "Preparing MangoHud",
    }
}

pub(super) fn should_resolve_executable_directory(
    target: &peligames_addon_kit::manifest::Target,
    native_game: bool,
) -> bool {
    use peligames_addon_kit::manifest::Target;
    !native_game
        && !matches!(
            target,
            Target::GameMods | Target::GameMonitoring | Target::GameCaptures
        )
}

#[cfg(test)]
mod tests {
    use super::should_resolve_executable_directory;
    use peligames_addon_kit::manifest::Target;

    #[test]
    fn resolves_executable_directory_only_for_targets_that_patch_the_executable() {
        assert!(!should_resolve_executable_directory(&Target::GameMods, false));
        assert!(!should_resolve_executable_directory(&Target::GameMods, true));
        assert!(should_resolve_executable_directory(
            &Target::GameFrameGeneration,
            false
        ));
        assert!(!should_resolve_executable_directory(
            &Target::GameFrameGeneration,
            true
        ));
        assert!(!should_resolve_executable_directory(
            &Target::GameCaptures,
            false
        ));
    }
}
