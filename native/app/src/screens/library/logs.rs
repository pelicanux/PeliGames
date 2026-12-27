//! Independent game log windows with live output and actions for each game.
use super::*;
use gpui::{ClipboardItem, Task};
use peligames_desktop::game_logs::GameLogs;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogTab {
    Current,
    Previous,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogTone {
    Error,
    Warning,
    Success,
    Info,
}

pub struct LogWindow {
    services: peligames_desktop::DesktopServices,
    scale: f32,
    path: String,
    external_dir: Option<PathBuf>,
    pub game_name: String,
    pub tab: LogTab,
    pub logs: GameLogs,
    pub loading: bool,
    pub error: Option<String>,
    pub folder_busy: bool,
    pub folder_error: Option<String>,
    pub deleted_notice: bool,
    pub confirm_delete: bool,
    pub copied_notice: bool,
    pub visible_lines: usize,
    pub focus: FocusHandle,
    pub scroll: ScrollHandle,
    pub _poll_task: Option<Task<()>>,
    pub _copy_task: Option<Task<()>>,
    retro_screen: crate::theme_effects::RetroScreen,
}

impl LogWindow {
    fn new(
        game: LibraryGame,
        services: peligames_desktop::DesktopServices,
        scale: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let path = game.id().to_owned();
        let external_dir = (game.info.launcher != "PeliGames").then(|| {
            game.executable
                .as_deref()
                .and_then(|exe| Path::new(exe).parent())
                .map(Path::to_path_buf)
                .or_else(|| game.directory.map(PathBuf::from))
                .unwrap_or_else(|| PathBuf::from(&path))
        });
        let task = Self::poll(&path, external_dir.clone(), &services, cx);
        Self {
            services,
            scale,
            path,
            external_dir,
            game_name: game.info.name,
            tab: LogTab::Current,
            logs: GameLogs::default(),
            loading: true,
            error: None,
            folder_busy: false,
            folder_error: None,
            deleted_notice: false,
            confirm_delete: false,
            copied_notice: false,
            visible_lines: 1000,
            focus,
            scroll: ScrollHandle::new(),
            _poll_task: Some(task),
            _copy_task: None,
            retro_screen: Default::default(),
        }
    }

    pub fn active_text(&self) -> &str {
        match self.tab {
            LogTab::Current => &self.logs.current,
            LogTab::Previous => &self.logs.previous,
        }
    }
}

pub fn strip_ansi(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for seq in chars.by_ref() {
                if ('@'..='~').contains(&seq) {
                    break;
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

fn contains_word(lower: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(needle) {
            let idx = start + pos;
            let left_ok = idx == 0
                || !lower[..idx]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_');
            let end = idx + needle.len();
            let right_ok = end == lower.len()
                || !lower[end..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_');
            if left_ok && right_ok {
                return true;
            }
            start = idx + needle.len();
        }
        false
    })
}

pub fn log_line_tone(line: &str) -> LogTone {
    let trimmed = line.trim_start();
    let lower = line.to_lowercase();
    let lower_trimmed = trimmed.to_lowercase();
    if ["[error]", "[err]", "[erro]", "[fatal]"]
        .iter()
        .any(|tag| lower.contains(tag))
        || lower.contains("err:")
        || ["error:", "fatal:", "erro:", "error|", "fatal|", "erro|"]
            .iter()
            .any(|p| lower_trimmed.starts_with(p))
    {
        return LogTone::Error;
    }
    if ["[warn]", "[warning]", "[alerta]", "[aviso]"]
        .iter()
        .any(|tag| lower.contains(tag))
        || lower.contains("warn:")
        || [
            "warn:", "warning:", "alerta:", "aviso:", "warn|", "warning|", "alerta|", "aviso|",
        ]
        .iter()
        .any(|p| lower_trimmed.starts_with(p))
    {
        return LogTone::Warning;
    }
    if ["[success]", "[ok]", "[sucesso]"]
        .iter()
        .any(|tag| lower.contains(tag))
        || contains_word(
            &lower,
            &[
                "0 error",
                "0 errors",
                "no error",
                "no errors",
                "sem erro",
                "sem erros",
                "nenhum erro",
            ],
        )
        || lower.contains("successfully")
        || lower.contains("compilation succeeded")
        || lower.contains("import completed")
        || lower.contains("plugin(s) loaded")
        || contains_word(
            &lower,
            &[
                "success",
                "sucesso",
                "concluído",
                "concluída",
                "finalizado",
                "finalizada",
            ],
        )
    {
        return LogTone::Success;
    }
    if ["[info]", "[debug]", "[trace]"]
        .iter()
        .any(|tag| lower.contains(tag))
    {
        return LogTone::Info;
    }
    if lower_trimmed.starts_with("crashtype:")
        || lower.contains("not valid")
        || lower.contains("path not found")
        || contains_word(
            &lower,
            &[
                "error",
                "fatal",
                "panic",
                "crashed",
                "exception_access_violation",
                "unhandled exception",
                "segmentation fault",
                "failed",
                "failure",
                "erro",
                "falha",
                "falhou",
            ],
        )
    {
        return LogTone::Error;
    }
    if line.contains("ANTERIOR à última execução")
        || contains_word(&lower, &["warning", "warn", "alerta", "aviso"])
    {
        return LogTone::Warning;
    }
    LogTone::Info
}

pub fn log_suffix(content: &str, visible_lines: usize) -> &str {
    let mut index = content.len() - usize::from(content.ends_with('\n'));
    for _ in 0..visible_lines {
        if index == 0 {
            return content;
        }
        match content[..index].rfind('\n') {
            Some(prev) => index = prev,
            None => return content,
        }
    }
    if index < content.len() {
        &content[index + 1..]
    } else {
        content
    }
}

impl Shell {
    pub(crate) fn open_game_logs(
        &mut self,
        game: &LibraryGame,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = super::model::identity(game);
        if let Some(handle) = self.library_runtime.log_windows.get(&key)
            && handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return;
        }
        self.library_runtime
            .log_windows
            .retain(|_, handle| handle.read(cx).is_ok());
        let title = format!("Logs · {}", game.info.name);
        let game = game.clone();
        let services = self.services.clone();
        let scale = self.preferences.scale;
        let display_id = window.display(cx).map(|display| display.id());
        let bounds = Bounds::centered(display_id, size(px(900.), px(620.)), cx);
        match cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(480.), px(320.))),
                display_id,
                titlebar: None,
                window_decorations: Some(WindowDecorations::Client),
                app_id: Some(crate::window_identity::LAUNCHER.into()),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title(&title);
                cx.new(|cx| LogWindow::new(game, services, scale, window, cx))
            },
        ) {
            Ok(handle) => {
                self.library_runtime.log_windows.insert(key, handle);
            }
            Err(error) => {
                let error = format!("Não foi possível abrir a janela de logs: {error}");
                self.record_notice("error", None, error, cx);
            }
        }
    }
}

