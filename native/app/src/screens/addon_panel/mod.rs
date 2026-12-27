//! Generic GPUI host for verified native add-on views; no integration-specific controls live here.
mod backend;
mod controls;
mod dialog;
mod host_slot;
mod inventory;
mod launch;
mod media_cache;
mod shortcut;
mod sidebar;
pub(crate) use host_slot::HostSlot;
use crate::widgets::{icons::icon, *};
use gpui::{prelude::*, *};
use peligames_addon_kit::native_ui::{self as ui, Action, Control, Section, Session, Subpage, View};
use peligames_desktop::DesktopServices;
use std::{cell::Cell, collections::BTreeMap, rc::Rc};
#[derive(Clone)]
pub enum Event {
    Host(String),
    ActionFailed(String),
    Changed,
    Fullscreen(bool),
    SubpageChanged,
}
impl EventEmitter<Event> for Panel {}
/// How wide a select button and its menu are drawn.
#[derive(Clone, Copy, PartialEq)]
enum SelectWidth {
    /// The width of a form field.
    Field,
    /// Just wide enough for the selected label, as in compact toolbars and footers.
    Content,
}

pub struct Panel {
    host: DesktopServices,
    id: String,
    target: peligames_addon_kit::manifest::Target,
    route: String,
    context: ui::Context,
    session: Option<Session>,
    game: Option<(
        peligames_desktop::library::Sources,
        peligames_desktop::library::LibraryGame,
    )>,
    view: Option<std::sync::Arc<View>>,
    category: String,
    requested_category: Option<String>,
    fullscreen: bool,
    busy: bool,
    request: Option<backend::Request>,
    /// The context changed after the last request read it.
    stale: bool,
    /// The package declares that it works with the game's files.
    game_files: bool,
    queued_actions: std::collections::VecDeque<backend::QueuedAction>,
    error: Option<String>,
    progress: Option<(String, u64, Option<u64>)>,
    cancel_mangohud_download: bool,
    task: Option<Task<()>>,
    refresh_task: Option<Task<()>>,
    refresh_suspended: bool,
    selected: BTreeMap<String, String>,
    inputs: BTreeMap<String, Entity<crate::widgets::input::TextInput>>,
    input_seed: BTreeMap<String, String>,
    input_synced: BTreeMap<String, String>,
    input_subs: BTreeMap<String, Subscription>,
    debounce_tasks: BTreeMap<String, Task<()>>,
    open_disclosures: std::collections::BTreeSet<String>,
    dialog_focus: Option<FocusHandle>,
    focus_new_live: bool,
    pending_focus: Option<FocusHandle>,
    scrolls: BTreeMap<String, crate::widgets::scrollbar::ScrollbarState>,
    log: Option<controls::log_viewer::LogLines>,
    reduce_motion: bool,
    media: media_cache::MediaCache,
    menu: Option<(String, String, Vec<ui::Choice>, Rc<Cell<Bounds<Pixels>>>, SelectWidth)>,
    confirmation: Option<String>,
    capturing: Option<String>,
    capture_xkb: bool,
    held_capture_keys: std::collections::BTreeSet<String>,
    preview_hover: Option<String>,
    comparison_hover: Option<usize>,
    range_drag: Option<controls::range::Drag>,
    pending_ranges: BTreeMap<String, controls::range::Drag>,
    metric_drag: Option<controls::metric_rails::Active>,
    metric_drop: Option<controls::metric_rails::Active>,
    row_drop: Option<controls::reorder::RowDrop>,
    control_focus: BTreeMap<String, FocusHandle>,
    host_slots: BTreeMap<String, HostSlot>,
    compact_fields: bool,
    in_expandable_item: bool,
    expanded_items: BTreeMap<String, controls::expandable::Motion>,
    viewport_height: Pixels,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    hovered_tile: Option<String>,
    hovered_category: Option<String>,
    nav_motion: std::cell::RefCell<peligames_desktop::nav_hover::NavHover>,
    nav_epoch: std::time::Instant,
    nav_initialized: bool,
    host_back_navigation: bool,
    #[cfg(test)]
    nav_time_override: Option<f64>,
    focus: FocusHandle,
}
impl Panel {
    pub fn new(
        host: DesktopServices,
        id: String,
        target: peligames_addon_kit::manifest::Target,
        route: String,
        context: ui::Context,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut result = Self::unloaded(host, id, target, route, context, cx);
        result.load(None, cx);
        result
    }
    fn unloaded(
        host: DesktopServices,
        id: String,
        target: peligames_addon_kit::manifest::Target,
        route: String,
        context: ui::Context,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            host,
            id,
            target,
            route,
            context,
            session: None,
            game: None,
            view: None,
            category: "management".into(),
            requested_category: None,
            fullscreen: false,
            busy: false,
            request: None,
            stale: false,
            game_files: true,
            queued_actions: Default::default(),
            error: None,
            progress: None,
            cancel_mangohud_download: false,
            task: None,
            refresh_task: None,
            refresh_suspended: false,
            selected: Default::default(),
            inputs: Default::default(),
            input_seed: Default::default(),
            input_synced: Default::default(),
            input_subs: Default::default(),
            debounce_tasks: Default::default(),
            open_disclosures: Default::default(),
            dialog_focus: None,
            focus_new_live: false,
            pending_focus: None,
            scrolls: Default::default(),
            log: None,
            reduce_motion: false,
            media: Default::default(),
            menu: None,
            confirmation: None,
            capturing: None,
            capture_xkb: false,
            held_capture_keys: Default::default(),
            preview_hover: None,
            comparison_hover: None,
            range_drag: None,
            pending_ranges: BTreeMap::new(),
            metric_drag: None,
            metric_drop: None,
            row_drop: None,
            control_focus: Default::default(),
            host_slots: Default::default(),
            compact_fields: false,
            in_expandable_item: false,
            expanded_items: Default::default(),
            viewport_height: px(0.),
            bounds: Default::default(),
            hovered_tile: None,
            hovered_category: None,
            nav_motion: Default::default(),
            nav_epoch: std::time::Instant::now(),
            nav_initialized: false,
            host_back_navigation: false,
            #[cfg(test)]
            nav_time_override: None,
            focus: cx.focus_handle(),
        }
    }
    pub fn bind_game(
        &mut self,
        sources: peligames_desktop::library::Sources,
        game: peligames_desktop::library::LibraryGame,
    ) {
        self.game = Some((sources, game));
    }
    #[allow(clippy::too_many_arguments)]
    pub fn new_game_with_category(
        host: DesktopServices,
        id: String,
        target: peligames_addon_kit::manifest::Target,
        route: String,
        context: ui::Context,
        binding: (
            peligames_desktop::library::Sources,
            peligames_desktop::library::LibraryGame,
        ),
        game_files: bool,
        initial_category: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut panel = Self::unloaded(host, id, target, route, context, cx);
        panel.game_files = game_files;
        panel.requested_category = initial_category;
        panel.bind_game(binding.0, binding.1);
        panel.load(None, cx);
        panel
    }
    pub fn select_category(&mut self, category: String, cx: &mut Context<Self>) {
        self.requested_category = Some(category.clone());
        if self
            .view
            .as_ref()
            .is_some_and(|v| v.categories.iter().any(|c| c.id == category && c.enabled))
        {
            self.category = category;
            self.menu = None;
            self.hovered_tile = None;
            cx.notify();
        }
    }
    pub fn refresh_silent(&mut self, cx: &mut Context<Self>) {
        if !self.busy {
            self.load_inner(None, true, cx);
        }
    }
    fn action_enabled(&self, id: &str) -> bool {
        !self.busy && self.mochi_setup_working().is_none() && !self.action_pending(id)
    }

    fn action_pending(&self, id: &str) -> bool {
        self.request.as_ref().is_some_and(|request| request.id.as_deref() == Some(id))
            || self.queued_actions.iter().any(|queued| queued.action.id == id)
    }

    fn mochi_setup_working(&self) -> Option<std::time::Instant> {
        self.request.as_ref()
            .filter(|request| self.id == "dlssnr-mochizuki"
                && request.id.as_deref() == Some("model.setup.continue.primary"))
            .map(|request| request.started)
    }

    fn nexus_installing(&self) -> bool {
        self.id == "nexus" && self.request.as_ref().and_then(|request| request.id.as_deref())
            .is_some_and(|id| matches!(id, "install.review.apply.primary" | "mods.fomod.apply.primary" | "mods.manual.source")
                || id.starts_with("mods.manual.pick."))
    }

    fn nexus_toggling(&self) -> Option<&str> {
        self.request.as_ref().and_then(|request| request.id.as_deref())
            .filter(|id| self.id == "nexus" && id.starts_with("mods.toggle."))
    }

    pub fn busy(&self) -> bool {
        self.busy || self.request.as_ref().is_some_and(|request| request.job)
    }
    pub fn addon_id(&self) -> &str {
        &self.id
    }
    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }
    pub fn reduce_motion(&self) -> bool {
        self.reduce_motion
    }
    pub fn set_reduce_motion(&mut self, reduce: bool) {
        self.reduce_motion = reduce;
    }
    /// The launcher changed language: asks for the view again and keeps the page that is open.
    pub fn set_language(&mut self, language: &str, cx: &mut Context<Self>) {
        if self.context.language != language {
            self.context.language = language.into();
            self.stale = true;
            self.refresh_stale(cx);
            cx.notify();
        }
    }
    #[cfg(test)]
    pub fn language(&self) -> &str {
        &self.context.language
    }
    pub fn set_host_back_navigation(&mut self, hosted: bool) {
        self.host_back_navigation = hosted;
    }
    pub fn is_frameless(&self) -> bool {
        use peligames_addon_kit::manifest::Target;
        matches!(self.target, Target::GameMods | Target::GameMonitoring)
            || self
                .view
                .as_ref()
                .and_then(|v| v.subpage.as_ref())
                .is_some_and(|s| s.fullscreen)
    }
    fn subpage_footer_actions(&self) -> Option<&[Control]> {
        let page = self.view.as_ref()?.subpage.as_ref().filter(|page| page.fullscreen)?;
        page.sections.iter().flat_map(|section| &section.controls)
            .find_map(|control| match control {
                Control::PageFooter { actions } => Some(actions.as_slice()),
                _ => None,
            })
    }

    pub(crate) fn has_subpage_footer(&self) -> bool {
        self.subpage_footer_actions().is_some()
    }

    pub(crate) fn render_subpage_footer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let actions = self.subpage_footer_actions()?.to_vec();
        let p = palette(cx);
        Some(div()
            .id("native-addon-page-footer")
            .debug_selector(|| "native-addon-page-footer".into())
            .w_full().min_w_0().flex_shrink_0()
            .px(px(20.)).py(px(10.))
            .bg(rgb(p.surface)).border_t_1().border_color(p.line)
            .child(self.control(Control::Inline { controls: actions }, cx))
            .into_any_element())
    }

    pub fn fullscreen_back(&self) -> Option<(String, String, bool)> {
        let sub = self.view.as_ref()?.subpage.as_ref()?;
        sub.fullscreen
            .then(|| (sub.back_id.clone(), sub.back_label.clone(), !self.busy))
    }
    pub fn trigger_action(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.busy {
            self.load(Some(Action { id, value: None }), cx);
        }
    }
    #[cfg(all(test, feature = "ui-tests"))]
    pub fn set_test_view(&mut self, view: View, category: String) {
        self.fullscreen = view.subpage.as_ref().is_some_and(|s| s.fullscreen);
        self.view = Some(view.into());
        self.category = category;
        self.busy = false;
        self.error = None;
        self.task = None;
    }
    pub(super) fn nav_now(&self) -> f64 {
        #[cfg(test)]
        if let Some(t) = self.nav_time_override {
            return t;
        }
        self.nav_epoch.elapsed().as_secs_f64()
    }
    fn label(&self, pt: &str, en: &str) -> String {
        if self.context.language.starts_with("pt") {
            pt
        } else {
            en
        }
        .into()
    }
    fn has_navigation(&self) -> bool {
        use peligames_addon_kit::manifest::Target;
        let fullscreen = self.view.as_ref()
            .and_then(|view| view.subpage.as_ref())
            .is_some_and(|page| page.fullscreen);
        !fullscreen
            && (self.target != Target::Settings
                || self.view.as_ref().is_some_and(|view| view.categories.len() > 1))
    }

    fn navigation_width(&self, width: f32) -> f32 {
        if !self.has_navigation() {
            0.
        } else if width <= 640. {
            (width * 0.29).max(120.)
        } else {
            (width * 0.24).clamp(185., 225.)
        }
    }

    fn panel_padding(&self, narrow: bool) -> f32 {
        if narrow {
            12.
        } else if self.is_frameless() {
            24.
        } else {
            14.
        }
    }

    pub(super) fn field_width(&self) -> f32 {
        if self.target == peligames_addon_kit::manifest::Target::GameMonitoring
            && self.category == "game"
        {
            return 230.;
        }
        if self.compact_fields || self.in_expandable_item {
            return 220.;
        }
        let width = f32::from(self.bounds.get().size.width);
        if width <= 0. {
            return 280.;
        }
        let narrow = width <= 640.;
        let navigation_width = self.navigation_width(width);
        let padding = self.panel_padding(narrow);
        let columns = if width <= 640. {
            1
        } else {
            ((width - navigation_width - 2. * padding + 18.) / 260.)
                .floor()
                .clamp(1., 3.) as usize
        };
        ((width
            - navigation_width
            - 2. * padding
            - 18. * columns.saturating_sub(1) as f32)
            / columns as f32)
            .max(220.)
    }

    fn render_sections(
        &mut self,
        mut container: Div,
        sections: &[Section],
        navigation_width: f32,
        padding: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let width = f32::from(self.bounds.get().size.width);
        let columns = if width <= 640. {
            1
        } else {
            ((width - navigation_width - 2. * padding + 18.) / 260.)
                .floor()
                .clamp(1., 3.) as usize
        };
        let field_width = self.field_width();
        for section in sections {
            let mut block = div().min_w_0().flex().flex_col();
            if !section.title.is_empty() {
                block = block.child(
                    div()
                        .mt(px(8.))
                        .pt(px(10.))
                        .pb(px(8.))
                        .border_t_1()
                        .border_color(p.line)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(section.title.clone()),
                );
            }
            if section.columns {
                let mut fields = div().flex().flex_wrap().gap(px(18.)).min_w_0();
                for control in &section.controls {
                    if matches!(control, Control::PageFooter { .. }) {
                        continue;
                    }
                    fields = fields.child(
                        div()
                            .min_w_0()
                            .when(columns > 1, |d| d.w(px(field_width)))
                            .when(columns == 1, |d| d.w_full())
                            .child(self.control(control.clone(), cx)),
                    );
                }
                block = block.child(fields);
            } else {
                for control in &section.controls {
                    if !matches!(control, Control::Dialog { .. } | Control::PageFooter { .. }) {
                        block = block.child(self.control(control.clone(), cx));
                    }
                }
            }
            container = container.child(block);
        }
        container
    }

    fn render_subpage(
        &mut self,
        mut content: Div,
        sub: Subpage,
        navigation_width: f32,
        padding: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = palette(cx);
        let active = !self.busy;
        if !sub.breadcrumbs.is_empty() {
            let mut crumbs = div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.))
                .text_color(rgb(p.muted));
            let last = sub.breadcrumbs.len().saturating_sub(1);
            for (i, c) in sub.breadcrumbs.iter().enumerate() {
                if i > 0 {
                    crumbs = crumbs.child(div().child("/"));
                }
                if !c.value.is_empty() {
                    let act = c.value.clone();
                    crumbs = crumbs.child(
                        div()
                            .id(SharedString::from(format!("native-crumb-{i}-{act}")))
                            .cursor_pointer()
                            .hover(|d| d.text_color(rgb(p.accent)))
                            .child(c.label.clone())
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if active {
                                    s.load(Some(Action { id: act.clone(), value: None }), cx);
                                }
                            })),
                    );
                } else {
                    crumbs = crumbs.child(
                        div()
                            .when(i == last, |d| d.text_color(rgb(p.text)).font_weight(FontWeight::MEDIUM))
                            .child(c.label.clone()),
                    );
                }
            }
            content = content.child(crumbs);
        }

        // A page that opens with a hero carrying its own title is already headed by it.
        let hero_is_heading = sub
            .sections
            .first()
            .and_then(|section| section.controls.first())
            .is_some_and(|control| {
                matches!(control, Control::MediaHero { title, .. } if *title == sub.title)
            });
        let (page_title, page_subtitle) = if hero_is_heading {
            Default::default()
        } else {
            (sub.title, sub.subtitle)
        };
        let show_header = !page_title.is_empty() || !page_subtitle.is_empty()
            || !(sub.fullscreen && self.host_back_navigation);
        let back_id = sub.back_id.clone();
        let mut header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_w(px(200.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .when(!page_title.is_empty(), |d| {
                        d.child(
                            div()
                                .debug_selector(|| "native-subpage-title".into())
                                .text_size(px(if sub.fullscreen { 22. } else { 16. }))
                                .font_weight(FontWeight::BOLD)
                                .child(page_title),
                        )
                    })
                    .when(!page_subtitle.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(12.5))
                                .text_color(rgb(p.muted))
                                .child(page_subtitle),
                        )
                    }),
            );
        if !(sub.fullscreen && self.host_back_navigation) {
            header = header.child(
                button_frame(cx, SharedString::from(format!("native-subpage-back-{back_id}")))
                    .debug_selector({
                        let back_id = back_id.clone();
                        move || format!("native-subpage-back-{back_id}")
                    })
                    .when(!active, |d| d.opacity(0.45))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(icon(cx, "hub-left").size(px(14.)))
                            .child(sub.back_label),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if active {
                            s.load(Some(Action { id: back_id.clone(), value: None }), cx);
                        }
                    })),
            );
        }
        if show_header {
            content = content.child(header);
        }
        self.render_sections(content, &sub.sections, navigation_width, padding, cx)
    }
}
impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.viewport_height = window.viewport_size().height;
        let p = palette(cx);
        let width = f32::from(self.bounds.get().size.width);
        let narrow = width > 0. && width <= 640.;
        let is_subpage_fullscreen = self
            .view
            .as_ref()
            .and_then(|v| v.subpage.as_ref())
            .is_some_and(|s| s.fullscreen);
        let has_navigation = self.has_navigation();
        let navigation_width = self.navigation_width(width);
        let frameless = self.is_frameless();
        let padding = self.panel_padding(narrow);
        let view = self.view.clone();
        let active_id = view.as_ref().and_then(|v| {
            v.categories
                .iter()
                .find(|c| c.id == self.category && c.enabled)
                .or_else(|| v.categories.iter().find(|c| c.enabled))
                .map(|c| c.id.clone())
        });
        let navigation = has_navigation.then(|| self.render_navigation(
            view.as_deref(),
            active_id.as_deref(),
            navigation_width,
            narrow,
            cx,
        ));
        let mut content = div()
            .flex_1()
            .min_w_0()
            .when(is_subpage_fullscreen, |d| {
                d.px(px(if narrow { 16. } else { 28. }))
                    .pt(px(20.))
                    .pb(px(28.))
            })
            .when(!is_subpage_fullscreen && frameless, |d| {
                d.px(px(padding)).pt(px(16.)).pb(px(24.))
            })
            .when(!is_subpage_fullscreen && !frameless, |d| d.p(px(padding)))
            .flex()
            .flex_col()
            .gap(px(12.));
        if let Some(view) = view {
            if let Some(sub) = view.subpage.clone() {
                content = self.render_subpage(content, sub, navigation_width, padding, cx);
            } else {
                let category = active_id
                    .as_deref()
                    .and_then(|id| view.categories.iter().find(|c| c.id == id));
                if let Some(category) = category {
                    if !category.hide_header {
                        content = content
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(px(15.))
                                    .child(category.label.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(relative(1.5))
                                    .text_color(rgb(p.muted))
                                    .child(category.hint.clone()),
                            );
                    }
                    content = self.render_sections(
                        content,
                        &category.sections,
                        navigation_width,
                        padding,
                        cx,
                    );
                }
            }
            if let Some(notice) = view.notice.clone() {
                content = content.child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(p.muted))
                        .child(notice),
                );
            }
        } else if !self.busy {
            content = content.child(div().text_size(px(13.)).text_color(rgb(p.muted)).child(
                self.label(
                    "Os controles nativos deste pacote não estão disponíveis.",
                    "Native controls are unavailable for this package.",
                ),
            ));
        }
        let motion_time = self.nav_now();
        self.expanded_items.retain(|_, motion| motion.open_or_moving(motion_time, self.reduce_motion));
        if !self.reduce_motion
            && (self.nav_motion.borrow().moving(motion_time)
                || self.expanded_items.values().any(|motion| motion.moving(motion_time)))
        {
            window.request_animation_frame();
        }
        let dialog_open = self.dialog_close_action().is_some();
        if !dialog_open && self.nexus_installing() {
            content = content.child(self.render_nexus_install_progress(cx));
        } else if self.busy() && !dialog_open && self.nexus_toggling().is_none() && self.mochi_setup_working().is_none() {
            let text = if let Some((phase, downloaded, total)) = &self.progress {
                match *total {
                    Some(total) => format!(
                        "{phase} · {} / {}",
                        format_transfer_bytes(*downloaded as f64),
                        format_transfer_bytes(total as f64),
                    ),
                    None if *downloaded > 0 => format!(
                        "{phase} · {}",
                        format_transfer_bytes(*downloaded as f64),
                    ),
                    None => phase.clone(),
                }
            } else {
                self.label("Aguarde…", "Please wait…")
            };
            content = content.child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(p.muted))
                    .child(text),
            );
            if self.cancel_mangohud_download {
                content = content.child(
                    button_frame(cx, "native-cancel-mangohud-download")
                        .child(self.label("Cancelar download", "Cancel download"))
                        .on_click(cx.listener(|s, _, _, cx| {
                            if s.cancel_mangohud_download {
                                s.cancel_mangohud_download = false;
                                let _ = s.host.monitoring_cancel();
                                cx.notify();
                            }
                        })),
                );
            }
            if let Some((_, downloaded, Some(total))) = &self.progress {
                let fraction = (*downloaded as f32 / (*total).max(1) as f32).clamp(0., 1.);
                content = content.child(
                    div().h(px(4.)).rounded(px(2.)).bg(p.line).child(
                        div()
                            .h_full()
                            .w(relative(fraction))
                            .rounded(px(2.))
                            .bg(rgb(p.accent)),
                    ),
                );
            }
        }
        if !dialog_open && let Some(error) = &self.error {
            content = content
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(0xf08080))
                        .child(error.clone()),
                )
                .child(
                    button_frame(cx, "native-retry")
                        .child(self.label("Verificar novamente", "Check again"))
                        .on_click(cx.listener(|s, _, _, cx| s.load(None, cx))),
                );
        }
        let has_game_path = self
            .view
            .as_ref()
            .and_then(|v| v.categories.iter().find(|c| c.id == self.category))
            .is_some_and(|c| {
                c.id != "management"
                    && c.sections
                        .iter()
                        .flat_map(|s| &s.controls)
                        .any(|ctrl| matches!(ctrl, Control::Path { .. }))
            });
        if self.game.is_some()
            && self.game_files
            && backend::should_resolve_executable_directory(&self.target, false)
            && (has_game_path || self.error.is_some())
        {
            content = content.child(
                button_frame(cx, "native-choose-destination")
                    .child(self.label("Alterar destino", "Change destination"))
                    .on_click(cx.listener(|s, _, _, cx| s.choose_directory(cx))),
            );
        }
        let mut root = div()
            .id("native-addon-panel")
            .text_color(rgb(p.text))
            .debug_selector(|| "native-addon-panel".into())
            .track_focus(&self.focus)
            .relative()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .when(!frameless, |d| {
                d.rounded(px(16.))
                    .border_1()
                    .border_color(p.line)
                    .bg(crate::screens::details::material::panel_background(p))
                    .when(!p.opaque, |d| d.backdrop_blur(px(p.panel_blur)))
            })
            .when(frameless, |d| d.flex_1())
            .child(crate::widgets::selection::anchor_tracker(
                self.bounds.clone(),
            ))
            .on_mouse_move(cx.listener(|s, event: &MouseMoveEvent, _, cx| {
                if let Some(drag) = &mut s.range_drag
                    && drag.update(event.position.x)
                {
                    cx.notify();
                }
                let mut dragged = false;
                for state in s.scrolls.values() {
                    if state.drag.is_some() {
                        state.drag_to(f32::from(event.position.y));
                        dragged = true;
                    }
                }
                if dragged {
                    cx.notify();
                }
            }))
            .capture_any_mouse_up(cx.listener(|s, event: &MouseUpEvent, _, cx| {
                if event.button != MouseButton::Left {
                    return;
                }
                s.finish_metric_drag(cx);
                s.release_range(event.position.x, cx);
                let mut ended_drag = false;
                for state in s.scrolls.values_mut() {
                    ended_drag |= state.end_thumb_drag();
                }
                if ended_drag {
                    cx.notify();
                }
            }))
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, event: &MouseUpEvent, _, cx| {
                    s.finish_metric_drag(cx);
                    s.release_range(event.position.x, cx);
                }),
            )
            .on_key_up(cx.listener(|s, event: &KeyUpEvent, _, _| {
                s.held_capture_keys.remove(&event.keystroke.key);
            }))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && s.range_drag.take().is_some() {
                    cx.notify();
                    cx.stop_propagation();
                    return;
                }
                if let Some(id) = s.capturing.clone() {
                    if event.keystroke.key == "escape" {
                        s.capturing = None;
                        cx.notify();
                    } else {
                        let stroke = &event.keystroke;
                        let value = if s.capture_xkb {
                            s.held_capture_keys.insert(stroke.key.clone());
                            let m = stroke.modifiers;
                            peligames_desktop::monitoring::shortcut_from_key(
                                &stroke.key, m.control, m.alt, m.shift, m.platform, &s.held_capture_keys,
                            )
                        } else {
                            shortcut::encode(stroke)
                        };
                        let Some(value) = value else {
                            cx.stop_propagation();
                            return;
                        };
                        s.capturing = None;
                        s.load(
                            Some(Action {
                                id,
                                value: Some(value),
                            }),
                            cx,
                        );
                    }
                    cx.stop_propagation();
                } else if event.keystroke.key == "escape" && s.menu.take().is_some() {
                    cx.notify();
                    cx.stop_propagation();
                }
            }));
        // GPUI may reuse a stale wrapped height for text and inflate the body; the card's height wins.
        let body = div()
            .flex()
            .when(frameless, |d| d.flex_1())
            .when(!frameless, |d| d.min_h_0())
            .children(navigation)
            .child(content);
        root = root.child(body);
        if let Some(menu) = self.dropdown(window, cx) {
            root = root.child(deferred(menu).with_priority(2));
        }
        self.focus_new_live = false;
        if let Some(handle) = self.pending_focus.take() {
            window.focus(&handle);
        }
        if let Some(dialog) = self.dialog_layer(window, cx) {
            root = root.child(deferred(dialog).with_priority(3));
        }
        root
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests;
