//! AddonStoreWindow's content, integrated into the main route instead of a modal.
mod backend;
mod banners;
mod cards;
mod details;
mod media;
mod report;
use cards::addon_project_url;
pub(crate) use cards::addon_description;
mod guide;
mod navigation;
use crate::{
    navigation::Route,
    state::Shell,
    widgets::{icons::icon, input::TextInput, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::addons::{LocalPlan, Operation, Overview, Progress};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    time::Instant,
};
#[derive(Clone)]
pub enum Action {
    Noop,
    Details(String),
    List,
    Picture(i32),
    Report(String),
    Open(String),
    Refresh,
    View(bool),
    Category(String),
    Categories,
    Import,
    Pick,
    CancelImport,
    ConfirmImport,
    Install(String),
    Enable(String, bool),
    Version(String, String),
    Versions(String),
    Remove(String),
    CancelRemove(String),
    ConfirmRemove(String),
    Configure(String),
    Back,
    Guide,
    Banner(usize),
    Move(i32),
    Pause,
    Visit(usize),
    Boost,
    Complete(bool),
}
pub struct State {
    pub search: Entity<TextInput>,
    pub overview: Option<Overview>,
    pub loaded: bool,
    overview_loading: bool,
    overview_error: Option<String>,
    catalog_refreshing: bool,
    catalog_revision: u64,
    pub busy: bool,
    pub navigation_blocked: bool,
    pub busy_id: Option<String>,
    pub error: Option<String>,
    pub progress: Option<Progress>,
    pub installed: bool,
    pub category: String,
    pub menu: Option<String>,
    pub confirming: BTreeSet<String>,
    pub import: bool,
    pub inspecting: bool,
    pub local: Option<(PathBuf, LocalPlan)>,
    pub after_complete: Option<bool>,
    pub guide: bool,
    pub configure: Option<String>,
    pub details: details::State,
    pub media: media::State,
    pub report: Option<report::Mounted>,
    pub native_panel: Option<(String, Entity<super::addon_panel::Panel>)>,
    pub focus: BTreeMap<String, FocusHandle>,
    pub switches: peligames_desktop::nav_hover::RailMotion,
    banner_media: banners::Media,
    pub banner: usize,
    pub banner_transition: u64,
    pub previous_banner: Option<usize>,
    pub paused: bool,
    pub hovered: bool,
    pub banner_focus: FocusHandle,
    pub banner_since: Instant,
    pub banner_active: bool,
    pub timer: Option<Task<()>>,
    pub scroll: ScrollHandle,
    pub hovered_title: Option<String>,
}
impl State {
    fn change_banner(&mut self, index: usize) {
        let index = index % 4;
        if index != self.banner {
            self.previous_banner = Some(self.banner);
            self.banner = index;
            self.banner_transition = self.banner_transition.wrapping_add(1);
        }
        self.banner_since = Instant::now();
    }

    pub fn new(cx: &mut Context<Shell>) -> Self {
        let search = cx.new(|cx| {
            let mut i = TextInput::new("", cx);
            i.compact_chrome = true;
            i.compact_font_family = crate::widgets::typography::BODY.into();
            i.compact_font_size = 12.8;
            i
        });
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        Self {
            switches: Default::default(),
            banner_media: Default::default(),
            search,
            overview: None,
            loaded: false,
            overview_loading: false,
            overview_error: None,
            catalog_refreshing: false,
            catalog_revision: 0,
            busy: false,
            navigation_blocked: false,
            busy_id: None,
            error: None,
            progress: None,
            installed: false,
            category: "all".into(),
            menu: None,
            confirming: Default::default(),
            import: false,
            inspecting: false,
            local: None,
            after_complete: None,
            guide: false,
            configure: None,
            details: Default::default(),
            media: Default::default(),
            report: None,
            native_panel: None,
            focus: Default::default(),
            banner: 0,
            banner_transition: 0,
            previous_banner: None,
            paused: false,
            hovered: false,
            banner_focus: cx.focus_handle(),
            banner_since: Instant::now(),
            banner_active: false,
            timer: None,
            scroll: ScrollHandle::new(),
            hovered_title: None,
        }
    }
}
impl Shell {
    pub(crate) fn addon_title_with_bubble(
        &mut self,
        key: String,
        name: String,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = palette(cx);
        let show_bubble = self.hub.hovered_title.as_deref() == Some(key.as_str());
        let hover_key = key.clone();
        let bubble = show_bubble.then(|| {
            deferred(
                div()
                    .occlude()
                    .absolute()
                    .bottom(px(21.))
                    .left_0()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(9.))
                    .bg(rgb(p.surface))
                    .border_1()
                    .border_color(Hsla::from(rgb(p.accent)).opacity(0.32))
                    .shadow(vec![BoxShadow {
                        color: Hsla::from(rgba(0x00000070)),
                        offset: point(px(0.), px(4.)),
                        blur_radius: px(12.),
                        spread_radius: px(0.),
                    }])
                    .font_family(crate::widgets::typography::BODY)
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(12.))
                    .text_color(rgb(p.text))
                    .whitespace_nowrap()
                    .child(name.clone()),
            )
            .with_priority(1500)
        });
        div()
            .id(SharedString::from(key))
            .relative()
            .w_full()
            .on_hover(cx.listener(move |s, over, _, cx| {
                if *over {
                    s.hub.hovered_title = Some(hover_key.clone());
                } else if s.hub.hovered_title.as_deref() == Some(hover_key.as_str()) {
                    s.hub.hovered_title = None;
                }
                cx.notify();
            }))
            .child(
                div()
                    .w_full()
                    .text_size(px(13.6))
                    .line_height(relative(1.3))
                    .font_weight(FontWeight::BOLD)
                    .truncate()
                    .child(name),
            )
            .children(bubble)
    }
    pub(super) fn ht(&self, key: &str) -> String {
        self.i18n.section("addons", key)
    }
    fn hub_control(
        &mut self,
        id: String,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.hub_raw_control(id, label, action, cx)
            .hover(|d| d.bg(rgba(0xffffff16)))
    }
    fn hub_raw_control(
        &mut self,
        id: String,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let focus = self
            .hub
            .focus
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone();
        let blocked = self.hub.busy || self.hub.inspecting;
        button_frame(cx, SharedString::from(id.clone()))
            .debug_selector(move || id.clone())
            .when(!blocked, |d| d.track_focus(&focus).tab_index(0))
            .when(blocked, |d| d.opacity(0.45))
            .focus(|d| d.border_color(rgb(palette(cx).accent)))
            .on_click(cx.listener({
                let action = action.clone();
                move |s, _, window, cx| {
                    if !blocked {
                        s.hub_execute(action.clone(), window, cx);
                    }
                    cx.stop_propagation();
                }
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, window, cx| {
                if blocked {
                    return;
                }
                let key = e.keystroke.key.as_str();
                if ["up", "down"].contains(&key)
                    && s.hub.menu.is_none()
                    && matches!(&action, Action::Categories | Action::Versions(_))
                {
                    s.hub_execute(action.clone(), window, cx);
                    cx.stop_propagation();
                    return;
                }
                if s.hub_menu_key(key, window, cx) {
                    cx.stop_propagation();
                    return;
                }
                if ["enter", "space"].contains(&key) {
                    s.hub_execute(action.clone(), window, cx);
                    cx.stop_propagation();
                }
            }))
            .when(!label.is_empty(), |d| d.child(label))
    }
    fn hub_link(
        &mut self,
        id: String,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let accent = rgb(palette(cx).accent);
        self.hub_raw_control(id, label, action, cx)
            .h_auto()
            .min_h(px(16.))
            .p_0()
            .border_0()
            .rounded_none()
            .bg(transparent_black())
            .justify_start()
            .gap(px(5.))
            .text_color(rgb(palette(cx).muted))
            .hover(move |d| d.bg(transparent_black()).text_color(accent))
    }
    fn hub_icon(
        &mut self,
        id: String,
        name: &str,
        label: String,
        action: Action,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.hub_control(id, String::new(), action, cx)
            .size(px(30.))
            .px_0()
            .rounded(px(9.))
            .tooltip(move |_, cx| cx.new(|_| Tip(label.clone())).into())
            .child(icon(cx, name).size(px(15.)))
    }
    pub(crate) fn addon_overview_error(&self) -> Option<&str> {
        self.hub.overview_error.as_deref()
    }
    pub fn hub_screen(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.hub.loaded {
            self.load_hub(cx);
        }
        self.hub.banner_active = w.is_window_active()
            && !self.hub.banner_focus.contains_focused(w, cx)
            && !self.hub.guide
            && self.hub.configure.is_none()
            && self.hub.details.selected.is_none()
            && self.hub.scroll.offset().y > px(-210.);
        if self.hub.banner_focus.contains_focused(w, cx) {
            self.hub.banner_since = Instant::now();
        }
        let p = palette(cx);
        let width = f32::from(w.viewport_size().width) - self.sidebar_frame.slot - 48.;
        let in_subpage =
            (self.hub.details.selected.is_some() || self.hub.configure.is_some()) && !self.hub.guide;
        let mut left_header = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(18.))
                    .child(icon(cx, "addonStore").text_color(rgb(p.accent)))
                    .child(self.ht("store")),
            );
        if in_subpage {
            let (back_id, back_action) = if self.hub.configure.is_some() {
                ("hub-back", Action::Back)
            } else {
                ("hub-page-back", Action::List)
            };
            left_header = left_header.child(
                self.hub_control(back_id.into(), String::new(), back_action, cx)
                    .h(px(30.))
                    .px(px(11.))
                    .gap(px(6.))
                    .rounded(px(8.))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .child(icon(cx, "hub-left").size(px(14.)))
                    .child(self.ht("back")),
            );
        }
        let mut header = div()
            .h(px(48.))
            .flex_shrink_0()
            .px(px(24.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .border_b_1()
            .border_color(p.line)
            .child(left_header);
        if in_subpage {
            let search_w = (width * 0.34).clamp(200., 340.);
            header = header.child(self.hub_search_box(search_w, cx));
        }
        header = header.child(
            self.hub_control("hub-help".into(), self.ht("guide_help"), Action::Guide, cx)
                .h(px(30.))
                .text_size(px(12.))
                .child(icon(cx, "hub-info").size(px(14.))),
        );
        let mut body = div()
            .id("addon-hub-scroll")
            .debug_selector(|| "addon-hub-page".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.hub.scroll)
            .p(px(24.))
            .flex()
            .flex_col();
        if self.hub.guide {
            body = body.child(self.hub_guide(cx));
        } else if let Some(id) = self.hub.configure.clone() {
            if self.hub.native_panel.as_ref().is_none_or(|(key,_)| key != &id) {
                let host=self.services.clone();let key=id.clone();
                let context=peligames_addon_kit::native_ui::Context { language:self.preferences.language.clone(),..Default::default() };
                let view=cx.new(|cx| super::addon_panel::Panel::new(host,key,peligames_addon_kit::manifest::Target::Settings,"preferences".into(),context,cx));
                cx.subscribe(&view, |s, panel, event, cx| {
                    if let super::addon_panel::Event::ActionFailed(error) = event {
                        let source = panel.read(cx).addon_id().to_owned();
                        s.push_notice("error", Some(&source), error.clone(), None, cx);
                    }
                }).detach();
                self.hub.native_panel=Some((id.clone(),view));
            }
            body=body.children(self.hub.native_panel.as_ref().map(|(_,panel)|panel.clone()));
        } else if self.hub.details.selected.is_some() {
            body=body.child(self.hub_details(width,cx));
        } else {
            body = body
                .child(self.hub_banner(width, cx))
                .child(self.hub_navigation(width, cx));
            if self.hub.import {
                body = body.child(self.hub_local(cx));
            }
            if let Some(error) = self.hub.error.as_ref().or(self.hub.overview_error.as_ref()) {
                body = body.child(div().mb_3().text_color(rgb(0xff8d8d)).child(error.clone()));
            }
            if self
                .hub
                .overview
                .as_ref()
                .is_some_and(|o| o.catalog_warning)
            {
                body = body.child(
                    div()
                        .mb_3()
                        .text_color(rgb(0xffc17a))
                        .child(self.ht("catalog_cache_invalid")),
                );
            }
            let entries = self.hub_entries(cx);
            if self.hub.overview.is_none() {
                if self.hub.overview_loading {
                    body = body.child(div().py_5().child(self.ht("loading")));
                }
            } else if entries.is_empty() {
                let key = if !self.hub.search.read(cx).content.is_empty() {
                    "no_results"
                } else if self.hub.installed {
                    "no_installed"
                } else {
                    "no_packages"
                };
                body = body.child(
                    div()
                        .min_h(px(180.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .text_color(rgb(p.muted))
                        .text_size(px(12.8))
                        .child(icon(cx, "hub-puzzle").size(px(36.)))
                        .child(self.ht(key)),
                );
            }
            body = body.child(
                div()
                    .mb(px(14.))
                    .text_size(px(12.48))
                    .line_height(relative(1.65))
                    .text_color(rgb(p.muted))
                    .child(self.ht("independence_notice"))
                    .child(
                        self.hub_link(
                            "hub-report".into(),
                            self.ht("report_hub"),
                            Action::Report(String::new()),
                            cx,
                        )
                        .h_auto()
                        .px_0()
                        .bg(transparent_black())
                        .border_0()
                        .text_color(rgb(p.accent))
                        .underline(),
                    ),
            );
            if !entries.is_empty() {
                let columns = (((width + 14.) / 244.).floor().clamp(1., 4.) as usize)
                    .min(entries.len()) as u16;
                body = body.child(
                    div()
                        .grid()
                        .grid_cols(columns)
                        .flex_shrink_0()
                        .gap(px(14.))
                        .children(entries.iter().map(|entry| self.hub_card(entry, cx))),
                );
            }
        }
        if self
            .hub
            .switches
            .moving(self.animation_epoch.elapsed().as_secs_f64())
        {
            w.request_animation_frame();
        }
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .font_family(crate::widgets::typography::BODY)
            .text_color(rgb(p.text))
            .child(header)
            .child(body)
            .into_any_element()
    }
    pub(crate) fn hub_entries(&self, cx: &App) -> Vec<peligames_addon_kit::catalog::Entry> {
        let query = self.hub.search.read(cx).content.to_lowercase();
        self.hub
            .overview
            .as_ref()
            .map(|o| {
                o.entries()
                    .into_iter()
                    .filter(|e| {
                        let m = &e.manifest;
                        (cfg!(test)
                            || m.entrypoints.ui.as_deref() == Some("ui/index.native.json"))
                            && (self.hub.category == "all"
                                || peligames_desktop::addons::category(m) == self.hub.category)
                            && (!self.hub.installed
                                || o.state.addons.get(&m.id).is_some_and(|a| {
                                    a.selected.as_ref().is_some_and(|v| {
                                        a.versions.get(v).is_some_and(|ver| {
                                            cfg!(test)
                                                || ver.manifest.entrypoints.ui.as_deref()
                                                    == Some("ui/index.native.json")
                                        })
                                    })
                                }))
                            && format!("{} {}", m.name, m.summary)
                                .to_lowercase()
                                .contains(&query)
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

pub(crate) struct Tip(pub(crate) String);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = palette(cx);
        div()
            .max_w(px(320.))
            .whitespace_normal()
            .line_height(relative(1.4))
            .px(px(12.))
            .py(px(8.))
            .rounded(px(10.))
            .bg(rgb(p.surface))
            .border_1()
            .border_color(Hsla::from(rgb(p.accent)).opacity(0.32))
            .shadow(vec![BoxShadow {
                color: Hsla::from(rgba(0x00000070)),
                offset: point(px(0.), px(6.)),
                blur_radius: px(14.),
                spread_radius: px(0.),
            }])
            .font_family(crate::widgets::typography::BODY)
            .font_weight(FontWeight::MEDIUM)
            .text_size(px(12.))
            .text_color(rgb(p.text))
            .child(self.0.clone())
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests;