impl LogWindow {
    fn poll(
        path: &str,
        external_dir: Option<PathBuf>,
        services: &peligames_desktop::DesktopServices,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let path = path.to_owned();
        let services = services.clone();
        cx.spawn(async move |this, cx| {
            let external_dir = match external_dir {
                Some(dir) => Some(
                    cx.background_executor()
                        .spawn(async move { peligames_desktop::game_logs::mod_log_directory(&dir) })
                        .await,
                ),
                None => None,
            };
            loop {
                let path = path.clone();
                let services = services.clone();
                let external_dir = external_dir.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        match external_dir {
                            Some(dir) => {
                                let mut saved = services.external_game_logs(&path)?;
                                if let Ok(mods) = peligames_desktop::game_logs::read_mod_logs(&dir)
                                {
                                    if !saved.current.is_empty() && !mods.current.is_empty() {
                                        saved.current.push('\n');
                                    }
                                    saved.current.push_str(&mods.current);
                                }
                                Ok(saved)
                            }
                            None => services.game_logs(&path),
                        }
                    })
                    .await;
                if this
                    .update(cx, |logs, cx| {
                        let loading = std::mem::replace(&mut logs.loading, false);
                        let changed = match result {
                            Ok(next) => {
                                let changed = next.current != logs.logs.current
                                    || next.previous != logs.logs.previous;
                                logs.logs = next;
                                logs.error.take().is_some() || changed
                            }
                            Err(error) => {
                                let changed = logs.error.as_ref() != Some(&error);
                                logs.error = Some(error);
                                changed
                            }
                        };
                        if loading || changed {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(1200))
                    .await;
            }
        })
    }

    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm_delete {
            if !self.folder_busy {
                self.confirm_delete = false;
                window.focus(&self.focus);
                cx.notify();
            }
        } else {
            window.remove_window();
        }
    }

    fn open_game_logs_folder(&mut self, cx: &mut Context<Self>) {
        if self.folder_busy {
            return;
        }
        self.folder_busy = true;
        self.folder_error = None;
        let path = self.path.clone();
        let host = self.services.clone();
        let external = self
            .external_dir
            .clone()
            .map(|dir| (self.game_name.clone(), dir));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    match external {
                        Some((name, dir)) => {
                            host.collect_and_open_external_logs(&name, &dir.to_string_lossy())
                        }
                        None => host.open_game_log_folder(&path),
                    }
                })
                .await;
            let _ = this.update(cx, |logs, cx| {
                logs.folder_busy = false;
                logs.folder_error = result.err();
                cx.notify();
            });
        })
        .detach();
    }

    fn confirm_delete_game_logs(&mut self, cx: &mut Context<Self>) {
        if self.folder_busy {
            return;
        }
        self.folder_busy = true;
        self.folder_error = None;
        self.deleted_notice = false;
        let path = self.path.clone();
        let host = self.services.clone();
        let external = self.external_dir.is_some();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if external {
                        host.delete_saved_game_logs(&path)
                    } else {
                        host.delete_game_logs(&path)
                    }
                })
                .await;
            let _ = this.update(cx, |logs, cx| {
                logs.folder_busy = false;
                logs.confirm_delete = false;
                match result {
                    Ok(()) => {
                        logs.deleted_notice = true;
                        logs.logs = GameLogs::default();
                    }
                    Err(e) => logs.folder_error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn copy_game_logs(&mut self, cx: &mut Context<Self>) {
        let text = self.active_text().to_owned();
        if text.is_empty() {
            return;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied_notice = true;
        self._copy_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1600))
                .await;
            let _ = this.update(cx, |logs, cx| {
                logs.copied_notice = false;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

impl Render for LogWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.retro_screen.prepare(window, cx);
        let colors = palette(cx);
        let scale = self.scale;
        let (background, surface, terminal, raised, error, warning, success) = if colors.light {
            (
                0xf4f5f9, 0xffffff, 0xffffff, 0xeceef4, 0xc8323c, 0xa46a00, 0x1b8a47,
            )
        } else {
            (
                0x12131b, 0x1a1c26, 0x0c0d13, 0x222532, 0xff7a7a, 0xefc66c, 0x65d98b,
            )
        };
        let current_tab = self.tab;
        let active_raw = self.active_text();
        let display_text = if active_raw.is_empty() {
            if self.loading {
                "Carregando…".to_string()
            } else {
                "Nenhum log disponível para esta execução.".to_string()
            }
        } else {
            log_suffix(active_raw, self.visible_lines).to_string()
        };
        let truncated = !active_raw.is_empty() && display_text.len() < active_raw.len();
        let has_content = !active_raw.is_empty();
        let visible_lines = self.visible_lines;
        let folder_busy = self.folder_busy;
        let confirm_delete = self.confirm_delete;
        let external = self.external_dir.is_some();

        let line_elements: Vec<_> = display_text
            .split('\n')
            .map(|raw| {
                let clean = strip_ansi(raw);
                let tone_color = match log_line_tone(&clean) {
                    LogTone::Error => rgb(error),
                    LogTone::Warning => rgb(warning),
                    LogTone::Success => rgb(success),
                    LogTone::Info => rgb(colors.text),
                };
                div().text_color(tone_color).child(if clean.is_empty() {
                    " ".into()
                } else {
                    clean
                })
            })
            .collect();

        let tab_button = |id: &'static str, label: &'static str, active: bool, target: LogTab| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .focusable()
                .cursor_pointer()
                .px(px(16. * scale))
                .py(px(6. * scale))
                .rounded_full()
                .when(active, |tab| {
                    tab.bg(Hsla::from(rgb(colors.accent)).opacity(0.22))
                })
                .text_color(rgb(if active { colors.text } else { colors.muted }))
                .text_size(px(13. * scale))
                .font_weight(FontWeight::BOLD)
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.tab = target;
                    s.visible_lines = 1000;
                    cx.notify();
                }))
                .child(label)
        };

        let window_control = |id: &'static str, drawing: &str, action: fn(&mut Window)| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .focusable()
                .cursor_pointer()
                .size(px(32.))
                .rounded(px(10.))
                .border_1()
                .border_color(colors.line)
                .bg(rgb(raised))
                .text_color(rgb(colors.muted))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .hover(|d| {
                    d.border_color(rgb(colors.accent))
                        .text_color(rgb(colors.text))
                })
                .child(icons::icon(cx, drawing).size(px(15.)))
                .on_click(move |_, window, _| action(window))
        };
        let header = div()
            .id("game-logs-titlebar")
            .flex()
            .flex_shrink_0()
            .h(px(52.))
            .pl(px(18.))
            .pr(px(12.))
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(colors.line)
            .bg(rgb(surface))
            .child(
                div()
                    .id("game-logs-titlebar-drag")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_grab()
                    .on_mouse_down(MouseButton::Left, |event, window, _| {
                        if event.click_count == 2 {
                            window.zoom_window();
                        } else {
                            window.start_window_move();
                        }
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(px(15. * scale))
                            .font_weight(FontWeight::BOLD)
                            .child(format!("Logs · {}", self.game_name)),
                    ),
            )
            .child(window_control("game-logs-minimize", "minimize", |w| {
                w.minimize_window()
            }))
            .child(window_control("game-logs-maximize", "maximize", |w| {
                w.zoom_window()
            }))
            .child(window_control(
                "game-logs-close",
                "close",
                Window::remove_window,
            ));

        let folder_bar = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                button(
                    cx,
                    "game-logs-open-folder",
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(icons::icon(cx, "folder").size(px(15.)))
                        .child(if folder_busy {
                            "Aguarde…"
                        } else {
                            "Abrir pasta dos logs"
                        }),
                )
                .debug_selector(|| "game-logs-open-folder".into())
                .when(!folder_busy, |d| {
                    d.on_click(cx.listener(|s, _, _, cx| s.open_game_logs_folder(cx)))
                })
                .when(folder_busy, |d| d.opacity(0.45)),
            )
            .child(
                div()
                    .id("game-logs-delete")
                    .debug_selector(|| "game-logs-delete".into())
                    .focusable()
                    .w(px(54.))
                    .h(px(40.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(colors.line)
                    .bg(colors.card2)
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!folder_busy, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(rgba(0xef444424)).border_color(rgba(0xef444460)))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.confirm_delete = true;
                                cx.notify();
                            }))
                    })
                    .when(folder_busy, |d| d.opacity(0.45))
                    .child(
                        icons::icon(cx, "library-trash")
                            .size(px(15.))
                            .text_color(rgb(error)),
                    ),
            )
            .when(self.deleted_notice, |d| {
                d.child(
                    div()
                        .text_size(px(12.5 * scale))
                        .text_color(rgb(0x34d399))
                        .child(if external {
                            "Registros salvos limpos."
                        } else {
                            "Pasta de logs excluída."
                        }),
                )
            })
            .when_some(self.folder_error.clone(), |d, err| {
                d.child(
                    div()
                        .text_size(px(12.5 * scale))
                        .text_color(rgb(0xf87171))
                        .child(err),
                )
            });

        let output = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .rounded(px(12.))
            .border_1()
            .border_color(colors.line)
            .bg(rgb(terminal))
            .overflow_hidden()
            .child(
                div()
                    .id("game-logs-output")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(16.))
                    .pt(px(8.))
                    .pb(px(14.))
                    .font_family("DejaVu Sans Mono")
                    .text_size(px(12.5 * scale))
                    .line_height(px(19.4 * scale))
                    .flex()
                    .flex_col()
                    .children(line_elements),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .flex_wrap()
                    .items_center()
                    .gap(px(14.))
                    .px(px(10.))
                    .py(px(9.))
                    .text_size(px(11.5 * scale))
                    .child(div().text_color(rgb(error)).child("Erro"))
                    .child(div().text_color(rgb(warning)).child("Alerta"))
                    .child(div().text_color(rgb(success)).child("Sucesso"))
                    .child("Informação")
                    .when(!self.loading, |footer| {
                        footer.child(
                            div()
                                .id("game-logs-size")
                                .ml_auto()
                                .text_color(rgb(colors.muted))
                                .child(format!(
                                    "{} carregados",
                                    format_transfer_bytes(active_raw.len() as f64)
                                )),
                        )
                    }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(10.))
                    .right(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(self.copied_notice, |d| {
                        d.child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(success))
                                .child("Copiado"),
                        )
                    })
                    .child(
                        button(
                            cx,
                            "game-logs-copy",
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(icons::icon(cx, "library-copy").size(px(15.)))
                                .child("Copiar"),
                        )
                        .debug_selector(|| "game-logs-copy".into())
                        .h(px(32.))
                        .bg(rgb(raised))
                        .border_color(colors.line)
                        .font_weight(FontWeight::BOLD)
                        .when(has_content, |d| {
                            d.on_click(cx.listener(|s, _, _, cx| s.copy_game_logs(cx)))
                        })
                        .when(!has_content, |d| d.opacity(0.45)),
                    ),
            );

        let body = div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .px(px(18.))
            .pt(px(14.))
            .pb(px(16.))
            .gap(px(10.))
            .child(
                    div().flex().child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .p(px(4.))
                            .rounded_full()
                            .border_1()
                            .border_color(colors.line)
                            .bg(rgb(surface))
                            .child(tab_button(
                                "game-logs-tab-current",
                                "Atual",
                                current_tab == LogTab::Current,
                                LogTab::Current,
                            ))
                            .child(tab_button(
                                "game-logs-tab-previous",
                                "Anterior",
                                current_tab == LogTab::Previous,
                                LogTab::Previous,
                            )),
                    ),
            )
            .child(folder_bar.my(px(8.)))
            .child(
                div()
                    .text_size(px(12.5 * scale))
                    .text_color(rgb(colors.muted))
                    .child(if external {
                        "Mostra os registros de execução disponíveis e os logs de mods do jogo."
                    } else {
                        "Atualiza durante a execução. Mantém a última execução e um backup da anterior."
                    }),
            )
            .child(match self.error.clone() {
                Some(err) => div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(rgba(0xef444418))
                    .border_1()
                    .border_color(rgba(0xef444444))
                    .text_color(rgb(0xf87171))
                    .child(err)
                    .into_any_element(),
                None => output.into_any_element(),
            })
            .when(truncated || visible_lines > 1000, |body| {
                body.child(
                    div().flex().gap(px(8.))
                        .when(truncated, |d| {
                            d.child(button(cx, "game-logs-load-more", "Carregar mais 1.000 linhas")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.visible_lines += 1000;
                                    cx.notify();
                                })))
                        })
                        .when(visible_lines > 1000, |d| {
                            d.child(button(cx, "game-logs-last-1000", "Mostrar últimas 1.000")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.visible_lines = 1000;
                                    cx.notify();
                                })))
                        }),
                )
            });

        div()
            .id("game-logs-window")
            .debug_selector(|| "game-logs-window".into())
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .overflow_hidden()
            .when(!window.is_maximized(), |d| d.rounded(px(14.)))
            .clip_corners()
            .border_1()
            .border_color(colors.line)
            .bg(rgb(background))
            .text_color(rgb(colors.text))
            .font_family(crate::widgets::typography::BODY)
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    s.escape(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(header)
            .child(body)
            .children(crate::screens::window_frame::resize_handles(window))
            .when(confirm_delete, |root| {
                root.child(
                    div()
                        .id("game-logs-delete-confirm-overlay")
                        .occlude()
                        .absolute()
                        .inset_0()
                        .bg(rgba(0x050810a8))
                .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .w(px(460.))
                                .max_w(relative(0.9))
                                .p(px(22.))
                                .rounded(px(18.))
                                .border_1()
                                .border_color(colors.line)
                                .bg(rgb(colors.surface))
                                .flex()
                                .flex_col()
                                .gap(px(12.))
                                .child(
                                    div()
                                        .text_size(px(17. * scale))
                                        .font_weight(FontWeight::BOLD)
                                        .child("Excluir logs deste jogo?"),
                                )
                                .child(
                                    div()
                                        .text_size(px(13. * scale))
                                        .line_height(px(19.5 * scale))
                                        .text_color(rgb(colors.muted))
                                        .child(if external {
                                            "Exclui os registros atuais e anteriores guardados pelo PeliGames. Os arquivos dos mods permanecem na pasta do jogo."
                                        } else {
                                            "A pasta de logs deste jogo será apagada por completo, incluindo os registros atuais e anteriores. O jogo, os saves, os perfis e os backups serão preservados. Novos logs serão criados na próxima execução."
                                        }),
                                )
                                .child(
                                    div()
                                        .mt(px(8.))
                                        .flex()
                                        .justify_end()
                                        .gap(px(10.))
                                        .child(button(cx, "game-logs-delete-cancel", "Cancelar").on_click(
                                            cx.listener(|s, _, w, cx| {
                                                                                                s.confirm_delete = false;
                                                w.focus(&s.focus);
                                                cx.notify();
                                            }),
                                        ))
                                        .child(
                                            button(cx, "game-logs-delete-confirm", "Excluir logs")
                                                .debug_selector(|| "game-logs-delete-confirm".into())
                                                .bg(rgba(0xef444430))
                                                .border_color(rgba(0xef444480))
                                                .on_click(cx.listener(|s, _, w, cx| {
                                                                                                        w.focus(&s.focus);
                                                    s.confirm_delete_game_logs(cx);
                                                })),
                                        ),
                                ),
                        ),
                )
            })
            .children(self.retro_screen.layer(true))
    }
}
