//! GameGrid toolbar / ModernLibrarySearch, Filters and Appearance.
use crate::{
    navigation::Route,
    state::Shell,
    widgets::{icons::icon, neon, palette},
};
use gpui::{prelude::*, *};
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Popup {
    Search,
    Filters,
    Appearance,
}
#[derive(Default)]
pub struct FocusState {
    handles: std::cell::RefCell<std::collections::BTreeMap<String, FocusHandle>>,
    opened: std::cell::Cell<Option<Popup>>,
}
fn control(cx: &App, id: &str, drawing: &str, label: Option<String>, small: bool) -> Stateful<Div> {
    let colors = palette(cx);
    let accent = Hsla::from(rgb(colors.accent));
    let hover_background = if id == "library-add" {
        Hsla::from(rgb(colors.surface)).blend(accent.opacity(0.21))
    } else {
        Hsla::from(colors.overlay).blend(accent.opacity(0.14))
    };
    div()
        .id(SharedString::from(id.to_owned()))
        .focusable()
        .tab_index(0)
        .relative()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .h(px(if small { 36. } else { 42. }))
        .rounded(px(14.))
        .border_1()
        .border_color(palette(cx).line)
        .bg(palette(cx).overlay)
        .when(!palette(cx).opaque, |b| {
            b.backdrop_blur(px(palette(cx).panel_blur))
        })
        .text_color(rgb(palette(cx).text))
        .font_family(crate::widgets::typography::display(cx))
        .line_height(px(19.5))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .gap(px(7.))
        .when(label.is_some(), |b| b.px(px(11.)))
        .when(label.is_none(), |b| b.w(px(if small { 34. } else { 42. })))
        .hover(move |b| b.bg(hover_background))
        .child(icon(cx, drawing).size(px(if drawing == "plusCircle" { 20. } else { 17. })))
        .children(label.map(|label| div().text_ellipsis().child(label)))
        .when(neon::active(cx), neon::toolbar)
}
impl Shell {
    pub(crate) fn toolbar_popup_open_for(&self, id: &str) -> bool {
        matches!(
            (self.library_popup, id),
            (Some(Popup::Search), "toolbar-search")
                | (Some(Popup::Filters), "library-filter")
                | (Some(Popup::Appearance), "library-appearance")
        )
    }

    fn toggle_library_popup(&mut self, popup: Popup, cx: &mut Context<Self>) {
        self.hints.dismiss();
        self.library_popup = if self.library_popup == Some(popup) {
            None
        } else {
            Some(popup)
        };
        cx.notify();
    }

