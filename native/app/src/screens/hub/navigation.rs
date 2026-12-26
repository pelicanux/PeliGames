use super::*;
impl Shell {
    pub(super) fn hub_search_box(&mut self, box_width: f32, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let placeholder = self.ht("search");
        self.hub
            .search
            .update(cx, |i, cx| i.set_placeholder(placeholder, cx));
        let in_details =
            (self.hub.details.selected.is_some() || self.hub.configure.is_some()) && !self.hub.guide;
        let query = self.hub.search.read(cx).content.trim().to_string();
        let results_popup = if in_details && !query.is_empty() {
            let matches = self.hub_entries(cx);
            let rows = if matches.is_empty() {
                vec![
                    div()
                        .px(px(12.))
                        .py(px(8.))
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(self.ht("no_results"))
                        .into_any_element(),
                ]
            } else {
                matches
                    .into_iter()
                    .take(6)
                    .map(|entry| {
                        let id = entry.manifest.id.clone();
                        let name = entry.manifest.name.clone();
                        let ver = format!("v{}", entry.manifest.version);
                        self.hub_raw_control(
                            format!("hub-search-jump-{id}"),
                            String::new(),
                            Action::Details(id),
                            cx,
                        )
                        .w_full()
                        .h(px(34.))
                        .px(px(10.))
                        .rounded(px(8.))
                        .border_0()
                        .bg(transparent_black())
                        .hover(|d| d.bg(rgba(0xffffff12)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(name),
                        )
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(rgb(p.muted))
                                .child(ver),
                        )
                        .into_any_element()
                    })
                    .collect()
            };
            Some(
                deferred(
                    crate::widgets::selection::compact_surface(
                        cx,
                        "hub-search-results".into(),
                        box_width.max(240.),
                    )
                    .debug_selector(|| "hub-search-results".into())
                    .absolute()
                    .top(px(38.))
                    .left_0()
                    .children(rows),
                )
                .with_priority(1202),
            )
        } else {
            None
        };

        div()
            .relative()
            .h(px(34.))
            .w(px(box_width))
            .min_w(px(100.))
            .flex_shrink()
            .px(px(10.))
            .rounded(px(9.))
            .border_1()
            .border_color(p.line)
            .bg(rgba(0xffffff06))
            .flex()
            .items_center()
            .gap(px(8.))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, _, cx| {
                if in_details && e.keystroke.key == "enter" {
                    s.hub_action(Action::List, cx);
                    cx.notify();
                }
            }))
            .child(
                icon(cx, "hub-search")
                    .size(px(14.))
                    .text_color(rgb(p.muted)),
            )
            .child(div().flex_1().min_w_0().child(self.hub.search.clone()))
            .children(results_popup)
    }

    pub(super) fn hub_navigation(&mut self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let entries: Vec<_> = self
            .hub
            .overview
            .as_ref()
            .map(|o| {
                o.entries()
                    .into_iter()
                    .filter(|e| {
                        cfg!(test)
                            || e.manifest.entrypoints.ui.as_deref() == Some("ui/index.native.json")
                    })
                    .collect()
            })
            .unwrap_or_default();
        let count = entries.len();
        let installed = self
            .hub
            .overview
            .as_ref()
            .map(|o| {
                entries
                    .iter()
                    .filter(|e| {
                        o.state.addons.get(&e.manifest.id).is_some_and(|a| {
                            a.selected.as_ref().is_some_and(|v| {
                                a.versions.get(v).is_some_and(|ver| {
                                    cfg!(test)
                                        || ver.manifest.entrypoints.ui.as_deref()
                                            == Some("ui/index.native.json")
                                })
                            })
                        })
                    })
                    .count()
            })
            .unwrap_or(0);
        let tabs = div()
            .h(px(34.))
            .flex_shrink_0()
            .p(px(2.))
            .flex()
            .gap(px(3.))
            .rounded(px(10.))
            .border_1()
            .border_color(p.line)
            .children(
                [
                    (false, "explore", count, "hub-grid"),
                    (true, "installed_filter", installed, "hub-checkcircle"),
                ]
                .into_iter()
                .map(|(value, key, count, mark)| {
                    let selected = self.hub.installed == value;
                    self.hub_control(
                        format!("hub-view-{key}"),
                        String::new(),
                        Action::View(value),
                        cx,
                    )
                    .h(px(28.))
                    .px(px(11.))
                    .gap(px(7.))
                    .rounded(px(9.))
                    .border_color(if selected {
                        Hsla::from(rgb(p.accent)).opacity(0.4)
                    } else {
                        transparent_black()
                    })
                    .bg(if selected {
                        Hsla::from(rgb(p.accent)).opacity(0.15)
                    } else {
                        transparent_black()
                    })
                    .child(icon(cx, mark).size(px(15.)))
                    .child(self.ht(key))
                    .child(
                        div()
                            .text_size(px(10.88))
                            .text_color(rgb(p.muted))
                            .child(count.to_string()),
                    )
                }),
            );
        let category = self
            .hub_control(
                "hub-categories".into(),
                String::new(),
                Action::Categories,
                cx,
            )
            .h(px(34.))
            .px(px(9.))
            .gap(px(6.))
            .child(icon(cx, "hub-filter").size(px(15.)))
            .child(self.ht(&self.hub.category))
            .child(icon(cx, "chevronDown").size(px(10.)));
        let category_menu = if self.hub.menu.as_deref() == Some("categories") {
            let rows = ["all", "mods", "frame-generation", "captures"]
                .into_iter()
                .map(|key| {
                    let selected = self.hub.category == key;
                    crate::widgets::selection::compact_option(
                        self.hub_raw_control(
                            format!("hub-category-{key}"),
                            String::new(),
                            Action::Category(key.into()),
                            cx,
                        ),
                        self.ht(key),
                        selected,
                        1.,
                        cx,
                    )
                })
                .collect::<Vec<_>>();
            Some(
                deferred(
                    crate::widgets::selection::compact_surface(
                        cx,
                        "hub-category-menu".into(),
                        190.,
                    )
                    .debug_selector(|| "hub-category-menu".into())
                    .absolute()
                    .top(px(40.))
                    .right_0()
                    .children(rows)
                    .on_mouse_down_out(cx.listener(|s, _, _, cx| {
                        s.hub.menu = None;
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                        if e.keystroke.key == "escape" {
                            s.hub.menu = None;
                            cx.notify();
                            cx.stop_propagation();
                        }
                    })),
                )
                .with_priority(1201),
            )
        } else {
            None
        };
        let filters = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(8.))
            .flex_1()
            .min_w_0()
            .when(width < 760., |d| d.w_full().flex_basis(relative(1.)))
            .child(self.hub_search_box(190., cx))
            .child(
                div()
                    .relative()
                    .flex_shrink_0()
                    .child(category)
                    .children(category_menu),
            )
            .child(
                self.hub_icon(
                    "hub-import".into(),
                    "hub-package",
                    self.ht("import_zip"),
                    Action::Import,
                    cx,
                )
                .size(px(34.)),
            )
            .child(
                self.hub_icon(
                    "hub-refresh".into(),
                    "hub-repair",
                    self.ht("refresh"),
                    Action::Refresh,
                    cx,
                )
                .size(px(34.)),
            );
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(16.))
            .mb(px(18.))
            .pb(px(16.))
            .border_b_1()
            .border_color(p.line)
            .child(tabs)
            .child(filters)
            .into_any_element()
    }
    pub(super) fn hub_local(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut view = div()
            .mb(px(24.))
            .py(px(16.))
            .border_b_1()
            .border_color(palette(cx).line)
            .flex()
            .flex_col()
            .gap(px(12.))
            .text_size(px(12.));
        view = view.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.))
                .child(
                    self.hub_control(
                        "hub-local-pick".into(),
                        self.ht(if self.hub.inspecting {
                            "local_reading"
                        } else {
                            "import_local"
                        }),
                        Action::Pick,
                        cx,
                    )
                    .child(icon(cx, "folder").size(px(15.))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(180.))
                        .text_color(rgb(palette(cx).muted))
                        .child(self.ht("local_hint")),
                ),
        );
        if let Some((_, plan)) = self.hub.local.clone() {
            view = view
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(plan.manifest.name),
                )
                .child(format!(
                    "v{} · {}",
                    plan.manifest.version,
                    self.ht("local_package")
                ))
                .child(plan.manifest.summary)
                .child(
                    self.ht("local_author")
                        .replace("{{author}}", &plan.manifest.author),
                )
                .child(self.ht("local_review"))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(self.hub_control(
                            "hub-local-cancel".into(),
                            self.ht("cancel"),
                            Action::CancelImport,
                            cx,
                        ))
                        .child(self.hub_control(
                            "hub-local-confirm".into(),
                            self.ht("local_install"),
                            Action::ConfirmImport,
                            cx,
                        )),
                );
        }
        view.into_any_element()
    }
}

