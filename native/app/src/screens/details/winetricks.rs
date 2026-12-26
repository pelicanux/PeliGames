//! Native Winetricks catalog for the selected game's prefix.
mod view;

use super::*;
use crate::widgets::{dialog, input::TextInput, scrollbar::ScrollbarState};
use peligames_desktop::winetricks::{self as tools, Action, Package};
use std::{collections::BTreeSet, sync::mpsc, time::Duration};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Filter {
    #[default]
    All,
    Components,
    Fonts,
    Installed,
}
impl Filter {
    fn includes(self, package: &Package) -> bool {
        match self {
            Self::All => true,
            Self::Components => package.category != "fonts",
            Self::Fonts => package.category == "fonts",
            Self::Installed => package.installed,
        }
    }
}
const PAGE_SIZE: usize = 48;
const LOG_LIMIT: usize = 200;

pub(super) struct State {
    game: LibraryGame,
    proton: String,
    search: Entity<TextInput>,
    _query: Subscription,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    material: dialog::Material,
    packages: Vec<Package>,
    selected: BTreeSet<String>,
    filter: Filter,
    visible: usize,
    components_scroll: ScrollbarState,
    log_scroll: ScrollbarState,
    operation: Option<String>,
    phase: &'static str,
    download_percent: Option<f32>,
    active_component: Option<String>,
    cancelling: bool,
    error: Option<String>,
    logs: std::collections::VecDeque<String>,
    show_log: bool,
}

pub(super) enum ToolLaunch {
    Opening(&'static str),
    Failed(String),
}

impl Shell {
    fn wt(&self, key: &str) -> String {
        self.i18n.section("ui-winetricks-modal", key)
    }