    fn toolbar_control(
        &self,
        id: &str,
        drawing: &str,
        label: Option<String>,
        hint: String,
        small: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let bounds = self.hints.register(id.into(), hint);
        let id = id.to_owned();
        let keyboard_id = id.clone();
        control(cx, &id, drawing, label, small)
            .track_focus(&self.toolbar_focus_handle(&id, cx))
            .text_size(px(13.5 * self.preferences.scale))
            .line_height(px(20.25 * self.preferences.scale))
            .child(crate::widgets::hint::anchor(bounds))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.hints.dismiss();
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, window, cx| {
                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.activate_library_toolbar(&keyboard_id, window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_hover(cx.listener(move |s, over, _, cx| {
                if *over && !s.toolbar_popup_open_for(&id) {
                    s.begin_hint(&id, false, cx);
                } else {
                    s.hints.leave(&id);
                }
                cx.notify();
            }))
    }
    fn toolbar_focus_handle(&self, key: &str, cx: &mut Context<Self>) -> FocusHandle {
        self.library_runtime
            .toolbar_focus
            .handles
            .borrow_mut()
            .entry(key.into())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }
    fn close_toolbar_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = match self.library_popup {
            Some(Popup::Filters) => "library-filter",
            Some(Popup::Appearance) => "library-appearance",
            _ => "toolbar-search",
        };
        self.library_popup = None;
        self.library_runtime.toolbar_focus.opened.set(None);
        if let Some(handle) = self.library_runtime.toolbar_focus.handles.borrow().get(key) {
            window.focus(handle);
        }
        cx.notify();
    }
    fn activate_library_toolbar(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "locate-library" => self.open_library_recovery(window, cx),
            "rescan-library" => self.rescan_library(cx),
            "library-add" => self.navigate(Route::Install, cx),
            "library-community" => self.toggle_social(window, cx),
            "library-grid" | "library-list" => {
                self.preferences.library_list = id == "library-list";
                self.clear_cover();
                self.save_preferences(cx);
            }
            "library-filter" | "library-appearance" => {
                let popup = if id == "library-filter" {
                    Popup::Filters
                } else {
                    Popup::Appearance
                };
                self.toggle_library_popup(popup, cx);
            }
            _ => self.focus_library_search(window, cx),
        }
    }
    pub fn focus_library_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library_popup = if self.library_search_width.get() < 150. {
            Some(Popup::Search)
        } else {
            None
        };
        self.query.focus_handle(cx).focus(window);
        cx.notify();
    }
    fn search_field(&self, compact: bool, cx: &mut Context<Self>) -> Div {
        let content = self.query.read(cx).content.clone();
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .min_w_0()
            .w_full()
            .child(div().flex_1().min_w_0().child(self.query.clone()))
            .when(!content.is_empty(), |b| {
                b.child(
                    div()
                        .id("clear-library-search")
                        .cursor_pointer()
                        .text_size(px(18.))
                        .child("×")
                        .on_click(cx.listener(|s, _, window, cx| {
                            s.query.update(cx, |input, cx| input.clear(cx));
                            s.query.focus_handle(cx).focus(window);
                        })),
                )
            })
            .when(content.is_empty() && !compact, |b| {
                b.child(
                    div()
                        .px(px(6.))
                        .py(px(2.))
                        .border_1()
                        .border_color(palette(cx).line)
                        .rounded(px(6.))
                        .text_size(px(11. * self.preferences.scale))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette(cx).muted))
                        .child("Ctrl K"),
                )
            })
    }
    pub fn library_toolbar(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        // Container breakpoints are measured against the main workspace, not the window.
        let workspace = f32::from(window.viewport_size().width) - self.sidebar_frame.slot;
        let labeled = workspace > 832.;
        let small = workspace <= 500.;
        let search_width = self.library_search_width.get();
        let measured = self.library_search_width.clone();
        let compact = search_width < 150.;
        let search_bounds = self
            .hints
            .register("toolbar-search".into(), self.i18n.modern("searchLibrary"));
        let filter_label = if self.library_filter == "all" {
            self.i18n.section("ui-modern-library-filters", "filter")
        } else {
            format!(
                "{} · {}",
                self.i18n.section("ui-modern-library-filters", "filter"),
                if self.library_filter == "favorites" {
                    self.i18n.section("gameGrid", "favorites")
                } else {
                    self.library_filter
                        .split('\u{1f}')
                        .collect::<Vec<_>>()
                        .join(" · ")
                }
            )
        };
        let add_surface = Hsla::from(rgb(palette(cx).surface));
        let add_accent = Hsla::from(rgb(palette(cx).accent));
        let measured_header = self.library_runtime.header_height.clone();
        let entity = cx.entity_id();
        div()
            .debug_selector(|| "library-toolbar".into())
            .block_mouse_except_scroll()
            .relative()
            .flex()
            .items_center()
            .child(
                canvas(
                    move |bounds, _, cx| {
                        let height = f32::from(bounds.size.height);
                        if (measured_header.get() - height).abs() > 0.1 {
                            measured_header.set(height);
                            cx.notify(entity);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .gap(px(if small { 4. } else { 10. }))
            .pt(px(if self.route == Route::Install {
                12.
            } else {
                0.
            }))
            .flex_shrink_0()
            .child(
                div()
                    .id("library-search-slot")
                    .child(
                        canvas(
                            move |bounds, window, _| {
                                let width = f32::from(bounds.size.width);
                                let previous = measured.replace(width);
                                if (previous < 150.) != (width < 150.)
                                    || (previous <= 240.) != (width <= 240.)
                                {
                                    window.request_animation_frame();
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .relative()
                    .flex_1()
                    .min_w(px(if small { 34. } else { 42. }))
                    .h(px(if small { 36. } else { 42. }))
                    .when(!compact, |b| {
                        b.px(px(12.))
                            .rounded(px(14.))
                            .border_1()
                            .border_color(palette(cx).line)
                            .bg(palette(cx).overlay)
                            .when(!palette(cx).opaque, |b| {
                                b.backdrop_blur(px(palette(cx).panel_blur))
                            })
                            .when(neon::active(cx), neon::toolbar)
                    })
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        control(cx, "toolbar-search", "search", None, small)
                            .when(!compact, |b| {
                                b.w(px(16.))
                                    .border_0()
                                    .bg(transparent_black())
                                    .backdrop_blur(px(0.))
                            })
                            .child(crate::widgets::hint::anchor(search_bounds))
                            .on_click(cx.listener(move |s, _, window, cx| {
                                if compact {
                                    s.library_popup = if s.library_popup == Some(Popup::Search) {
                                        None
                                    } else {
                                        Some(Popup::Search)
                                    };
                                }
                                s.query.focus_handle(cx).focus(window);
                                cx.notify();
                            })),
                    )
                    .when(!compact, |b| {
                        b.child(self.search_field(search_width <= 240., cx))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(if small { 4. } else { 8. }))
                    .child(
                        self.toolbar_control(
                            "library-filter",
                            "toolbar-filter",
                            labeled.then_some(filter_label),
                            self.i18n
                                .section("ui-modern-library-filters", "filter_library"),
                            small,
                            cx,
                        )
                        .max_w(px(if labeled { 170. } else { 42. }))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.toggle_library_popup(Popup::Filters, cx);
                        })),
                    )
                    .child(
                        self.toolbar_control(
                            "locate-library",
                            "library-stack",
                            labeled.then(|| self.i18n.section("gameGrid", "locateLibrary")),
                            self.i18n.section("gameGrid", "locateLibraryHint"),
                            small,
                            cx,
                        )
                        .on_click(
                            cx.listener(|s, _, window, cx| s.open_library_recovery(window, cx)),
                        ),
                    )
                    .child(
                        self.toolbar_control(
                            "rescan-library",
                            "repair",
                            labeled.then(|| self.i18n.section("gameGrid", "rescan")),
                            self.i18n.section("gameGrid", "scanLibrary"),
                            small,
                            cx,
                        )
                        .when(self.library_scanning, |b| b.opacity(0.45))
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.rescan_library(cx);
                        })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .p(px(3.))
                            .h(px(42.))
                            .rounded(px(12.))
                            .border_1()
                            .border_color(palette(cx).line)
                            .bg(palette(cx).overlay)
                            .when(!palette(cx).opaque, |b| {
                                b.backdrop_blur(px(palette(cx).panel_blur))
                            })
                            .when(neon::active(cx), neon::toolbar)
                            .child(
                                self.toolbar_control(
                                    "library-grid",
                                    "toolbar-grid",
                                    None,
                                    self.i18n.section("gameGrid", "gridView"),
                                    small,
                                    cx,
                                )
                                .w(px(34.))
                                .h(px(32.))
                                .border_0()
                                .rounded(px(9.))
                                .when(neon::active(cx), |d| d.bg(transparent_black()))
                                .backdrop_blur(px(0.))
                                .when(!self.preferences.library_list, |d| d.bg(palette(cx).line))
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.preferences.library_list = false;
                                        s.clear_cover();
                                        s.save_preferences(cx);
                                    },
                                )),
                            )
                            .child(
                                self.toolbar_control(
                                    "library-list",
                                    "toolbar-list",
                                    None,
                                    self.i18n.section("gameGrid", "listView"),
                                    small,
                                    cx,
                                )
                                .w(px(34.))
                                .h(px(32.))
                                .border_0()
                                .rounded(px(9.))
                                .when(neon::active(cx), |d| d.bg(transparent_black()))
                                .backdrop_blur(px(0.))
                                .when(self.preferences.library_list, |d| d.bg(palette(cx).card2))
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        s.preferences.library_list = true;
                                        s.clear_cover();
                                        s.save_preferences(cx)
                                    },
                                )),
                            ),
                    )
                    .child(
                        self.toolbar_control(
                            "library-appearance",
                            "sliders",
                            None,
                            self.i18n.modern("customizeLibrary"),
                            small,
                            cx,
                        )
                        .on_click(cx.listener(|s, _, _, cx| {
                            s.toggle_library_popup(Popup::Appearance, cx);
                        })),
                    )
                    .child(
                        self.toolbar_control(
                            "library-add",
                            "plusCircle",
                            labeled.then(|| self.i18n.modern("add")),
                            self.i18n.modern("addGame"),
                            small,
                            cx,
                        )
                        .text_size(px(13.5 * self.preferences.scale))
                        .font_weight(FontWeight::BOLD)
                        .gap(px(if labeled { 8. } else { 0. }))
                        .when(labeled, |b| b.px(px(16.)))
                        .backdrop_blur(px(0.))
                        .bg(add_surface.blend(add_accent.opacity(0.13)))
                        .border_color(add_accent.opacity(0.3))
                        .when(neon::active(cx), neon::primary)
                        .on_click(cx.listener(|s, _, _, cx| s.navigate(Route::Install, cx))),
                    )
                    .child(
                        self.toolbar_control(
                            "library-community",
                            "matrix-people",
                            None,
                            self.i18n.section("social", "title"),
                            small,
                            cx,
                        )
                        .debug_selector(|| "social".into())
                        .on_click(cx.listener(|s, _, window, cx| s.toggle_social(window, cx))),
                    ),
            )
    }
    fn cover_size_slider(&self, cx: &mut Context<Self>) -> Div {
        let percent = (self.preferences.cover_width / 1.6).round();
        let bounds = std::rc::Rc::new(std::cell::Cell::new(Bounds::<Pixels>::default()));
        let mouse_bounds = bounds.clone();
        let drag_bounds = bounds.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(div().text_size(px(13.)).child(format!("{percent:.0}%")))
            .child(
                div()
                    .id("cover-size-slider")
                    .track_focus(&self.toolbar_focus_handle("cover-size-slider", cx))
                    .tab_index(0)
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                        let width = match e.keystroke.key.as_str() {
                            "left" | "down" => (s.preferences.cover_width - 16.).max(112.),
                            "right" | "up" => (s.preferences.cover_width + 16.).min(240.),
                            "home" => 112.,
                            "end" => 240.,
                            _ => return,
                        };
                        s.preferences.cover_width = width;
                        s.save_preferences(cx);
                        cx.stop_propagation();
                    }))
                    .relative()
                    .w_full()
                    .h(px(20.))
                    .cursor_pointer()
                    .child(
                        canvas(move |rect, _, _| bounds.set(rect), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .top(px(8.))
                            .h(px(4.))
                            .rounded_full()
                            .bg(palette(cx).line)
                            .child(
                                div()
                                    .h_full()
                                    .rounded_full()
                                    .w(relative(((percent - 70.) / 80.).clamp(0., 1.)))
                                    .bg(rgb(palette(cx).accent)),
                            ),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(relative(
                                (((percent - 70.) / 80.).clamp(0., 1.) * 0.94) + 0.03,
                            ))
                            .top(px(3.))
                            .ml(px(-7.))
                            .size(px(14.))
                            .rounded_full()
                            .bg(rgb(palette(cx).accent)),
                    )
                    .on_mouse_move(cx.listener(move |s, event: &MouseMoveEvent, _, cx| {
                        if event.pressed_button == Some(MouseButton::Left) {
                            let b = drag_bounds.get();
                            let ratio = (f32::from(event.position.x - b.left())
                                / f32::from(b.size.width).max(1.))
                            .clamp(0., 1.);
                            let width = ((70. + ratio * 80.) / 10.).round() * 16.;
                            if s.preferences.cover_width != width {
                                s.preferences.cover_width = width;
                                s.save_preferences(cx);
                            }
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                            let b = mouse_bounds.get();
                            let ratio = (f32::from(event.position.x - b.left())
                                / f32::from(b.size.width).max(1.))
                            .clamp(0., 1.);
                            let percent = ((70. + ratio * 80.) / 10.).round() * 10.;
                            s.preferences.cover_width = percent * 1.6;
                            s.save_preferences(cx);
                        }),
                    ),
            )
    }
    pub fn library_toolbar_popup(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !matches!(self.route, Route::Library | Route::Install) {
            return None;
        }
        let Some(popup) = self.library_popup else {
            self.library_runtime.toolbar_focus.opened.set(None);
            return None;
        };
        let opening = self
            .library_runtime
            .toolbar_focus
            .opened
            .replace(Some(popup))
            != Some(popup);
        let (key, width) = match popup {
            Popup::Search => ("toolbar-search", 340.),
            Popup::Filters => ("library-filter", 260.),
            Popup::Appearance => ("library-appearance", 288.),
        };
        let anchor = self.hints.anchors.borrow().get(key)?.bounds.get();
        let width: f32 = width;
        let width = width.min(f32::from(window.viewport_size().width) - 16.);
        let x = if popup == Popup::Appearance {
            f32::from(anchor.right()) - width
        } else {
            f32::from(anchor.left())
        }
        .clamp(
            8.,
            (f32::from(window.viewport_size().width) - width - 8.).max(8.),
        );
        let mut panel = div()
            .id("library-toolbar-popup")
            .absolute()
            .left(px(x))
            .top(anchor.bottom() + px(8.))
            .w(px(width))
            .p(px(7.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .rounded(px(14.))
            .border_1()
            .border_color(rgba(0xa0b1cc38))
            .bg(rgb(palette(cx).surface))
            .text_color(rgb(palette(cx).text))
            .focusable()
            .tab_index(0)
            .occlude()
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    s.close_toolbar_popup(window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down_out(cx.listener(move |s, event: &MouseDownEvent, _, cx| {
                let on_trigger = s
                    .hints
                    .anchors
                    .borrow()
                    .get(key)
                    .is_some_and(|a| a.bounds.get().contains(&event.position));
                if !on_trigger {
                    s.library_popup = None;
                    cx.notify();
                }
            }));
        panel = match popup {
            Popup::Search => panel.p(px(12.)).child(self.search_field(false, cx)),
            Popup::Filters => {
                let query = self.query.read(cx).content.to_lowercase();
                let games = self
                    .games
                    .iter()
                    .filter(|g| g.info.name.to_lowercase().contains(&query))
                    .collect::<Vec<_>>();
                let mut choices = vec![("all".to_owned(), self.i18n.modern("all"), games.len())];
                let favorites = games.iter().filter(|g| g.favorite).count();
                if favorites > 0 {
                    choices.push((
                        "favorites".into(),
                        self.i18n.section("gameGrid", "favorites"),
                        favorites,
                    ));
                }
                let custom_folders = &self.preferences.custom_folders;
                let categories: std::collections::BTreeSet<_> = games
                    .iter()
                    .map(|g| super::library::model::category_of(g, custom_folders))
                    .collect();
                for category in categories {
                    let count = games
                        .iter()
                        .filter(|g| {
                            super::library::model::category_of(g, custom_folders) == category
                        })
                        .count();
                    choices.push((category.clone(), category, count));
                }
                let keys = choices
                    .iter()
                    .map(|(value, _, _)| format!("filter-{value}"))
                    .collect::<Vec<_>>();
                for key in &keys {
                    self.toolbar_focus_handle(key, cx);
                }
                if opening {
                    let key = format!("filter-{}", self.library_filter);
                    let handles = self.library_runtime.toolbar_focus.handles.borrow();
                    if let Some(handle) = handles
                        .get(&key)
                        .or_else(|| keys.first().and_then(|key| handles.get(key)))
                    {
                        window.focus(handle);
                    }
                }
                panel.children(choices.into_iter().enumerate().map(
                    |(index, (value, label, count))| {
                        let selected = super::library::model::selected(&self.library_filter, &value);
                        let accent = Hsla::from(rgb(palette(cx).accent));
                        let category_icon = super::library::cards::library_launcher(cx, &value, 17.)
                            .unwrap_or_else(|| {
                                let asset = match value.as_str() {
                                    "all" => "hub-grid",
                                    "favorites" => "library-heart",
                                    "Launchers" => "menu-gamepad",
                                    _ => "folder",
                                };
                                icon(cx, asset).size(px(17.)).into_any_element()
                            });
                        div()
                            .id(SharedString::from(format!("filter-{value}")))
                            .track_focus(&self.toolbar_focus_handle(&format!("filter-{value}"), cx))
                            .tab_index(0)
                            .on_key_down(cx.listener({
                                let value = value.clone();
                                let keys = keys.clone();
                                move |s, e: &KeyDownEvent, window, cx| {
                                    let next = match e.keystroke.key.as_str() {
                                        "enter" | "space" => {
                                            s.library_filter = super::library::model::toggle_filter(
                                                &s.library_filter,
                                                &value,
                                            );
                                            s.clear_cover();
                                            cx.notify();
                                            cx.stop_propagation();
                                            return;
                                        }
                                        "down" => (index + 1) % keys.len(),
                                        "up" => (index + keys.len() - 1) % keys.len(),
                                        "home" => 0,
                                        "end" => keys.len() - 1,
                                        _ => return,
                                    };
                                    if let Some(handle) = s
                                        .library_runtime
                                        .toolbar_focus
                                        .handles
                                        .borrow()
                                        .get(&keys[next])
                                    {
                                        window.focus(handle);
                                    }
                                    cx.stop_propagation();
                                }
                            }))
                            .flex()
                            .justify_between()
                            .px(px(10.))
                            .py(px(9.))
                            .rounded(px(9.))
                            .text_size(px(13.))
                            .cursor_pointer()
                            .when(selected, |b| b.bg(accent.opacity(0.22)))
                            .hover(|b| b.bg(accent.opacity(if selected { 0.28 } else { 0.12 })))
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .size(px(15.))
                                    .flex_shrink_0()
                                    .rounded(px(4.))
                                    .border_1()
                                    .border_color(if selected { accent } else { palette(cx).line.into() })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(selected, |b| {
                                        b.bg(accent.opacity(0.24)).child(
                                            icon(cx, "interface-check")
                                                .size(px(12.))
                                                .text_color(rgb(palette(cx).text)),
                                        )
                                    }),
                            )
                            .child(div().size(px(17.)).flex_shrink_0().child(category_icon))
                            .child(div().flex_1().child(label))
                            .child(count.to_string())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.library_filter =
                                    super::library::model::toggle_filter(&s.library_filter, &value);
                                s.clear_cover();
                                cx.notify();
                            }))
                    },
                ))
            }
            Popup::Appearance => panel
                .p(px(12.))
                .gap(px(9.))
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(self.i18n.modern("customizeLibrary")),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .child(self.i18n.modern("coverSize")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(palette(cx).muted))
                        .child(self.i18n.modern("coverSizeHint")),
                )
                .child(self.cover_size_slider(cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(16.))
                        .text_size(px(13.))
                        .child(self.i18n.modern("showRecent"))
                        .child(
                            div()
                                .id("show-library-recent")
                                .focusable()
                                .tab_index(0)
                                .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                    if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                        s.preferences.show_recent = !s.preferences.show_recent;
                                        s.save_preferences(cx);
                                        cx.stop_propagation();
                                    }
                                }))
                                .relative()
                                .w(px(44.))
                                .h(px(26.))
                                .rounded_full()
                                .cursor_pointer()
                                .bg(if self.preferences.show_recent {
                                    rgb(palette(cx).accent)
                                } else {
                                    rgb(0x434754)
                                })
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(3.))
                                        .left(px(if self.preferences.show_recent {
                                            21.
                                        } else {
                                            3.
                                        }))
                                        .size(px(20.))
                                        .rounded_full()
                                        .bg(white()),
                                )
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.preferences.show_recent = !s.preferences.show_recent;
                                    s.save_preferences(cx);
                                })),
                        ),
                )
                .child(div().mt(px(3.)).border_t_1().border_color(palette(cx).line))
                .child(
                    control(
                        cx,
                        "reset-library-appearance",
                        "repair",
                        Some(self.i18n.modern("resetLibraryAppearance")),
                        false,
                    )
                    .when(
                        self.preferences.cover_width == 160. && self.preferences.show_recent,
                        |d| d.opacity(0.45),
                    )
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                        if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                            s.preferences.cover_width = 160.;
                            s.preferences.show_recent = true;
                            s.save_preferences(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.preferences.cover_width = 160.;
                        s.preferences.show_recent = true;
                        s.save_preferences(cx);
                    })),
                ),
        };
        if opening && popup == Popup::Appearance {
            window.focus(&self.toolbar_focus_handle("cover-size-slider", cx));
        }
        Some(panel.into_any_element())
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use crate::state::Shell;
    use gpui::{Modifiers, TestAppContext, point, px, size};
    #[gpui::test]
    fn keyboard_toolbar_controls_persist_and_return_focus(cx: &mut TestAppContext) {
        let root =
            std::env::temp_dir().join(format!("peligames-toolbar-keyboard-{}", std::process::id()));
        let host = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        view.update_in(cx, |s, w, cx| {
            w.focus(&s.toolbar_focus_handle("library-list", cx))
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(host.preferences().unwrap().library_list);
        view.update_in(cx, |s, w, cx| {
            w.focus(&s.toolbar_focus_handle("library-appearance", cx))
        });
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        assert_eq!(host.preferences().unwrap().cover_width, 176.);
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|w, cx| {
            let s = view.read(cx);
            assert!(s.library_popup.is_none());
            assert!(
                s.library_runtime.toolbar_focus.handles.borrow()["library-appearance"]
                    .is_focused(w)
            );
        });
        view.update_in(cx, |s, w, cx| {
            w.focus(&s.toolbar_focus_handle("library-filter", cx))
        });
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        cx.simulate_keystrokes("end enter");
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).library_popup == Some(super::Popup::Filters));
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|w, cx| {
            let s = view.read(cx);
            assert!(s.library_popup.is_none());
            assert!(
                s.library_runtime.toolbar_focus.handles.borrow()["library-filter"].is_focused(w)
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui::test]
    fn clicking_filter_and_appearance_buttons_toggles_popup_and_hides_tooltip(
        cx: &mut TestAppContext,
    ) {
        let root = std::env::temp_dir().join(format!(
            "peligames-toolbar-toggle-ui-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        struct Fixture(std::path::PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        let _fixture = Fixture(root.clone());
        let host = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1200.), px(800.)));
        cx.run_until_parked();

        for (key, expected_popup) in [
            ("library-appearance", super::Popup::Appearance),
            ("library-filter", super::Popup::Filters),
        ] {
            let center = cx.update(|_, cx| {
                view.read(cx).hints.anchors.borrow()[key]
                    .bounds
                    .get()
                    .center()
            });

            // Hover mostra o balãozinho quando o menu está fechado.
            cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::default());
            cx.simulate_mouse_move(center, None, Modifiers::default());
            cx.background_executor
                .advance_clock(std::time::Duration::from_millis(350));
            cx.run_until_parked();
            cx.update(|_, cx| {
                let s = view.read(cx);
                assert!(s.hints.visibility.visible, "hover tooltip should show for {key}");
                assert_eq!(s.hints.visibility.key.as_deref(), Some(key));
            });

            // Primeiro clique abre o menu e esconde o balãozinho.
            cx.simulate_click(center, Modifiers::default());
            cx.run_until_parked();
            cx.update(|_, cx| {
                let s = view.read(cx);
                assert_eq!(s.library_popup, Some(expected_popup));
                assert!(!s.hints.visibility.visible);
                assert!(s.hint_layer().is_none());
            });

            // Passar o mouse com o menu aberto não volta a mostrar o balãozinho.
            cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::default());
            cx.simulate_mouse_move(center, None, Modifiers::default());
            cx.background_executor
                .advance_clock(std::time::Duration::from_millis(350));
            cx.run_until_parked();
            cx.update(|_, cx| {
                let s = view.read(cx);
                assert_eq!(s.library_popup, Some(expected_popup));
                assert!(!s.hints.visibility.visible);
                assert!(s.hint_layer().is_none());
            });

            // Segundo clique no próprio botão fecha o menu.
            cx.simulate_click(center, Modifiers::default());
            cx.run_until_parked();
            cx.update(|_, cx| {
                let s = view.read(cx);
                assert!(s.library_popup.is_none());
                assert!(!s.hints.visibility.visible);
            });

            // Com o menu fechado, voltar a passar o mouse volta a mostrar o balãozinho.
            cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::default());
            cx.simulate_mouse_move(center, None, Modifiers::default());
            cx.background_executor
                .advance_clock(std::time::Duration::from_millis(350));
            cx.run_until_parked();
            cx.update(|_, cx| {
                let s = view.read(cx);
                assert!(
                    s.hints.visibility.visible,
                    "hover tooltip should show again after closing menu for {key}"
                );
                assert_eq!(s.hints.visibility.key.as_deref(), Some(key));
            });

            // Abrir e fechar em dois cliques diretos sem mover o mouse.
            cx.simulate_click(center, Modifiers::default());
            cx.run_until_parked();
            cx.update(|_, cx| {
                let s = view.read(cx);
                assert_eq!(s.library_popup, Some(expected_popup));
                assert!(!s.hints.visibility.visible);
            });
            cx.simulate_click(center, Modifiers::default());
            cx.run_until_parked();
            cx.update(|_, cx| {
                assert!(view.read(cx).library_popup.is_none());
            });
        }
    }
}