impl Shell {
    fn hub_menu_items(&self) -> (Vec<String>, String, Option<String>) {
        match self.hub.menu.as_deref() {
            Some("categories") => (
                ["all", "mods", "frame-generation", "captures"]
                    .into_iter()
                    .map(|v| format!("hub-category-{v}"))
                    .collect(),
                "hub-categories".into(),
                Some(format!("hub-category-{}", self.hub.category)),
            ),
            Some(id) => {
                let installed = self
                    .hub
                    .overview
                    .as_ref()
                    .and_then(|o| o.state.addons.get(id));
                (
                    installed
                        .map(|a| {
                            a.versions
                                .keys()
                                .map(|v| format!("hub-version-{id}-{v}"))
                                .collect()
                        })
                        .unwrap_or_default(),
                    format!("hub-version-{id}"),
                    installed
                        .and_then(|a| a.selected.as_ref())
                        .map(|v| format!("hub-version-{id}-{v}")),
                )
            }
            None => (vec![], String::new(), None),
        }
    }
    pub(super) fn hub_execute(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        let trigger = matches!(&action, Action::Category(_) | Action::Version(..))
            .then(|| self.hub_menu_items().1);
        let opens = matches!(&action, Action::Categories | Action::Versions(_));
        let opens_report = matches!(&action, Action::Report(_));
        self.hub_action(action, cx);
        if opens_report
            && let Some(report) = &self.hub.report
        {
            w.focus(&report.focus);
            return;
        }
        let target = if opens && self.hub.menu.is_some() {
            self.hub_menu_items().2
        } else {
            trigger
        };
        if let Some(target) = target {
            let focus = self
                .hub
                .focus
                .entry(target)
                .or_insert_with(|| cx.focus_handle())
                .clone();
            w.focus(&focus);
        }
    }
    pub(super) fn hub_menu_key(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.hub.menu.is_none() {
            return false;
        }
        let (keys, trigger, _) = self.hub_menu_items();
        if key == "escape" {
            self.hub.menu = None;
            if let Some(focus) = self.hub.focus.get(&trigger) {
                w.focus(focus);
            }
            cx.notify();
            return true;
        }
        if keys.is_empty() || !["up", "down", "home", "end"].contains(&key) {
            return false;
        }
        let current = keys
            .iter()
            .position(|k| self.hub.focus.get(k).is_some_and(|f| f.is_focused(w)))
            .unwrap_or(0);
        let index = match key {
            "home" => 0,
            "end" => keys.len() - 1,
            "up" => (current + keys.len() - 1) % keys.len(),
            _ => (current + 1) % keys.len(),
        };
        let focus = self
            .hub
            .focus
            .entry(keys[index].clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        w.focus(&focus);
        cx.notify();
        true
    }
}
