//! Original requestDraftExit / ConfirmModal behavior for an unfinished installation draft.
use crate::{
    navigation::{NavDestination, Route},
    state::Shell,
    widgets::{button, icons::icon, palette},
};
use gpui::{prelude::*, *};

#[derive(Default)]
pub(crate) struct State {
    pending: Option<NavDestination>,
    discarding: bool,
    focus: Option<[FocusHandle; 2]>,
    return_focus: Option<FocusHandle>,
    focus_requested: bool,
    material: crate::widgets::dialog::Material,
}
impl Shell {
    /// Whether leaving now would discard what the user typed or interrupt the panel.
    pub(crate) fn installation_holds_page(&self, cx: &App) -> bool {
        self.installation_guard.pending.is_some()
            || self.installation_panel_closing()
            || (self.route == Route::Install
                && (self.installation_busy || self.installation_unfinished(cx)))
    }
    fn installation_unfinished(&self, cx: &App) -> bool {
        !self.game_name.read(cx).content.trim().is_empty()
            || !self.game_path.read(cx).content.trim().is_empty()
            || !self.game_directory.read(cx).content.trim().is_empty()
            || !self.installation_proton.is_empty()
            || self.installation_reserved.is_some()
    }
    pub(crate) fn guard_installation_exit(
        &mut self,
        target: NavDestination,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.installation_guard.pending.is_some() || self.installation_panel_closing() {
            return true;
        }
        if self.route != Route::Install {
            return false;
        }
        if self.installation_busy {
            return true;
        }
        if !self.installation_unfinished(cx) {
            return false;
        }
        self.installation_guard.pending = Some(target);
        self.installation_guard.focus = Some([cx.focus_handle(), cx.focus_handle()]);
        self.installation_guard.focus_requested = true;
        self.installation_proton_open = false;
        cx.notify();
        true
    }
    fn keep_installation_draft(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.installation_guard.discarding {
            return;
        }
        self.installation_guard.pending = None;
        if let Some(focus) = self.installation_guard.return_focus.take() {
            window.focus(&focus);
        }
        cx.notify();
    }
    fn discard_installation_draft(&mut self, cx: &mut Context<Self>) {
        if self.installation_guard.discarding || self.installation_busy {
            return;
        }
        let Some(target) = self.installation_guard.pending else {
            return;
        };
        self.installation_guard.discarding = true;
        let reserved = self.installation_reserved.clone();
        let service = self.services.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    if let Some(path) = reserved {
                        service.release_installation_destination(&path)?;
                    }
                    Ok::<(), String>(())
                })
                .await;
            let _ = this.update(cx, |s, cx| {
                s.installation_guard.discarding = false;
                if let Err(error) = result {
                    s.message = Some(error);
                    cx.notify();
                    return;
                }
                s.installation_guard.pending = None;
                s.installation_guard.return_focus = None;
                let finish = move |s: &mut Shell, cx: &mut Context<Shell>| {
                    s.clear_installation_draft(cx);
                    s.route = Route::Library;
                    s.activate_navigation(target, cx);
                    cx.notify();
                };
                if target == NavDestination::Page(Route::Library) {
                    s.leave_installation_panel(cx, finish);
                } else {
                    finish(s, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }
    pub(crate) fn clear_installation_draft(&mut self, cx: &mut Context<Self>) {
        self.installation_reserved = None;
        self.installation_proton.clear();
        self.game_name.update(cx, |i, cx| i.clear(cx));
        self.game_path.update(cx, |i, cx| i.clear(cx));
        self.game_directory.update(cx, |i, cx| i.clear(cx));
        self.installation_artwork = Default::default();
    }

    pub(crate) fn installation_discard_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.installation_guard.pending?;
        let focus = self.installation_guard.focus.as_ref()?.clone();
        if self.installation_guard.focus_requested {
            self.installation_guard.return_focus = window.focused(cx);
            window.focus(&focus[0]);
            self.installation_guard.focus_requested = false;
        }
        let busy = self.installation_guard.discarding;
        let cancel = button(
            cx,
            "installation-keep-editing",
            self.entry_text("keepEditing"),
        )
        .focusable()
        .track_focus(&focus[0])
        .h(px(38.))
        .on_click(cx.listener(|s, _, w, cx| s.keep_installation_draft(w, cx)))
        .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
            if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                s.keep_installation_draft(w, cx);
                cx.stop_propagation();
            }
        }));
        let confirm = button(
            cx,
            "installation-discard-draft",
            self.entry_text("discardDraft"),
        )
        .focusable()
        .track_focus(&focus[1])
        .h(px(38.))
        .bg(rgb(0x10b981))
        .text_color(white())
        .on_click(cx.listener(|s, _, _, cx| s.discard_installation_draft(cx)))
        .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
            if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                s.discard_installation_draft(cx);
                cx.stop_propagation();
            }
        }));
        Some(
            div()
                .id("installation-discard-overlay")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000b3)).backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("installation-discard-dialog")
                        .relative()
                        .w(px(450.))
                        .max_w(relative(0.95))
                        .rounded(px(22.))
                        .font_family(crate::widgets::typography::BODY)
                        .text_color(rgb(palette(cx).text))
                        .child(self.installation_guard.material.layer(palette(cx)))
                        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                            match e.keystroke.key.as_str() {
                                "escape" => {
                                    s.keep_installation_draft(w, cx);
                                    cx.stop_propagation();
                                }
                                "tab" => {
                                    w.focus(if focus[0].is_focused(w) {
                                        &focus[1]
                                    } else {
                                        &focus[0]
                                    });
                                    cx.stop_propagation();
                                }
                                _ => {}
                            }
                        }))
                        .child(
                            div()
                                .relative()
                                .px(px(24.))
                                .pt(px(22.))
                                .pb(px(16.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(icon(cx, "runner-warning").size(px(24.)))
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(18.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(self.entry_text("unfinishedTitle")),
                                )
                                .child(
                                    button(
                                        cx,
                                        "installation-discard-close",
                                        icon(cx, "close").size(px(15.)),
                                    )
                                    .size(px(28.))
                                    .p_0()
                                    .rounded_full()
                                    .on_click(
                                        cx.listener(|s, _, w, cx| s.keep_installation_draft(w, cx)),
                                    ),
                                ),
                        )
                        .child(
                            div()
                                .relative()
                                .px(px(24.))
                                .pb(px(28.))
                                .text_size(px(14.))
                                .line_height(relative(1.5))
                                .child(self.entry_text("unfinishedMessage")),
                        )
                        .child(
                            div()
                                .relative()
                                .px(px(24.))
                                .pb(px(22.))
                                .flex()
                                .justify_end()
                                .gap(px(8.))
                                .when(busy, |d| d.opacity(0.5))
                                .child(cancel)
                                .child(confirm),
                        ),
                )
                .into_any_element(),
        )
    }
}
