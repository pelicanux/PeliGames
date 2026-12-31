//! The choice of the Proton that runs the game, with the search in its list.
use super::{fields::frame, stages::Stage, *};

/// The most that the list takes. It opens upwards, where the form leaves room for it, and only
/// goes down when the panel is scrolled and there is less than this above.
const LIST_HEIGHT: f32 = 250.;
const GAP: f32 = 8.;

impl Shell {
    pub(super) fn proton_stage(&self, cx: &mut Context<Self>) -> Div {
        let scale = self.preferences.scale;
        let proton_hint =
            self.hints.register("installation-proton-info".into(), self.entry_text("protonHint"));
        let info = control(cx, "installation-proton-info")
            .tab_stop(false)
            .relative()
            .size(px(18.))
            .p_0()
            .child(icon(cx, "installation-info").size(px(16.)).text_color(rgb(palette(cx).muted)))
            .child(crate::widgets::hint::anchor(proton_hint))
            .on_hover(cx.listener(|s, over, _, cx| {
                if *over {
                    s.begin_hint("installation-proton-info", false, cx)
                } else {
                    s.hints.leave("installation-proton-info");
                    cx.notify();
                }
            }));
        let content = {
            let proton_anchor = self.installation_layout.proton_anchor.clone();
            div()
                .id("installation-proton-field")
                .min_w_0()
                .relative()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    frame()
                        .id("installation-proton")
                        .tab_index(0)
                        .focus(|style| style.border_color(rgb(palette(cx).accent)))
                        .debug_selector(|| "installation-proton".into())
                        .justify_between()
                        .text_size(px(13. * scale))
                        .cursor_pointer()
                        .child(crate::widgets::selection::anchor_tracker(proton_anchor.clone()))
                        .child(
                            div().flex_1().min_w_0().truncate().child(
                                self.installation_runners
                                    .iter()
                                    .find(|r| r.path == self.installation_proton)
                                    .map(|r| r.display_name())
                                    .unwrap_or_else(|| self.entry_text("selectProton")),
                            ),
                        )
                        .child(icon(cx, "chevronDown").size(px(12.)))
                        .on_click(cx.listener(|s, _, w, cx| {
                            s.installation_proton_open = !s.installation_proton_open;
                            if s.installation_proton_open {
                                let placeholder = s
                                    .i18n
                                    .section("ui-modern-game-options", "search_proton_versions");
                                let scale = s.preferences.scale;
                                let query = cx.new(|cx| {
                                    let mut input = crate::widgets::proton_picker::query(
                                        placeholder,
                                        scale,
                                        cx,
                                    );
                                    input.enable_tab_stop();
                                    input
                                });
                                s.installation_layout.query_subscription =
                                    Some(cx.observe(&query, |_, _, cx| cx.notify()));
                                query.focus_handle(cx).focus(w);
                                s.installation_layout.query = Some(query);
                            }
                            cx.notify();
                        })),
                )
                .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                    if e.keystroke.key == "escape" && s.installation_proton_open {
                        s.installation_proton_open = false;
                        cx.stop_propagation();
                        cx.notify();
                    }
                }))
                .when(self.installation_proton_open, |view| {
                    let Some(query) = self.installation_layout.query.clone() else {
                        return view;
                    };
                    let needle = query.read(cx).content.trim().to_lowercase();
                    let panel_focus = gpui::Hsla::from(rgb(palette(cx).accent)).opacity(0.22);
                    let rows = self
                        .installation_runners
                        .iter()
                        .enumerate()
                        .filter(|(_, runner)| {
                            needle.is_empty() || runner.name.to_lowercase().contains(&needle)
                        })
                        .map(|(index, runner)| {
                            let path = runner.path.clone();
                            crate::widgets::selection::compact_option(
                                div()
                                    .id(SharedString::from(format!("installation-runner-{index}")))
                                    .tab_index(0)
                                    .focus(|d| d.bg(panel_focus))
                                    .debug_selector(move || format!("installation-runner-{index}"))
                                    .flex()
                                    .cursor_pointer(),
                                runner.display_name(),
                                self.installation_proton == runner.path,
                                scale,
                                cx,
                            )
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.installation_proton = path.clone();
                                s.installation_proton_open = false;
                                cx.notify();
                            }))
                            .into_any_element()
                        })
                        .collect::<Vec<_>>();
                    let manage = crate::widgets::button(
                        cx,
                        "installation-proton-manage",
                        self.i18n.section("ui-modern-game-options", "manage_versions"),
                    )
                    .w_full()
                    .justify_start()
                    .tab_index(0)
                    .focus(|d| d.bg(panel_focus))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.installation_proton_open = false;
                        s.activate_navigation(
                            crate::navigation::NavDestination::Settings(
                                crate::navigation::SettingsPage::Protons,
                            ),
                            cx,
                        );
                    }))
                    .into_any_element();
                    let trigger_anchor = proton_anchor.clone();
                    let above = proton_anchor.get().top() >= px(LIST_HEIGHT + 2. * GAP);
                    view.child(
                        deferred(
                            crate::widgets::selection::compact_surface(
                                cx,
                                "installation-runners-list".into(),
                                0.,
                            )
                            .debug_selector(|| "installation-runners-list".into())
                            .absolute()
                            .left_0()
                            .map(|list| {
                                if above {
                                    list.bottom(relative(1.)).mb(px(GAP))
                                } else {
                                    list.top(relative(1.)).mt(px(GAP))
                                }
                            })
                            .w_full()
                            .on_mouse_down_out(cx.listener(
                                move |s, event: &MouseDownEvent, _, cx| {
                                    if trigger_anchor.get().contains(&event.position) {
                                        return;
                                    }
                                    if s.installation_proton_open {
                                        s.installation_proton_open = false;
                                        cx.notify();
                                    }
                                },
                            ))
                            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                if e.keystroke.key == "escape" && s.installation_proton_open {
                                    s.installation_proton_open = false;
                                    cx.stop_propagation();
                                    cx.notify();
                                }
                            }))
                            .child(
                                crate::widgets::proton_picker::content(
                                    query,
                                    rows,
                                    manage,
                                    self.entry_text("noInstalledProtons"),
                                    LIST_HEIGHT,
                                    scale,
                                    cx,
                                ),
                            ),
                        )
                        .with_priority(450),
                    )
                })
        };
        self.stage(Stage::Proton, "proton", Some(info.into_any_element()), content, cx)
    }
}
