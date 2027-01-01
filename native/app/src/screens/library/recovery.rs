//! LibraryRecoveryDialog: selected roots, discovery, explicit selection and import.
use super::*;
use crate::widgets::{dialog::form, typography};
use peligames_desktop::library_recovery::Discovery;
#[derive(Default)]
pub(super) struct State {
    open: bool,
    busy: bool,
    roots: Vec<String>,
    plan: Option<Discovery>,
    selected: std::collections::BTreeSet<String>,
    error: Option<String>,
    material: crate::widgets::dialog::Material,
    focus: Option<FocusHandle>,
    return_focus: Option<FocusHandle>,
}
impl Shell {
    fn recovery_text(&self, key: &str) -> String {
        self.i18n.section("native-library-recovery", key)
    }
    pub(crate) fn open_library_recovery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_scanning || self.library_mutation_busy() || self.installation_busy {
            return;
        }
        let focus = cx.focus_handle();
        self.library_runtime.recovery = State {
            open: true,
            return_focus: window.focused(cx),
            focus: Some(focus.clone()),
            ..Default::default()
        };
        self.library_popup = None;
        window.focus(&focus);
        cx.notify();
    }
    fn close_recovery(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.library_runtime.recovery.busy {
            return;
        }
        if let Some(focus) = self.library_runtime.recovery.return_focus.take() {
            window.focus(&focus);
        }
        self.library_runtime.recovery = State::default();
        cx.notify();
    }
    fn pick_recovery_root(&mut self, cx: &mut Context<Self>) {
        if self.library_runtime.recovery.busy || self.library_runtime.recovery.roots.len() >= 8 {
            return;
        }
        self.library_runtime.recovery.busy = true;
        cx.notify();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: false,
            directories: true,
            multiple: false,
            accept_label: None,
            title: Some(self.recovery_text("title").into()),
        });
        cx.spawn(async move |this, cx| {
            let result = picker.await;
            let _ = this.update(cx, |s, cx| {
                s.library_runtime.recovery.busy = false;
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            let path = path.to_string_lossy().into_owned();
                            if !s.library_runtime.recovery.roots.contains(&path) {
                                s.library_runtime.recovery.roots.push(path);
                            }
                            s.search_recovery(cx);
                        }
                    }
                    Ok(Err(e)) => s.library_runtime.recovery.error = Some(e.to_string()),
                    _ => {}
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn search_recovery(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.library_runtime.recovery;
        if state.busy || state.roots.is_empty() {
            return;
        }
        state.busy = true;
        state.error = None;
        state.plan = None;
        state.selected.clear();
        let roots = state.roots.clone();
        let host = self.services.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.discover_recovery(roots) })
                .await;
            let _ = this.update(cx, |s, cx| {
                let state = &mut s.library_runtime.recovery;
                state.busy = false;
                match result {
                    Ok(plan) => {
                        state.selected = plan
                            .candidates
                            .iter()
                            .filter(|c| !c.registered && c.error.is_none())
                            .map(|c| c.directory.clone())
                            .collect();
                        state.plan = Some(plan);
                    }
                    Err(e) => state.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn import_recovery(&mut self, cx: &mut Context<Self>) {
        let state = &mut self.library_runtime.recovery;
        if state.busy || state.selected.is_empty() {
            return;
        }
        let Some(plan) = state.plan.clone() else {
            return;
        };
        let selected = state.selected.iter().cloned().collect::<Vec<_>>();
        state.busy = true;
        state.error = None;
        let host = self.services.clone();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.restore_recovery(&plan, &selected) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.library_runtime.recovery.busy = false;
                match result {
                    Ok((installations, games)) => {
                        s.library_runtime.recovery.open = false;
                        s.message = Some(format!(
                            "{}: {installations} / {games}",
                            s.recovery_text("done")
                        ));
                        s.rescan_library(cx);
                    }
                    Err(e) => s.library_runtime.recovery.error = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(crate) fn library_recovery_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = &self.library_runtime.recovery;
        if !state.open {
            return None;
        }
        let busy = state.busy;
        let colors = palette(cx);
        let scale = self.preferences.scale;
        let action = |id: &'static str,
                      glyph: &str,
                      label: String,
                      primary: bool,
                      enabled: bool,
                      cx: &mut Context<Self>| {
            form::action(cx, id, glyph, label, primary, !enabled)
                .h(px(36.))
                .rounded(px(10.))
                .text_size(px(13. * scale))
                .when(enabled, |b| {
                    b.focusable().tab_index(0).on_click(
                        cx.listener(move |s, _, window, cx| s.recovery_action(id, window, cx)),
                    )
                })
        };
        let mut body = div()
            .font_family(typography::BODY)
            .flex()
            .flex_col()
            .gap(px(14.))
            .line_height(relative(1.5))
            .child(self.recovery_text("intro"))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(action(
                        "recovery-add",
                        "details-folder",
                        self.recovery_text(if state.roots.is_empty() {
                            "select"
                        } else {
                            "add"
                        }),
                        false,
                        !busy && state.roots.len() < 8,
                        cx,
                    ))
                    .when(!state.roots.is_empty(), |d| {
                        d.child(action(
                            "recovery-search",
                            "",
                            self.recovery_text("search"),
                            false,
                            !busy,
                            cx,
                        ))
                    }),
            );
        for root in &state.roots {
            let path = root.clone();
            let key = path.clone();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(12. * scale))
                    .child(div().flex_1().min_w_0().truncate().child(path))
                    .child(
                        button(
                            cx,
                            SharedString::from(format!("recovery-root-{key}")),
                            icons::icon(cx, "close").size(px(14.)),
                        )
                        .focusable()
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !s.library_runtime.recovery.busy {
                                let state = &mut s.library_runtime.recovery;
                                state.roots.retain(|r| r != &key);
                                state.plan = None;
                                state.selected.clear();
                                cx.notify();
                            }
                        })),
                    ),
            );
        }
        body = body.child(
            div()
                .text_size(px(12. * scale))
                .text_color(rgb(colors.muted))
                .child(self.recovery_text("overlay")),
        );
        if busy {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icons::loading_ring(
                        cx,
                        px(16.),
                        self.preferences.reduce_motion,
                    ))
                    .child(self.recovery_text(if state.plan.is_some() {
                        "waiting"
                    } else {
                        "busy"
                    })),
            );
        }
        if let Some(plan) = &state.plan {
            let mut results = div()
                .id("recovery-results")
                .max_h(px(290.))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(8.));
            if plan.candidates.is_empty() {
                results = results.child(self.recovery_text("empty"));
            }
            for c in &plan.candidates {
                let key = c.directory.clone();
                let selected = state.selected.contains(&key);
                let enabled = !busy && !c.registered && c.error.is_none();
                let mut details = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(c.name.clone()),
                    )
                    .child(format!(
                        "{} · {} {}{}",
                        c.kind,
                        c.games,
                        self.recovery_text("games"),
                        if c.registered {
                            format!(" · {}", self.recovery_text("registered"))
                        } else {
                            String::new()
                        }
                    ))
                    .child(
                        div()
                            .text_size(px(12. * scale))
                            .text_color(rgb(colors.muted))
                            .truncate()
                            .child(c.directory.clone()),
                    );
                for warning in &c.warnings {
                    details = details.child(warning.clone());
                }
                if let Some(error) = &c.error {
                    details = details.child(div().text_color(rgb(0xf87171)).child(error.clone()));
                }
                results = results.child(
                    div()
                        .id(SharedString::from(format!("recovery-item-{key}")))
                        .when(enabled, |d| d.focusable().tab_index(0).cursor_pointer())
                        .flex()
                        .items_start()
                        .gap(px(10.))
                        .p(px(12.))
                        .rounded(px(12.))
                        .border_1()
                        .border_color(colors.line)
                        .bg(Hsla::from(rgb(colors.text)).opacity(0.04))
                        .child(
                            div()
                                .size(px(16.))
                                .mt(px(3.))
                                .flex_shrink_0()
                                .border_1()
                                .border_color(colors.line)
                                .rounded(px(3.))
                                .when(selected, |d| {
                                    d.bg(rgb(colors.accent))
                                        .child(icons::icon(cx, "interface-check").size(px(14.)))
                                }),
                        )
                        .child(details)
                        .on_click(cx.listener({
                            let key = key.clone();
                            move |s, _, _, cx| {
                                if enabled {
                                    s.toggle_recovery_candidate(&key, cx);
                                }
                            }
                        }))
                        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                            if enabled && ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                s.toggle_recovery_candidate(&key, cx);
                                cx.stop_propagation();
                            }
                        })),
                );
            }
            body = body.child(results);
            for warning in &plan.warnings {
                body = body.child(warning.clone());
            }
        }
        body = body.child(
            div()
                .text_size(px(12. * scale))
                .text_color(rgb(colors.muted))
                .child(self.recovery_text("note")),
        );
        if let Some(error) = &state.error {
            body = body.child(div().text_color(rgb(0xf87171)).child(error.clone()));
        }
        let import = if busy {
            self.recovery_text("waiting")
        } else if state.selected.is_empty() {
            self.recovery_text("import")
        } else {
            format!(
                "{} ({})",
                self.recovery_text("import"),
                state.selected.len()
            )
        };
        let actions = div()
            .font_family(typography::BODY)
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.))
            .child(action(
                "recovery-cancel",
                "",
                self.recovery_text("cancel"),
                false,
                !busy,
                cx,
            ))
            .child(action(
                "recovery-import",
                "",
                import,
                true,
                !busy && state.plan.is_some() && !state.selected.is_empty(),
                cx,
            ));
        let top = px(crate::screens::titlebar::height(cx));
        Some(form::modal_with_width(
            cx,
            form::Frame {
                id: "library-recovery-dialog",
                close_id: "recovery-close",
                icon: "details-folder",
                top,
                title: self.recovery_text("title"),
                focus: state.focus.as_ref()?,
                material: &state.material,
                busy,
                scroll_body: true,
            },
            body,
            actions,
            Self::close_recovery,
            px(600.),
        ))
    }
    fn toggle_recovery_candidate(&mut self, key: &str, cx: &mut Context<Self>) {
        let selected = &mut self.library_runtime.recovery.selected;
        if !selected.remove(key) {
            selected.insert(key.into());
        }
        cx.notify();
    }
    fn recovery_action(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "recovery-add" => self.pick_recovery_root(cx),
            "recovery-search" => self.search_recovery(cx),
            "recovery-import" => self.import_recovery(cx),
            _ => self.close_recovery(window, cx),
        }
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use crate::state::Shell;
    use gpui::{Modifiers, TestAppContext};
    #[gpui::test]
    fn toolbar_recovery_opens_discovers_imports_and_keeps_source_unchanged(
        cx: &mut TestAppContext,
    ) {
        let root = std::env::temp_dir().join(format!(
            "peligames-toolbar-recovery-ui-{}",
            std::process::id()
        ));
        let dir = root.join("source/Game");
        std::fs::create_dir_all(dir.join("drive_c")).unwrap();
        let exe = dir.join("drive_c/Game.exe");
        std::fs::write(&exe, b"fixture").unwrap();
        let record = serde_json::json!({"name":"Recovered fixture","directory":dir,"prefix":dir,"proton":"/fixture/runner","installer":"","cover_url":null,"entries":[{"name":"Recovered fixture","path":"peligames:recovery-ui","directory":dir,"executable":exe,"prefix":dir,"proton":"/fixture/runner","cover_url":null,"launcher":"PeliGames"}],"baseline":[]});
        let manifest = dir.join("installation.json");
        let before = serde_json::to_vec(&record).unwrap();
        std::fs::write(&manifest, &before).unwrap();
        let host = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        let target = cx.update(|_, cx| {
            view.read(cx).hints.anchors.borrow()["locate-library"]
                .bounds
                .get()
                .center()
        });
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("library-recovery-dialog").is_some());
        view.update(cx, |s, cx| {
            s.library_runtime.recovery.roots = vec![dir.to_string_lossy().into_owned()];
            s.search_recovery(cx);
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let s = view.read(cx);
            assert!(!s.library_runtime.recovery.busy);
            assert_eq!(s.library_runtime.recovery.selected.len(), 1);
        });
        let target = cx.debug_bounds("recovery-import").unwrap().center();
        cx.simulate_click(target, Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let s = view.read(cx);
            assert!(!s.library_runtime.recovery.open);
            assert_eq!(s.games.len(), 1);
        });
        assert_eq!(host.library().unwrap().len(), 1);
        assert_eq!(std::fs::read(manifest).unwrap(), before);
        std::fs::remove_dir_all(root).unwrap();
    }
}
