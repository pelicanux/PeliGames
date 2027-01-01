use super::*;
impl Shell {
    pub(crate) fn winetricks_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.details_runtime.winetricks.as_ref()?;
        let p = palette(cx);
        let scale = self.preferences.scale;
        let busy = state.operation.is_some();
        let accent = Hsla::from(rgb(p.accent));
        let search = state.search.read(cx).content.to_lowercase();
        let search = search.trim();
        let visible = state
            .packages
            .iter()
            .filter(|package| {
                state.filter.includes(package)
                    && (state.filter == Filter::Installed || !search.is_empty())
                    && (search.is_empty()
                        || package.id.contains(search)
                        || package.title.to_lowercase().contains(search))
            })
            .collect::<Vec<_>>();
        let control = |cx: &App, id, glyph: &str, label, disabled| {
            crate::widgets::dialog::form::action(cx, id, glyph, label, false, disabled)
        };
        let external = control(
            cx,
            "winetricks-external",
            "hub-externallink",
            self.wt("open_winetricks"),
            busy,
        )
        .when(!busy, |b| {
            b.on_click(cx.listener(|s, _, _, cx| s.run_winetricks(Action::Interface, cx)))
        });
        let remove = control(
            cx,
            "winetricks-uninstall",
            "library-trash",
            self.wt("uninstall_components"),
            busy,
        )
        .when(!busy, |b| {
            b.on_click(cx.listener(|s, _, _, cx| s.run_winetricks(Action::Uninstaller, cx)))
        });
        let mut filters = div().flex().flex_wrap().gap(px(7.));
        for (filter, label) in [
            (Filter::All, "all"),
            (Filter::Components, "dlls_and_components"),
            (Filter::Fonts, "fonts"),
            (Filter::Installed, "installed"),
        ] {
            let count = state
                .packages
                .iter()
                .filter(|package| filter.includes(package))
                .count();
            filters = filters.child(
                button_frame(cx, SharedString::from(format!("winetricks-filter-{label}")))
                    .when(state.filter == filter, |d| {
                        d.bg(accent.opacity(0.16))
                            .border_color(accent.opacity(0.50))
                    })
                    .child(self.wt(label))
                    .child(div().text_color(rgb(p.muted)).child(count.to_string()))
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        if let Some(state) = shell.details_runtime.winetricks.as_mut() {
                            state.filter = filter;
                            state.visible = PAGE_SIZE;
                            state.components_scroll.scroll.set_offset(Point::default());
                            cx.notify();
                        }
                    })),
            );
        }
        let mut list = div()
            .id("winetricks-components")
            .flex()
            .flex_col()
            .gap(px(6.));
        for package in visible.iter().take(state.visible) {
            let checked = package.installed || state.selected.contains(&package.id);
            let id = package.id.clone();
            let available = !busy && !package.installed;
            list = list.child(
                div()
                    .id(SharedString::from(format!("winetricks-package-{id}")))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .px(px(11.))
                    .py(px(9.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(if checked {
                        accent.opacity(0.42)
                    } else {
                        p.line.into()
                    })
                    .bg(if checked {
                        accent.opacity(0.11)
                    } else {
                        p.card.into()
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(16.))
                            .flex_shrink_0()
                            .rounded(px(4.))
                            .border_1()
                            .border_color(p.line)
                            .when(checked, |d| {
                                d.bg(accent).child(
                                    icon(cx, "interface-check")
                                        .size(px(12.))
                                        .text_color(white()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(id.clone()))
                            .child(
                                div()
                                    .text_size(px(12. * scale))
                                    .text_color(rgb(p.muted))
                                    .child(package.title.clone()),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11. * scale))
                            .text_color(rgb(p.muted))
                            .child(self.wt(if package.installed {
                                "installed_2"
                            } else if package.category == "fonts" {
                                "font"
                            } else {
                                "dll_component"
                            })),
                    )
                    .when(available, |d| {
                        d.cursor_pointer()
                            .hover(|d| d.bg(accent.opacity(0.17)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if let Some(state) = s.details_runtime.winetricks.as_mut()
                                    && state.operation.is_none()
                                    && !state.selected.remove(&id)
                                    && state.selected.len() < 40
                                {
                                    state.selected.insert(id.clone());
                                }
                                cx.notify();
                            }))
                    }),
            );
        }
        if visible.is_empty() && !busy {
            let key = if search.is_empty() && state.filter == Filter::Installed {
                "no_components_installed_in_this_prefix"
            } else if search.is_empty() {
                "enter_a_dll_font_or_dependency_name_to_search"
            } else {
                "no_components_found"
            };
            list = list.child(
                div()
                    .py(px(12.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_color(rgb(p.muted))
                    .child(self.wt(key)),
            );
        } else if visible.len() > state.visible {
            list = list.child(
                button_frame(cx, "winetricks-more")
                    .child(
                        self.wt("show_more_results_of")
                            .replace(
                                "{{math_min_visiblecount_filtered_leng}}",
                                &state.visible.to_string(),
                            )
                            .replace("{{filtered_length}}", &visible.len().to_string()),
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        if let Some(state) = s.details_runtime.winetricks.as_mut() {
                            state.visible += PAGE_SIZE;
                        }
                        cx.notify();
                    })),
            );
        }
        let proton = std::path::Path::new(&state.proton)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&state.proton)
            .to_owned();
        let toolbar = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .gap(px(10.))
            .px(px(20.))
            .pt(px(16.))
            .pb(px(10.))
            .child(
                div()
                    .text_size(px(13. * scale))
                    .text_color(rgb(p.muted))
                    .child(self.wt("install_dlls_fonts_and_dependencies_in_this_game_s_prefix")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(external)
                    .child(remove)
                    .child(
                        div()
                            .px(px(9.))
                            .py(px(5.))
                            .rounded_full()
                            .border_1()
                            .border_color(p.line)
                            .child(proton),
                    ),
            )
            .child(
                div()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(p.line)
                    .overflow_hidden()
                    .child(state.search.clone()),
            )
            .child(filters);
        if let Some(error) = &state.error {
            list = list.child(div().text_color(rgb(0xf87171)).child(error.clone()));
        }
        let body = div().min_h_0().flex().flex_col().child(toolbar).child(
            div()
                .relative()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("winetricks-component-viewport")
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&state.components_scroll.scroll)
                        .px(px(20.))
                        .pb(px(16.))
                        .child(list),
                )
                .children(self.winetricks_scrollbar(
                    "winetricks-components-scrollbar",
                    &state.components_scroll,
                    |state| &mut state.components_scroll,
                    cx,
                )),
        );
        let log = control(
            cx,
            "winetricks-log-toggle",
            "menu-document",
            self.wt("technical_log"),
            false,
        )
        .on_click(cx.listener(|s, _, _, cx| {
            if let Some(state) = s.details_runtime.winetricks.as_mut() {
                state.show_log = !state.show_log;
            }
            cx.notify();
        }));
        let mut footer = div().flex().flex_col().gap(px(10.));
        if busy || !state.phase.is_empty() || state.error.is_some() {
            footer = footer.child(self.winetricks_progress(cx, state));
        }
        let mut actions = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(log);
        let selection = self
            .wt("selected")
            .replace("{{selection_length}}", &state.selected.len().to_string());
        actions = actions.child(div().flex_1().text_color(rgb(p.muted)).child(if busy {
            String::new()
        } else {
            selection
        }));
        if busy {
            actions = actions.child(
                control(cx, "winetricks-cancel", "", self.wt("cancel"), state.cancelling)
                    .on_click(cx.listener(|s, _, _, cx| s.cancel_winetricks(cx))),
            );
        } else if state.packages.is_empty() {
            actions = actions.child(
                control(cx, "winetricks-retry", "repair", self.wt("try_again"), false)
                    .on_click(cx.listener(|s, _, _, cx| s.run_winetricks(Action::Catalog, cx))),
            );
        }
        let disabled = busy || state.selected.is_empty();
        actions = actions.child(
            crate::widgets::dialog::form::action(
                cx,
                "winetricks-install",
                "download",
                self.wt("install_selected"),
                true,
                disabled,
            )
            .when(!disabled, |d| {
                d.on_click(cx.listener(|shell, _, _, cx| {
                    if let Some(state) = shell.details_runtime.winetricks.as_ref() {
                        let selection = state.selected.iter().cloned().collect();
                        shell.run_winetricks(Action::Install(selection), cx);
                    }
                }))
            }),
        );
        let technical_log = state.show_log.then(|| self.winetricks_log(state, cx));
        let top = px(crate::screens::titlebar::height(cx));
        Some(crate::widgets::dialog::form::modal(
            cx,
            crate::widgets::dialog::form::Frame {
                id: "winetricks-modal",
                close_id: "winetricks-close",
                icon: "menu-cube",
                top,
                title: format!("Winetricks · {}", state.game.info.name),
                focus: &state.focus,
                material: &state.material,
                busy,
                scroll_body: false,
            },
            body,
            footer.children(technical_log).child(actions),
            Self::close_winetricks,
        ))
    }

    fn winetricks_progress(&self, cx: &App, state: &State) -> Div {
        let p = palette(cx);
        let accent = Hsla::from(rgb(p.accent));
        let busy = state.operation.is_some();
        let phase = if state.cancelling {
            "cancelling_operation"
        } else if state.phase.is_empty() {
            "unable_to_finish"
        } else {
            state.phase
        };
        let percent = match phase {
            "downloading_file" => state.download_percent,
            "operation_complete" => Some(100.),
            _ => None,
        };
        let hint = match phase {
            "cancelling_operation" => "stopping_this_operation_s_processes_please_wait",
            "operation_cancelled" => {
                "execution_was_interrupted_existing_changes_were_not_reverted_the_component_may_need_repa"
            }
            "installing_components" => {
                "some_installers_open_their_own_window_follow_its_instructions"
            }
            "downloading_file" => "the_percentage_refers_only_to_the_current_download",
            "operation_complete" => "this_prefix_s_component_list_has_been_refreshed",
            "unable_to_finish" => "check_the_technical_log_below_before_retrying",
            "winetricks_is_open" => "finish_the_operation_in_the_winetricks_window_to_continue",
            "uninstaller_is_open" => {
                "select_the_component_in_the_opened_window_and_choose_remove_close_it_to_continue"
            }
            _ => "follow_the_operation_here_details_are_in_the_technical_log",
        };
        let indicator = percent
            .filter(|_| busy)
            .map(|value| format!("{value:.0}%"))
            .or_else(|| busy.then(|| self.wt("in_progress")));

        div()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap(px(10.))
                    .text_size(px(11. * p.text_scale))
                    .text_color(rgb(p.muted))
                    .child(self.wt(if busy { "progress" } else { "result" }))
                    .children(indicator.map(|label| div().child(label))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(phase == "unable_to_finish", |d| d.text_color(rgb(0xf87171)))
                    .child(self.wt(phase))
                    .when_some(
                        state
                            .active_component
                            .as_ref()
                            .filter(|_| !state.cancelling),
                        |d, component| {
                            d.child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .rounded(px(6.))
                                    .bg(p.card2)
                                    .px(px(7.))
                                    .text_size(px(11. * p.text_scale))
                                    .font_weight(FontWeight::NORMAL)
                                    .child(component.clone()),
                            )
                        },
                    ),
            )
            .child(
                div()
                    .text_size(px(12. * p.text_scale))
                    .text_color(rgb(p.muted))
                    .child(self.wt(hint)),
            )
            .when(busy || percent.is_some(), |d| {
                let fill = div().h_full().rounded_full().bg(accent);
                let fill = if let Some(percent) = percent {
                    fill.w(relative(percent / 100.)).into_any_element()
                } else if self.preferences.reduce_motion {
                    fill.w_full().opacity(0.5).into_any_element()
                } else {
                    let going = Animation::new(Duration::from_millis(1400)).repeat();
                    // The track is what moves for GPUI, as the segment leaves it at both ends.
                    div()
                        .absolute()
                        .inset_0()
                        .with_animation("winetricks-activity", going, move |track, t| {
                            let left = relative(-0.35 + 1.69 * t * t * (3. - 2. * t));
                            let segment = div().h_full().rounded_full().bg(accent);
                            track.child(segment.absolute().top_0().w(relative(0.32)).left(left))
                        })
                        .into_any_element()
                };
                d.child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(4.))
                        .mt(px(4.))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(accent.opacity(0.12))
                        .child(fill),
                )
            })
    }

    fn winetricks_log(&self, state: &State, cx: &mut Context<Self>) -> Div {
        div()
            .relative()
            .w_full()
            .rounded(px(8.))
            .bg(palette(cx).card2)
            .child(
                div()
                    .id("winetricks-log")
                    .max_h(px(120.))
                    .overflow_y_scroll()
                    .track_scroll(&state.log_scroll.scroll)
                    .py(px(9.))
                    .pl(px(9.))
                    .pr(px(18.))
                    .font_family("monospace")
                    .text_size(px(11. * self.preferences.scale))
                    .child(
                        state
                            .logs
                            .iter()
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .join("\n"),
                    ),
            )
            .children(self.winetricks_scrollbar(
                "winetricks-log-scrollbar",
                &state.log_scroll,
                |state| &mut state.log_scroll,
                cx,
            ))
    }

    fn winetricks_scrollbar(
        &self,
        id: &'static str,
        scrollbar: &ScrollbarState,
        select: fn(&mut State) -> &mut ScrollbarState,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        crate::widgets::scrollbar::vertical_scrollbar(
            id,
            scrollbar,
            6.,
            move |shell, hover, _| {
                if let Some(state) = shell.details_runtime.winetricks.as_mut() {
                    select(state).hover = hover;
                }
            },
            move |shell, y, _| {
                if let Some(state) = shell.details_runtime.winetricks.as_mut() {
                    select(state).start_thumb_drag(y);
                }
            },
            self.preferences.reduce_motion,
            cx,
        )
    }
}