    pub(super) fn run_details_wine_tool(&mut self, action: &'static str, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        if matches!(
            self.details_runtime.wine_tool_launch,
            Some(ToolLaunch::Opening(_))
        ) {
            return;
        }
        let request = self.details_runtime.request.clone();
        let host = self.services.clone();
        let home = self.isolated_home.clone();
        self.details_runtime.wine_tool_launch = Some(ToolLaunch::Opening(action));
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.launch_details_wine_tool(&home, &game, action) })
                .await;
            let _ = this.update(cx, |shell, cx| {
                if Arc::ptr_eq(&request, &shell.details_runtime.request) {
                    shell.details_runtime.wine_tool_launch = result.err().map(ToolLaunch::Failed);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn open_winetricks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(game) = self.details_runtime.selected.clone() else {
            return;
        };
        if self.details_runtime.winetricks.is_some() {
            return;
        }
        let proton = self
            .details_runtime
            .metadata
            .as_ref()
            .and_then(|meta| meta.proton.clone())
            .unwrap_or_default();
        let placeholder = self.wt("search_dlls_fonts_or_dependencies");
        let search = cx.new(|cx| TextInput::new(placeholder, cx));
        let query = cx.observe(&search, |shell, _, cx| {
            if let Some(state) = shell.details_runtime.winetricks.as_mut() {
                state.visible = PAGE_SIZE;
                state.components_scroll.scroll.set_offset(Point::default());
                cx.notify();
            }
        });
        let focus = cx.focus_handle();
        let return_focus = window.focused(cx);
        window.focus(&search.focus_handle(cx));
        self.details_runtime.winetricks = Some(State {
            game,
            proton,
            search,
            _query: query,
            focus,
            return_focus,
            material: Default::default(),
            packages: Vec::new(),
            selected: BTreeSet::new(),
            filter: Filter::All,
            visible: PAGE_SIZE,
            components_scroll: ScrollbarState::new(),
            log_scroll: ScrollbarState::new(),
            operation: None,
            phase: "loading_components",
            download_percent: None,
            active_component: None,
            cancelling: false,
            error: None,
            logs: Default::default(),
            show_log: false,
        });
        self.run_winetricks(Action::Catalog, cx);
    }

    pub(super) fn close_winetricks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .details_runtime
            .winetricks
            .as_ref()
            .is_some_and(|state| state.operation.is_some())
        {
            return;
        }
        if let Some(state) = self.details_runtime.winetricks.take() {
            if let Some(focus) = state.return_focus {
                window.focus(&focus);
            }
            cx.notify();
        }
    }

    pub(super) fn run_winetricks(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(state) = self.details_runtime.winetricks.as_mut() else {
            return;
        };
        if state.operation.is_some() {
            return;
        }
        let install = matches!(&action, Action::Install(_));
        let id = format!(
            "wine-{}-{}",
            std::process::id(),
            self.animation_epoch.elapsed().as_nanos()
        );
        state.phase = match &action {
            Action::Catalog => "loading_components",
            Action::Install(_) => "preparing_installation",
            Action::Interface => "winetricks_is_open",
            Action::Uninstaller => "uninstaller_is_open",
        };
        state.operation = Some(id.clone());
        state.download_percent = None;
        state.active_component = None;
        state.error = None;
        state.logs.clear();
        state.log_scroll.scroll.set_offset(Point::default());
        let host = self.services.clone();
        let home = self.isolated_home.clone();
        let game = state.game.clone();
        let (tx, rx) = mpsc::sync_channel(256);
        cx.spawn(async move |this, cx| {
            let operation = id.clone();
            let worker = cx.background_executor().spawn(async move {
                host.run_details_winetricks(
                    &home,
                    &game,
                    action,
                    operation,
                    Arc::new(move |line| {
                        let _ = tx.try_send(line);
                    }),
                )
            });
            loop {
                let mut lines = Vec::new();
                let finished = loop {
                    match rx.try_recv() {
                        Ok(line) => lines.push(line),
                        Err(mpsc::TryRecvError::Empty) => break false,
                        Err(mpsc::TryRecvError::Disconnected) => break true,
                    }
                    if lines.len() >= 256 {
                        break false;
                    }
                };
                if !lines.is_empty() {
                    let _ = this.update(cx, |shell, cx| {
                        if let Some(state) = shell.details_runtime.winetricks.as_mut()
                            && state.operation.as_deref() == Some(&id)
                        {
                            if install && !state.cancelling {
                                for line in &lines {
                                    let line = line.trim();
                                    if line.starts_with("Downloading ")
                                        || line.starts_with("Baixando ")
                                        || line.contains("Saving to:")
                                        || line.contains("Salvando em:")
                                    {
                                        state.phase = "downloading_file";
                                        state.download_percent = None;
                                    } else if let Some(component) = line
                                        .strip_prefix("Executing load_")
                                        .or_else(|| line.strip_prefix("Executing w_do_call "))
                                        .and_then(|tail| tail.split_whitespace().next())
                                    {
                                        state.phase = "installing_components";
                                        state.active_component = Some(component.to_owned());
                                        state.download_percent = None;
                                    } else if line.starts_with("Winetricks · ") {
                                        state.phase = "installing_components";
                                    } else if line.starts_with("Carregando o catálogo")
                                        && state.phase != "preparing_installation"
                                    {
                                        state.phase = "refreshing_installed_components";
                                        state.active_component = None;
                                        state.download_percent = None;
                                    } else if state.phase == "downloading_file" {
                                        state.download_percent = line
                                            .split_whitespace()
                                            .find_map(|part| {
                                                part.strip_suffix('%')?.parse::<f32>().ok()
                                            })
                                            .filter(|value| (0. ..=100.).contains(value))
                                            .or(state.download_percent);
                                    }
                                }
                            }
                            state.logs.extend(lines);
                            state
                                .logs
                                .drain(..state.logs.len().saturating_sub(LOG_LIMIT));
                            cx.notify();
                        }
                    });
                }
                if finished {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(140))
                    .await;
            }
            let result = worker.await;
            let _ = this.update(cx, |shell, cx| {
                if let Some(state) = shell.details_runtime.winetricks.as_mut()
                    && state.operation.as_deref() == Some(&id)
                {
                    state.operation = None;
                    state.cancelling = false;
                    state.download_percent = None;
                    state.active_component = None;
                    match result {
                        Ok(packages) => {
                            state
                                .selected
                                .retain(|id| packages.iter().any(|p| &p.id == id && !p.installed));
                            state.packages = packages;
                            if install {
                                state.selected.clear();
                                state.filter = Filter::Installed;
                                state.search.update(cx, |field, cx| field.clear(cx));
                            }
                            state.phase = if install { "operation_complete" } else { "" };
                        }
                        Err(error) if error == "PELIGAMES_WINE_TOOL_CANCELLED" => {
                            state.phase = "operation_cancelled"
                        }
                        Err(error) => {
                            state.error = Some(error);
                            state.show_log = true;
                            state.phase = "";
                        }
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn drag_winetricks_scrollbar(&self, mouse_y: f32, cx: &mut Context<Self>) {
        if let Some(state) = self.details_runtime.winetricks.as_ref() {
            for scrollbar in [&state.components_scroll, &state.log_scroll] {
                if scrollbar.drag.is_some() {
                    scrollbar.drag_to(mouse_y);
                    cx.notify();
                }
            }
        }
    }

    pub(crate) fn release_winetricks_scrollbar(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.details_runtime.winetricks.as_mut() {
            let components = state.components_scroll.end_thumb_drag();
            let log = state.log_scroll.end_thumb_drag();
            if components || log {
                cx.notify();
            }
        }
    }

    fn cancel_winetricks(&mut self, cx: &mut Context<Self>) {
        if let Some(state) = self.details_runtime.winetricks.as_mut()
            && let Some(id) = state.operation.as_deref()
            && !state.cancelling
        {
            match tools::cancel(id) {
                Ok(()) => state.cancelling = true,
                Err(error) => state.error = Some(error),
            }
            cx.notify();
        }
    }
}
