//! The Add-on Hub: the page with its header, and the state shared by its parts.
mod backend;
mod banners;
mod cards;
mod controls;
mod details;
mod guide;
mod home;
mod media;
mod menus;
mod navigation;
mod pill;
mod queue;
mod report;
mod updates;
use cards::addon_project_url;
pub(crate) use cards::addon_description;
pub(crate) use controls::Tip;
use crate::{
    navigation::Route,
    state::Shell,
    widgets::{icons::icon, input::TextInput, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::addons::{LocalPlan, Operation, Overview, Progress, Status};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    rc::Rc,
    time::Instant,
};
/// The tabs of the store.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Explore,
    Installed,
    Updates,
}
#[derive(Clone)]
pub enum Action {
    Noop,
    Details(String),
    List,
    Picture(i32),
    Report(String),
    Open(String),
    Refresh,
    View(View),
    Category(String),
    Categories,
    Import,
    Pick,
    CancelImport,
    ConfirmImport,
    /// Puts add-ons in the queue, to install or to update.
    Install(Vec<String>),
    /// Takes an add-on out of the queue, or all of them.
    GiveUp(Option<String>),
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
impl Action {
    /// Whether it only shows something else, and can be done while the queue goes on.
    fn browses(&self) -> bool {
        matches!(
            self,
            Self::Details(_)
                | Self::List
                | Self::Picture(_)
                | Self::Open(_)
                | Self::View(_)
                | Self::Category(_)
                | Self::Categories
                | Self::Banner(_)
                | Self::Move(_)
                | Self::Pause
        )
    }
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
    /// The add-on being turned on or off, already shown as it will be.
    switching: Option<(String, bool)>,
    pub error: Option<String>,
    queue: queue::Queue,
    pub view: View,
    pub category: String,
    pub menu: Option<String>,
    /// The control that opened the menu.
    menu_anchor: Rc<Cell<Bounds<Pixels>>>,
    menu_scroll: ScrollHandle,
    /// The text last searched for.
    searched: String,
    /// Whether the results are listed under the search, over the page of an add-on.
    results: bool,
    /// The featured add-ons of this visit.
    featured: Vec<String>,
    pub confirming: BTreeSet<String>,
    pub import: bool,
    pub inspecting: bool,
    pub local: Option<(PathBuf, LocalPlan)>,
    pub after_complete: Option<bool>,
    pub guide: guide::State,
    pub configure: Option<String>,
    pub details: details::State,
    pub media: media::State,
    pub report: Option<report::Mounted>,
    pub native_panel: Option<(String, Entity<super::addon_panel::Panel>)>,
    pub focus: BTreeMap<String, FocusHandle>,
    pub switches: peligames_desktop::nav_hover::RailMotion,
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
        let index = index % banners::BANNERS.len();
        if index != self.banner {
            self.previous_banner = Some(self.banner);
            self.banner = index;
            self.banner_transition = self.banner_transition.wrapping_add(1);
        }
        self.banner_since = Instant::now();
    }

    /// Each visit starts at the top of the store, with nothing open.
    pub(crate) fn enter(&mut self) {
        self.details = Default::default();
        self.leave();
        self.import = false;
        self.close_popups();
        self.featured.clear();
        self.queue.forget_results();
        self.to_top();
    }

    /// What is drawn over the page, and would also be drawn over a dialog.
    fn close_popups(&mut self) {
        self.menu = None;
        self.results = false;
        self.hovered_title = None;
    }

    /// Whether what is going on keeps `action` from being done. Anything can wait in the queue,
    /// and while it goes on the store can still be seen.
    fn blocks(&self, action: &Action) -> bool {
        if matches!(action, Action::Install(_) | Action::GiveUp(_)) {
            return self.inspecting;
        }
        self.inspecting || (self.busy && !(self.queue.running() && action.browses()))
    }

    /// Whether the page of an add-on or its settings take the place of the store.
    fn in_subpage(&self) -> bool {
        self.details.selected.is_some() || self.configure.is_some()
    }

    pub(crate) fn leave(&mut self) {
        self.configure = None;
        self.native_panel = None;
        self.guide.hide();
    }

    /// Whether the person already said, in the guide, what to do about the add-ons.
    pub(crate) fn chose_addons(&self) -> bool {
        self.overview
            .as_ref()
            .is_some_and(|overview| overview.state.selection_completed)
    }

    fn to_top(&self) {
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    pub fn new(cx: &mut Context<Shell>) -> Self {
        let search = cx.new(|cx| {
            let mut i = TextInput::new("", cx);
            i.compact_chrome = true;
            i.compact_font_family = crate::widgets::typography::BODY.into();
            i.compact_font_size = 12.8;
            i
        });
        cx.observe(&search, |shell, _, cx| shell.hub_search_changed(cx)).detach();
        Self {
            switches: Default::default(),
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
            switching: None,
            error: None,
            queue: Default::default(),
            view: View::Explore,
            category: "all".into(),
            menu: None,
            menu_anchor: Default::default(),
            menu_scroll: ScrollHandle::new(),
            searched: Default::default(),
            results: false,
            featured: Default::default(),
            confirming: Default::default(),
            import: false,
            inspecting: false,
            local: None,
            after_complete: None,
            guide: guide::State::new(cx),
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
    pub(crate) fn addon_overview_error(&self) -> Option<&str> {
        self.hub.overview_error.as_deref()
    }
    pub fn hub_screen(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.hub.loaded {
            self.load_hub(cx);
        }
        self.hub.banner_active = w.is_window_active()
            && !self.hub.banner_focus.contains_focused(w, cx)
            && !self.hub.guide.is_open()
            && self.hub.configure.is_none()
            && self.hub.details.selected.is_none()
            && self.hub_browsing(cx)
            && self.hub.scroll.offset().y > px(-150.);
        if self.hub.banner_focus.contains_focused(w, cx) {
            self.hub.banner_since = Instant::now();
        }
        let p = palette(cx);
        let width = f32::from(w.viewport_size().width) - self.sides() - 48.;
        let in_subpage = self.hub.in_subpage();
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
            .when(!in_subpage, |d| d.pt(px(20.)))
            .flex()
            .flex_col();
        let mut bar = None;
        let mut messages = None;
        if let Some(id) = self.hub.configure.clone() {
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
            if let Some((_, panel)) = &self.hub.native_panel {
                let language = self.preferences.language.clone();
                panel.update(cx, |panel, cx| panel.set_language(&language, cx));
            }
            body=body.children(self.hub.native_panel.as_ref().map(|(_,panel)|panel.clone()));
        } else if self.hub.details.selected.is_some() {
            body=body.child(self.hub_details(width,cx));
        } else {
            let content = width.min(home::MAX_WIDTH);
            bar = Some(self.hub_store_bar(content, cx));
            messages = self.hub_messages(content, cx);
            body = body.child(self.hub_home(content, cx));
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
            .children(bar)
            .children(messages)
            .child(body)
            .into_any_element()
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests;
