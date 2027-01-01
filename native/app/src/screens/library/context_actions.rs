//! Context-menu changes preserve game files.
use super::*;
use peligames_desktop::achievements::Deed;
impl Shell {
    pub(crate) fn library_mutation_busy(&self) -> bool {
        self.library_runtime.mutation_busy
            || self.library_uninstall.busy()
            || self.library_copy.busy()
    }
    pub(crate) fn close_library_remove(&mut self, cx: &mut Context<Self>) {
        self.library_runtime.remove_target = None;
        cx.notify();
    }
    pub(super) fn pick_library_cover(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.games.get(index).cloned() else {
            return;
        };
        let picker = cx.prompt_for_paths(PathPromptOptions {
            file_filter: None,
            files: true,
            directories: false,
            multiple: false,
            accept_label: None,
            title: Some(self.i18n.section("gameGrid", "changeCover").into()),
        });
        let host = self.services.clone();
        cx.spawn(async move |this, cx| match picker.await {
            Ok(Ok(Some(paths))) => {
                if let Some(path) = paths.first().cloned() {
                    let request = game.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let mut reader = image::ImageReader::open(&path)
                                .map_err(|e| e.to_string())?
                                .with_guessed_format()
                                .map_err(|e| e.to_string())?;
                            let mut limits = image::Limits::default();
                            limits.max_alloc = Some(64 * 1024 * 1024);
                            reader.limits(limits);
                            reader.decode().map_err(|e| e.to_string())?;
                            peligames_desktop::library_overrides::change_cover(
                                host.root(),
                                &request,
                                &path,
                            )
                        })
                        .await;
                    let _ = this.update(cx, |s, cx| s.cover_change_finished(&game, result, cx));
                }
            }
            Ok(Err(e)) => {
                let _ = this.update(cx, |s, cx| {
                    s.message = Some(e.to_string());
                    cx.notify();
                });
            }
            _ => {}
        })
        .detach();
    }
    pub(super) fn reset_library_cover(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(game) = self.games.get(index).cloned() else {
            return;
        };
        let host = self.services.clone();
        let request = game.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    peligames_desktop::library_overrides::reset_cover(host.root(), &request)
                })
                .await;
            let _ = this.update(cx, |s, cx| s.cover_change_finished(&game, result, cx));
        })
        .detach();
    }
    fn cover_change_finished(
        &mut self,
        game: &LibraryGame,
        result: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(()) => {
                self.library_runtime
                    .artwork_resolved
                    .remove(&model::identity(game));
                self.clear_cover();
                self.achieve(Deed::ChangeCover, cx);
                self.rescan_library(cx);
            }
            Err(e) => {
                self.message = Some(format!(
                    "{}: {e}",
                    self.i18n.section("gameGrid", "coverErrorTitle")
                ))
            }
        }
        cx.notify();
    }
    fn confirm_library_remove(&mut self, cx: &mut Context<Self>) {
        if self.library_runtime.mutation_busy || self.installation_busy {
            return;
        }
        let Some(game) = self.library_runtime.remove_target.clone() else {
            return;
        };
        self.library_runtime.mutation_busy = true;
        let host = self.services.clone();
        cx.spawn(async move |this, cx| {
            let request = game.clone();
            let result = cx
                .background_executor()
                .spawn(async move { host.remove_library_entry(request.id()) })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.library_runtime.mutation_busy = false;
                match result {
                    Ok(games) => {
                        s.set_library_games(games);
                        s.library_runtime.remove_target = None;
                        s.clear_cover();
                    }
                    Err(e) => s.message = Some(e),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
    pub(crate) fn library_remove_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.library_runtime.remove_target.is_none() {
            if let Some(handle) = self.library_runtime.remove_return_focus.take() {
                window.focus(&handle);
            }
            self.library_runtime.remove_focus = None;
            return None;
        }
        let focus = self.library_runtime.remove_focus.as_ref()?;
        if !focus.contains_focused(window, cx) {
            window.focus(focus);
        }
        let target = self.library_runtime.remove_target.as_ref()?;
        use crate::widgets::dialog::form;

        let colors = palette(cx);
        let busy = self.library_runtime.mutation_busy;
        let can_confirm = !busy && !self.installation_busy;
        let t = |key| self.i18n.section("native-cover-menu", key);
        let danger = Hsla::from(rgb(if colors.light { 0xb91c1c } else { 0xf87171 }));
        let body = div()
            .font_family(typography::BODY)
            .line_height(px(20. * colors.text_scale))
            .child(t("removeBody").replace("{name}", &target.info.name));
        let actions = div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.))
            .child(
                form::action(cx, "library-remove-cancel", "", t("cancel"), false, busy).when(
                    !busy,
                    |d| {
                        d.focusable()
                            .tab_index(0)
                            .on_click(cx.listener(|s, _, w, cx| s.dismiss_library_remove(w, cx)))
                            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                                    s.dismiss_library_remove(w, cx);
                                    cx.stop_propagation();
                                }
                            }))
                    },
                ),
            )
            .child(
                button_frame(cx, "library-remove-confirm")
                    .debug_selector(|| "library-remove-confirm".into())
                    .h(px(32.))
                    .rounded(px(9.))
                    .font_weight(FontWeight::MEDIUM)
                    .when(!can_confirm, |d| d.opacity(0.45).cursor_default())
                    .bg(danger.opacity(0.12))
                    .border_color(danger.opacity(0.45))
                    .text_color(danger)
                    .gap(px(7.))
                    .child(
                        icons::icon(cx, "library-trash")
                            .size(px(15.))
                            .text_color(danger),
                    )
                    .child(t("remove"))
                    .when(can_confirm, |d| {
                        d.focusable()
                            .tab_index(0)
                            .focus(|d| d.border_color(danger))
                            .hover(|d| d.bg(danger.opacity(0.20)).border_color(danger))
                            .on_click(cx.listener(|s, _, _, cx| s.confirm_library_remove(cx)))
                            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                                    s.confirm_library_remove(cx);
                                    cx.stop_propagation();
                                }
                            }))
                    }),
            );

        let top = px(crate::screens::titlebar::height(cx));
        Some(form::modal_with_width(
            cx,
            form::Frame {
                id: "library-remove-dialog",
                close_id: "library-remove-close",
                icon: "library-trash",
                top,
                title: t("removeTitle"),
                focus,
                material: &self.library_runtime.remove_material,
                busy,
                scroll_body: true,
            },
            body,
            actions,
            Self::dismiss_library_remove,
            px(520.),
        ))
    }

    fn dismiss_library_remove(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if !self.library_runtime.mutation_busy {
            self.close_library_remove(cx);
        }
    }
}
