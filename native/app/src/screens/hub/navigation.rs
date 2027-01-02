//! The bar of the store, the search with its results and the import of a local package.
use super::*;
impl Shell {
    /// From the page of an add-on or its settings to the store. Returns whether one was open.
    pub(crate) fn hub_back(&mut self, cx: &mut Context<Self>) -> bool {
        let inside = self.route == Route::AddonHub && self.hub.in_subpage();
        if inside {
            self.hub_action(Action::List, cx);
            cx.notify();
        }
        inside
    }

    /// Typing lists the results: in the store itself, or under the search in the page of an add-on.
    pub(super) fn hub_search_changed(&mut self, cx: &mut Context<Self>) {
        let text = self.hub.search.read(cx).content.trim().to_owned();
        if text != self.hub.searched {
            self.hub.close_popups();
            if self.hub.in_subpage() {
                self.hub.results = !text.is_empty();
            } else {
                self.hub.to_top();
            }
            self.hub.searched = text;
        }
        cx.notify();
    }

    pub(super) fn hub_search_box(&mut self, box_width: f32, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let placeholder = self.ht("search");
        self.hub
            .search
            .update(cx, |i, cx| i.set_placeholder(placeholder, cx));
        let in_details = self.hub.in_subpage();
        let results_popup = if in_details && self.hub.results {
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
                        .hover(move |d| d.bg(Hsla::from(rgb(p.text)).opacity(0.07)))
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
            .bg(Hsla::from(rgb(p.text)).opacity(0.04))
            .flex()
            .items_center()
            .gap(px(8.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, _, _, cx| {
                    s.hub.results = in_details && !s.hub.searched.is_empty();
                    cx.notify();
                }),
            )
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

    /// Tabs, search, category, import and refresh. It stays in place while the page scrolls.
    pub(super) fn hub_store_bar(&mut self, width: f32, cx: &mut Context<Self>) -> Div {
        let p = palette(cx);
        let entries = self.hub_catalog();
        let installed = entries.iter().filter(|entry| self.hub_installed(entry)).count();
        let updates = self.hub_update_count();
        let narrow = width < 860.;
        let tabs = div()
            .h(px(34.))
            .flex_shrink_0()
            .p(px(2.))
            .flex()
            .gap(px(3.))
            .rounded_full()
            .border_1()
            .border_color(p.line)
            .children(
                [
                    (View::Explore, "explore", entries.len(), "hub-grid"),
                    (View::Installed, "installed_filter", installed, "hub-checkcircle"),
                    (View::Updates, "updates", updates, "hub-download"),
                ]
                .map(|(value, key, count, mark)| {
                    let selected = self.hub.view == value;
                    self.hub_control(
                        format!("hub-view-{key}"),
                        String::new(),
                        Action::View(value),
                        cx,
                    )
                    .h(px(28.))
                    .px(px(11.))
                    .gap(px(7.))
                    .rounded_full()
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
                    .child(if value == View::Updates && count > 0 {
                        // What asks for attention.
                        div()
                            .min_w(px(17.))
                            .px(px(5.))
                            .rounded_full()
                            .bg(rgb(p.tones.button))
                            .text_size(px(10.88))
                            .text_center()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(p.tones.foreground))
                            .child(count.to_string())
                    } else {
                        div()
                            .text_size(px(10.88))
                            .text_color(rgb(p.muted))
                            .child(count.to_string())
                    })
                }),
            );
        let search = self
            .hub_search_box((width - 600.).clamp(190., 420.), cx)
            .rounded_full()
            .when(narrow, |d| d.flex_1());
        let filters = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(8.))
            .flex_1()
            .min_w_0()
            .when(narrow, |d| d.w_full().flex_basis(relative(1.)))
            .child(search)
            .child(self.hub_category_filter(cx))
            .child(
                self.hub_icon(
                    "hub-import".into(),
                    "hub-package",
                    self.ht("import_zip"),
                    Action::Import,
                    cx,
                )
                .size(px(34.))
                .rounded(px(10.)),
            )
            .child(
                self.hub_icon(
                    "hub-refresh".into(),
                    "hub-repair",
                    self.ht("refresh"),
                    Action::Refresh,
                    cx,
                )
                .size(px(34.))
                .rounded(px(10.)),
            );
        div()
            .debug_selector(|| "hub-store-bar".into())
            .flex_shrink_0()
            .min_h(px(58.))
            .py(px(11.5))
            .flex()
            .justify_center()
            .border_b_1()
            .border_color(p.line)
            .child(
                div()
                    .w(px(width))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(16.))
                    .gap_y(px(10.))
                    .child(tabs)
                    .child(filters),
            )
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
