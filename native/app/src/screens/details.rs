//! ModernGameDetails + GameDetailsOverlay.
mod addon;
mod advanced;
pub(crate) mod artwork_motion;
mod backend;
mod banner;
pub(crate) mod cover;
pub(crate) mod cover_flight;
mod executable_modal;
mod external_options;
mod header;
pub(crate) mod material;
mod motion;
mod options;
mod overlay;
mod overview;
mod pelirun;
mod play_arcade;
mod play_button;
mod report;
mod reset;
mod settings_state;
mod steam_setup;
mod tab_drag;
mod winetricks;
mod workspace;
mod workspace_home;
mod workspace_persistence;
use crate::{
    navigation::*,
    state::Shell,
    widgets::{icons::icon, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::{
    game_details::{GameAnalysisResult, Metadata},
    library::LibraryGame,
};
use std::{cell::Cell, collections::BTreeMap, rc::Rc, sync::Arc};

#[derive(Clone)]
pub enum DetailsDropdownKind {
    ProtonPicker {
        query: Entity<crate::widgets::input::TextInput>,
    },
}

#[derive(Clone)]
pub struct DetailsDropdown {
    pub key: String,
    pub bounds: Bounds<Pixels>,
    pub return_focus: FocusHandle,
    pub scroll_snapshot: Point<Pixels>,
    pub kind: DetailsDropdownKind,
}

pub(super) struct CoveredDetails {
    route: Route,
    tab: GameTab,
    state: State,
}

#[derive(Default)]
pub struct State {
    pub(super) background_route: Option<Route>,
    covered_details: Option<Box<CoveredDetails>>,
    workspace: workspace::Workspace,
    home_section: workspace_home::HomeSection,
    pub(crate) addon_panel: Option<addon::Mounted>,
    pub(crate) pending_addon_nav: Option<(String, Option<String>)>,
    addon_fullscreen: bool,
    selected: Option<LibraryGame>,
    report: Option<report::ReportState>,
    winetricks: Option<winetricks::State>,
    wine_tool_launch: Option<winetricks::ToolLaunch>,
    report_requested: bool,
    motion: motion::Motion,
    request: Arc<()>,
    loading: bool,
    metadata: Option<Metadata>,
    analysis: Option<GameAnalysisResult>,
    release: Option<String>,
    mochi_status: Option<(String, String)>,
    focus: Option<FocusHandle>,
    return_focus: Option<FocusHandle>,
    pub(crate) opened_with_keyboard: bool,
    tabs: BTreeMap<GameTab, FocusHandle>,
    controls: std::cell::RefCell<BTreeMap<String, FocusHandle>>,
    order: std::cell::RefCell<Vec<String>>,
    header_height: Rc<Cell<f32>>,
    overview_height: Rc<Cell<Option<f32>>>,
    pub scrollbar: crate::widgets::scrollbar::ScrollbarState,
    pub active_scrollbar: bool,
    tabs_scroll: ScrollHandle,
    copied_tile: Option<String>,
    anchor_bounds: std::cell::RefCell<BTreeMap<String, Rc<Cell<Bounds<Pixels>>>>>,
    pub dropdown: Option<DetailsDropdown>,
    pub proton_query_subscription: Option<Subscription>,
    pub pelirun: Option<pelirun::PeliRunModalState>,
    pub settings: settings_state::DetailsSettingsState,
    steam_setup: steam_setup::State,
}
impl State {
    pub fn for_game(game: Option<LibraryGame>) -> Self {
        Self {
            selected: game,
            ..Default::default()
        }
    }

    pub(super) fn anchor_cell(&self, key: &str) -> Rc<Cell<Bounds<Pixels>>> {
        self.anchor_bounds
            .borrow_mut()
            .entry(key.to_owned())
            .or_insert_with(|| Rc::new(Cell::new(Bounds::default())))
            .clone()
    }

    pub(crate) fn dismiss_dropdown(&mut self) {
        self.proton_query_subscription = None;
        self.dropdown = None;
    }

    pub(crate) fn clear_if_removed(&mut self, games: &[LibraryGame]) -> bool {
        let Some(selected) = self.selected.as_ref() else {
            return false;
        };
        if games
            .iter()
            .any(|g| g.id() == selected.id() && g.info.launcher == selected.info.launcher)
        {
            return false;
        }
        *self = Self::default();
        true
    }

    pub(crate) fn refresh_selected(&mut self, games: &[LibraryGame]) {
        if let Some(selected) = self.selected.as_mut()
            && let Some(fresh) = games
                .iter()
                .find(|g| g.id() == selected.id() && g.info.launcher == selected.info.launcher)
        {
            *selected = fresh.clone();
        }
    }
}
impl Shell {
    pub(crate) fn close_game_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .details_runtime
            .addon_panel
            .as_ref()
            .is_some_and(|p| p.panel.read(cx).busy())
        {
            return;
        }
        if !cfg!(test) && !self.preferences.reduce_motion {
            self.start_closing_game_details(cx);
            return;
        }
        self.finish_close_game_details(window, cx);
    }
    pub(super) fn start_closing_game_details(&mut self, cx: &mut Context<Self>) {
        if self.details_runtime.motion.closing.is_some() {
            return;
        }
        self.begin_returning_cover_flight();
        self.details_runtime.motion.closing = Some(std::time::Instant::now());
        // Schedule redraw via cx.notify(); render/prepaint calls request_animation_frame().
        cx.notify();
    }
    fn finish_close_game_details(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library_runtime.clear_pointer_hover();
        self.clear_cover();
        if let Some(focus) = self.details_runtime.return_focus.take() {
            window.focus(&focus);
        } else {
            window.blur();
        }
        let background = self
            .details_runtime
            .background_route
            .take()
            .unwrap_or(Route::Library);
        if let Some(covered) = self.details_runtime.covered_details.take() {
            self.route = covered.route;
            self.tab = covered.tab;
            self.details_runtime = covered.state;
            if let Some(mounted) = self.details_runtime.addon_panel.as_ref() {
                mounted
                    .panel
                    .update(cx, |panel, cx| panel.resume_refresh(cx));
            }
        } else {
            self.details_runtime = State::default();
            self.route = background;
        }
        cx.notify();
    }
    pub(super) fn unsupported_launcher_panel(
        &self,
        tab: GameTab,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let label = self.game_tab_label(tab);
        panel(cx)
            .child(div().font_weight(FontWeight::BOLD).child(label))
            .child(self.i18n.section(
                "ui-app",
                "this_game_s_launch_options_are_managed_by_its_original_launcher",
            ))
            .into_any_element()
    }
    pub(crate) fn game_details_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let Route::Game(index) = self.route else {
            return None;
        };
        if self.details_runtime.selected.is_none() {
            self.details_runtime.selected = self.games.get(index).cloned();
        }
        if self.details_exit_finished() {
            self.finish_close_game_details(window, cx);
            return None;
        }
        let mut game = self.details_runtime.selected.clone()?;
        // Keep the selection tied to its identity even if a scan reorders the grid.
        if let Some(current) = self
            .games
            .iter()
            .find(|g| g.id() == game.id() && g.info.launcher == game.info.launcher)
        {
            game = current.clone();
            self.details_runtime.selected = Some(game.clone());
        }
        if self.details_runtime.focus.is_none() {
            self.sidebar_hover = false;
            self.nav_hover = None;
            self.details_runtime.motion.opened = Some(std::time::Instant::now());
            self.details_runtime.return_focus = window.focused(cx).filter(|focused| {
                self.details_runtime.opened_with_keyboard
                    || !self
                        .library_runtime
                        .focus
                        .values()
                        .any(|card| card.handle == *focused)
            });
            let focus = cx.focus_handle();
            window.focus(&focus);
            self.details_runtime.focus = Some(focus);
            for tab in [
                GameTab::Home,
                GameTab::Overview,
                GameTab::Options,
                GameTab::Advanced,
                GameTab::Reset,
            ] {
                self.details_runtime.tabs.insert(tab, cx.focus_handle());
            }
            self.load_game_details(&game, cx);
        }
        if std::mem::take(&mut self.details_runtime.report_requested) {
            self.open_feature_report(window, cx);
        }
        let width = f32::from(window.viewport_size().width);
        let height = f32::from(window.viewport_size().height);
        let dw = 2000_f32.min(width - 40.).min(1200_f32.max(width * 0.84));
        let dh = (height - 90.).min(800_f32.max(height * 0.82));
        self.details_runtime.order.borrow_mut().clear();
        let close_focus = self.detail_control("game-details-close", cx);
        let scale = self.preferences.scale;
        let colors = palette(cx);
        self.restore_detail_workspace();
        let browsing = self.tab == GameTab::Addon && self.details_runtime.addon_fullscreen;
        let surface_width = dw - 2.;
        let horiz_pad = if dw <= 820. { 18. } else { 28. };
        let body_width = surface_width - 2. * horiz_pad;
        let supports_options = game.info.launcher == "PeliGames" || game.external_id.is_some();
        let header = Some(self.game_spotlight(&game, dw, window, cx));
        self.prepare_detail_workspace(cx);
        let tabs = (!browsing).then(|| self.game_details_tabs(cx));
        let body = match self.tab {
            GameTab::Home => self.game_details_home(surface_width, horiz_pad, window, cx),
            GameTab::Addon => self.game_detail_addon(cx),
            GameTab::Overview => self.game_overview(body_width, cx),
            GameTab::Reset => self.game_reset_workspace(supports_options, cx),
            tab => {
                if !supports_options {
                    self.unsupported_launcher_panel(tab, cx)
                } else {
                    match tab {
                        GameTab::Home | GameTab::Addon | GameTab::Overview | GameTab::Reset => {
                            unreachable!()
                        }
                        GameTab::Options => {
                            self.game_options_workspace(surface_width, None, window, cx)
                        }
                        GameTab::Advanced => self.game_options_workspace(
                            surface_width,
                            Some(settings_state::OptionsCategory::Advanced),
                            window,
                            cx,
                        ),
                    }
                }
            }
        };
        let frameless_addon = self.tab == GameTab::Addon
            && self
                .details_runtime
                .addon_panel
                .as_ref()
                .is_some_and(|m| m.panel.read(cx).is_frameless());
        let full_bleed_body = frameless_addon
            || self.tab == GameTab::Home
            || (supports_options && matches!(self.tab, GameTab::Options | GameTab::Advanced));
        let catalog_back = browsing
            .then(|| {
                let panel = self.details_runtime.addon_panel.as_ref()?.panel.clone();
                let (back_id, back_label, active) = panel.read(cx).fullscreen_back()?;
                let accent = Hsla::from(rgb(colors.accent));
                let rest_bg = Hsla::from(colors.overlay).blend(accent.opacity(0.22));
                let hover_bg = Hsla::from(colors.overlay).blend(accent.opacity(0.36));
                Some(
                    div()
                        .id("game-details-catalog-back")
                        .debug_selector(|| "game-details-catalog-back".into())
                        .absolute()
                        .top(px(58.))
                        .right(px(14.))
                        .max_w(px(if dw <= 600. { 170. } else { 188. }))
                        .min_h(px(36.))
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(px(11.))
                        .border_1()
                        .border_color(accent.opacity(0.55))
                        .bg(rest_bg)
                        .shadow(vec![BoxShadow {
                            color: rgba(0x00000033).into(),
                            offset: point(px(0.), px(4.)),
                            blur_radius: px(6.),
                            spread_radius: px(0.),
                        }])
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(if dw <= 600. { 6. } else { 8. }))
                        .text_size(px(if dw <= 600. { 12. } else { 13. }))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(colors.text))
                        .when(!active, |d| d.opacity(0.45))
                        .when(active, |d| {
                            d.cursor_pointer()
                                .hover(move |d| d.bg(hover_bg).border_color(accent))
                        })
                        .child(
                            icon(cx, "hub-left")
                                .size(px(18.))
                                .flex_shrink_0()
                                .text_color(rgb(colors.text)),
                        )
                        .child(div().min_w_0().truncate().child(back_label))
                        .on_click(move |_, _, cx| {
                            if active {
                                panel.update(cx, |p, cx| p.trigger_action(back_id.clone(), cx));
                            }
                        })
                        .into_any_element(),
                )
            })
            .flatten();
        let mut scrollbar = crate::widgets::scrollbar::vertical_scrollbar(
            "game-details-scrollbar",
            &self.details_runtime.scrollbar,
            6.,
            |s, hover, _| s.details_runtime.scrollbar.hover = hover,
            |s, y, _| {
                s.details_runtime.dismiss_dropdown();
                s.details_runtime.scrollbar.start_thumb_drag(y);
                s.details_runtime.active_scrollbar = true;
            },
            self.preferences.reduce_motion,
            cx,
        );
        let frosted_backdrop = if colors.opaque {
            Hsla::from(rgb(colors.surface))
        } else if colors.light {
            Hsla::from(rgba(0xf6f7fc85))
        } else {
            Hsla::from(rgba(0x0c0d1575))
        };
        let catalog_footer = if browsing {
            self.details_runtime
                .addon_panel
                .as_ref()
                .and_then(|mounted| {
                    mounted
                        .panel
                        .update(cx, |panel, cx| panel.render_subpage_footer(cx))
                })
        } else {
            None
        };
        let content = if browsing {
            div()
                .relative()
                .size_full()
                .min_w_0()
                .min_h_0()
                .flex()
                .flex_col()
                .children(header.map(|header| {
                    div().w_full().min_w_0().flex_shrink_0().child(header)
                }))
                .child(
                    div()
                        .id("game-details-catalog")
                        .debug_selector(|| "game-details-catalog".into())
                        .relative()
                        .flex_1()
                        .w_full()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .border_t_1()
                        .border_color(colors.line)
                        .bg(frosted_backdrop)
                        .when(!colors.opaque, |d| {
                            d.backdrop_blur(px(colors.panel_blur * 2.))
                        })
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .w_full()
                                .min_h_0()
                                .child(
                                    div()
                                        .id("game-details-scroll")
                                        .debug_selector(|| "game-details-scroll".into())
                                        .size_full()
                                        .overflow_y_scroll()
                                        .track_scroll(
                                            &self.details_runtime.scrollbar.scroll,
                                        )
                                        .on_scroll_wheel(cx.listener(|s, _, _, cx| {
                                            s.details_runtime.dismiss_dropdown();
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .id("game-details-body")
                                                .debug_selector(|| {
                                                    "game-details-body".into()
                                                })
                                                .w_full()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .child(body),
                                        ),
                                )
                                .children(scrollbar.take()),
                        )
                        .children(catalog_footer),
                )
                .into_any_element()
        } else {
            div()
                .id("game-details-scroll")
                .debug_selector(|| "game-details-scroll".into())
                .flex_1()
                .w_full()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.details_runtime.scrollbar.scroll)
                .on_scroll_wheel(cx.listener(|s, _, _, cx| {
                    s.details_runtime.dismiss_dropdown();
                    cx.notify();
                }))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .min_w_0()
                        .min_h(px(dh - 2.))
                        .flex()
                        .flex_col()
                        .children(header.map(|header| {
                            div().w_full().min_w_0().flex_shrink_0().child(header)
                        }))
                        .children(tabs.map(|tabs| {
                            div().w_full().min_w_0().flex_shrink_0().child(tabs)
                        }))
                        .child(
                            div()
                                .id("game-details-body")
                                .debug_selector(|| "game-details-body".into())
                                .w_full()
                                .min_w_0()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .bg(frosted_backdrop)
                                .when(!colors.opaque, |d| {
                                    d.backdrop_blur(px(colors.panel_blur * 2.))
                                })
                                .when(!full_bleed_body, |d| {
                                    d.px(px(horiz_pad)).pt(px(20.)).pb(px(28.))
                                })
                                .child(body),
                        ),
                )
                .into_any_element()
        };
        let surface = div()
            .id("game-details-surface")
            .debug_selector(|| "game-details-surface".into())
            .relative()
            .flex_1()
            .w_full()
            .min_h_0()
            .rounded(px(23.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .children(material::background(&game, colors.light))
            .child(content);
        let sticky = !browsing
            && (-f32::from(self.details_runtime.scrollbar.scroll.offset().y))
                > self.details_runtime.header_height.get()
            && self.details_runtime.header_height.get() > 0.;
        let sticky_tabs = sticky.then(|| {
            div()
                .id("game-details-sticky-tabs")
                .debug_selector(|| "game-details-sticky-tabs".into())
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bg(if colors.light {
                    rgba(0xf6f7fce8)
                } else {
                    rgba(0x0c0d15d1)
                })
                .when(!colors.opaque, |d| {
                    d.backdrop_blur(px(colors.panel_blur * 2.))
                })
                .child(self.game_details_tabs(cx))
        });
        let close = div()
            .id("game-details-close")
            .debug_selector(|| "game-details-close".into())
            .absolute()
            .top(px(14.))
            .right(px(14.))
            .size(px(34.))
            .rounded_full()
            .border_1()
            .border_color(rgba(0xffffff2e))
            .bg(rgba(0x00000099))
            .when(!colors.opaque, |d| {
                d.backdrop_blur(px(colors.panel_blur * 1.25))
            })
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .track_focus(&close_focus)
            .tab_index(0)
            .hover(|d| d.bg(rgba(0xef444466)))
            .child(icon(cx, "close").size(px(16.)).text_color(white()))
            .on_click(cx.listener(|s, _, w, cx| s.close_game_details(w, cx)))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.close_game_details(w, cx);
                    cx.stop_propagation();
                }
            }));
        let opacity = self.details_opacity(window);
        Some(
            div()
                .opacity(opacity)
                .id("game-details-overlay")
                .occlude()
                .debug_selector(|| "game-details-overlay".into())
                .absolute()
                .top(px(crate::screens::titlebar::HEIGHT))
                .bottom_0()
                .left_0()
                .right_0()
                .bg(rgba(0x00000085))
                .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, w, cx| {
                        s.close_game_details(w, cx);
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("game-details-dialog")
                        .debug_selector(|| "game-details-dialog".into())
                        .occlude()
                        .track_focus(self.details_runtime.focus.as_ref().unwrap())
                        .relative()
                        .w(px(dw))
                        .h(px(dh))
                        .max_h(px(dh))
                        .min_h_0()
                        .bg(rgb(if colors.light { 0xf2f3f8 } else { 0x0e1018 }))
                        .rounded(px(24.))
                        .clip_corners()
                        .shadow(vec![BoxShadow {
                            color: rgba(0x00000080).into(),
                            offset: point(px(0.), px(24.)),
                            blur_radius: px(80.),
                            spread_radius: px(0.),
                        }])
                        .border_1()
                        .border_color(colors.line)
                        .overflow_hidden()
                        .font_family(crate::widgets::typography::BODY)
                        .text_size(px(16. * scale))
                        .line_height(relative(1.5))
                        .text_color(rgb(colors.text))
                        .flex()
                        .flex_col()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|_, _, _, cx| cx.stop_propagation()),
                        )
                        .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                            if e.keystroke.key == "tab" {
                                let order = s.details_runtime.order.borrow();
                                let handles = s.details_runtime.controls.borrow();
                                if !order.is_empty() {
                                    let current = order.iter().position(|key| {
                                        handles.get(key).is_some_and(|h| h.is_focused(w))
                                    });
                                    let next = match current {
                                        Some(i) if e.keystroke.modifiers.shift => {
                                            (i + order.len() - 1) % order.len()
                                        }
                                        Some(i) => (i + 1) % order.len(),
                                        None if e.keystroke.modifiers.shift => order.len() - 1,
                                        None => 0,
                                    };
                                    if let Some(handle) = handles.get(&order[next]) {
                                        w.focus(handle);
                                    }
                                }
                                cx.stop_propagation();
                                return;
                            }
                            if e.keystroke.key == "escape" {
                                if !s.close_game_details_popup_on_escape(w, cx) {
                                    s.close_game_details(w, cx);
                                }
                                cx.stop_propagation();
                            }
                        }))
                        .child(surface)
                        .children(scrollbar)
                        .children(sticky_tabs)
                        .child(close)
                        .children(catalog_back),
                )
                .into_any_element(),
        )
    }

    pub(crate) fn close_game_details_popup_on_escape(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.details_runtime.winetricks.is_some() {
            self.close_winetricks(window, cx);
            return true;
        }
        if let Some(dd) = self.details_runtime.dropdown.take() {
            window.focus(&dd.return_focus);
            cx.notify();
            return true;
        }
        if self.details_runtime.settings.confirm_reset.take().is_some() {
            cx.notify();
            return true;
        }
        if self.close_steam_setup_dialog(window, cx) {
            return true;
        }
        if self.details_runtime.pelirun.take().is_some() {
            cx.notify();
            return true;
        }
        if self.tab == GameTab::Addon
            && let Some(mounted) = self.details_runtime.addon_panel.as_ref()
            && let Some(action) = mounted.panel.read(cx).dialog_close_action()
        {
            mounted
                .panel
                .update(cx, |p, cx| p.trigger_action(action, cx));
            return true;
        }
        if self.tab == GameTab::Addon
            && self.details_runtime.addon_fullscreen
            && let Some(mounted) = self.details_runtime.addon_panel.as_ref()
            && let Some((back_id, _, true)) = mounted.panel.read(cx).fullscreen_back()
        {
            mounted
                .panel
                .update(cx, |p, cx| p.trigger_action(back_id, cx));
            return true;
        }
        false
    }

    pub(crate) fn game_details_popup_layer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !matches!(self.route, Route::Game(_)) {
            return None;
        }
        if let Some(dd) = self.details_runtime.dropdown.clone() {
            if self.details_runtime.scrollbar.scroll.offset() != dd.scroll_snapshot {
                self.details_runtime.dismiss_dropdown();
                return None;
            }
            let wh = f32::from(window.bounds().size.height);
            let anchor = self
                .details_runtime
                .anchor_bounds
                .borrow()
                .get(&dd.key)
                .map(|c| c.get())
                .filter(|b| b.size.width > px(0.) && b.size.height > px(0.))
                .unwrap_or(dd.bounds);
            if f32::from(anchor.bottom()) <= 56. || f32::from(anchor.top()) >= wh - 8. {
                self.details_runtime.dismiss_dropdown();
                return None;
            }
            let min_width = match &dd.kind {
                DetailsDropdownKind::ProtonPicker { .. } => 0.,
            };
            let max_h = match &dd.kind {
                DetailsDropdownKind::ProtonPicker { .. } => 320.0,
            };
            let layout = crate::widgets::selection::bounded_dropdown_layout(
                anchor,
                window.bounds().size,
                max_h,
                min_width,
            );
            let body = match &dd.kind {
                DetailsDropdownKind::ProtonPicker { query } => {
                    self.render_proton_picker_popup(query, layout.max_height - 12., cx)
                }
            };
            let mut panel = crate::widgets::selection::compact_surface(
                cx,
                "details-dropdown-menu".into(),
                layout.width,
            )
            .debug_selector(|| "details-dropdown-menu".into())
            .absolute()
            .left(px(layout.left))
            .max_h(px(layout.max_height))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .child(body);
            panel = if layout.opens_below {
                panel.top(px(layout.top))
            } else {
                panel.bottom(px(layout.bottom))
            };
            return Some(
                div()
                    .id("details-dropdown-backdrop")
                    .absolute()
                    .inset_0()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, _, _, cx| {
                            s.details_runtime.dismiss_dropdown();
                            cx.notify();
                            cx.stop_propagation();
                        }),
                    )
                    .child(panel)
                    .into_any_element(),
            );
        }
        self.steam_setup_dialog(window, cx)
            .or_else(|| self.pelirun_modal_layer(cx))
            .or_else(|| self.reset_confirm_modal_layer(cx))
    }
    fn detail_control(&self, key: &str, cx: &mut Context<Self>) -> FocusHandle {
        let mut order = self.details_runtime.order.borrow_mut();
        if !order.iter().any(|k| k == key) {
            order.push(key.to_owned());
        }
        self.details_runtime
            .controls
            .borrow_mut()
            .entry(key.into())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }
    fn game_tab_label(&self, tab: GameTab) -> String {
        match tab {
            GameTab::Home => self.i18n.section("native-chrome", "details_home"),
            GameTab::Addon => String::new(),
            GameTab::Overview => self.i18n.modern("overview"),
            GameTab::Options => self.i18n.modern("options"),
            GameTab::Advanced => self.i18n.section("ui-app", "advanced"),
            GameTab::Reset => self.i18n.section("ui-app", "reset"),
        }
    }
    fn game_details_tabs(&mut self, cx: &mut Context<Self>) -> AnyElement {
        self.game_workspace_tabs(cx)
    }
}

#[cfg(all(test, feature = "ui-tests"))]
mod tests {
    use crate::{
        navigation::{GameTab, Route},
        state::Shell,
    };
    use gpui::{Focusable, Modifiers, TestAppContext, point, px, size};
    pub(super) fn fixture(name: &str) -> (std::path::PathBuf, peligames_desktop::DesktopServices) {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!(
            "peligames-details-ui-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("game")).unwrap();
        let host = peligames_desktop::DesktopServices::open(root.join("config")).unwrap();
        let exe = root.join("game/Game.exe");
        let mut bytes = vec![0; 134];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&128u32.to_le_bytes());
        bytes[128..132].copy_from_slice(b"PE\0\0");
        bytes[132..134].copy_from_slice(&0x8664u16.to_le_bytes());
        std::fs::write(&exe, bytes).unwrap();
        let runner = root.join("GE-fixture");
        std::fs::create_dir_all(&runner).unwrap();
        std::fs::write(runner.join("proton"), b"#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(
            runner.join("proton"),
            std::fs::Permissions::from_mode(0o755),
        )
        .unwrap();
        host.add_existing_game(peligames_desktop::installation::InstallationRequest {
            name: "Details fixture".into(),
            directory: root.join("prefix").to_string_lossy().into_owned(),
            executable: exe.to_string_lossy().into_owned(),
            proton: runner.to_string_lossy().into_owned(),
            cover_url: None,
        })
        .unwrap();
        (root, host)
    }
    #[gpui::test]
    fn game_details_overlay_preserves_library_uses_real_metadata_and_closes_with_escape(
        cx: &mut TestAppContext,
    ) {
        let (root, host) = fixture("overlay");
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1280.), px(1000.)));
        cx.run_until_parked();
        let cover = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(cover.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("library-cover-0").is_some(),
            "Library must remain mounted behind details"
        );
        let titlebar = cx.debug_bounds("window-titlebar").unwrap();
        let mask = cx.debug_bounds("game-details-overlay").unwrap();
        assert!(
            (f32::from(mask.top() - titlebar.bottom())).abs() <= 1.,
            "backdrop must meet the titlebar: {mask:?} {titlebar:?}"
        );
        let dialog = cx.debug_bounds("game-details-dialog").unwrap();
        assert!(
            (f32::from(dialog.size.width) - 1200.).abs() < 2.,
            "{dialog:?}"
        );
        assert!(dialog.top() >= px(50.) && dialog.bottom() <= px(980.));
        assert!(cx.debug_bounds("details-home").is_some());
        let target = cx.debug_bounds("details-home-Overview").unwrap();
        cx.simulate_click(target.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-path-prefix").is_some());
        assert!(cx.debug_bounds("details-path-executable").is_some());
        cx.update(|_, cx| {
            let s = view.read(cx);
            assert_eq!(
                s.details_runtime.analysis.as_ref().unwrap().architecture,
                "64-bits"
            );
        });
        let favorite = cx.debug_bounds("details-favorite").unwrap();
        cx.simulate_click(favorite.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(host.library().unwrap()[0].favorite);
        let copy = cx.debug_bounds("details-copy-prefix").unwrap();
        cx.simulate_click(copy.center(), Modifiers::default());
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            root.join("prefix").to_string_lossy()
        );
        // Selected identity survives a reorder while the dialog is open.
        view.update(cx, |s, cx| {
            let mut other = s.games[0].clone();
            other.info.path = "/fixture/other".into();
            other.info.name = "Other".into();
            s.games.insert(0, other);
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx)
                    .details_runtime
                    .selected
                    .as_ref()
                    .unwrap()
                    .info
                    .name,
                "Details fixture"
            )
        });
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));
        cx.update(|_, cx| assert!(view.read(cx).details_runtime.selected.is_none()));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[gpui::test]
    fn details_focus_cycles_inside_dialog_tabs_use_arrows_and_window_sizes_match_original(
        cx: &mut TestAppContext,
    ) {
        let (root, host) = fixture("focus");
        let mut snapshot = host.addon_overview().unwrap();
        for raw in [
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../addons/optiscaler/manifest.json"
            )),
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../addons/anr/manifest.json"
            )),
        ] {
            let manifest: peligames_addon_kit::manifest::Manifest =
                serde_json::from_str(raw).unwrap();
            let version = manifest.version.clone();
            snapshot.state.addons.insert(
                manifest.id.clone(),
                peligames_addon_kit::registry::Installed {
                    enabled: true,
                    selected: Some(version.clone()),
                    versions: std::collections::BTreeMap::from([(
                        version,
                        peligames_addon_kit::registry::InstalledVersion {
                            local: true,
                            manifest,
                            archive_sha256: String::new(),
                            contents_sha256: String::new(),
                            consumers: Default::default(),
                        },
                    )]),
                },
            );
        }
        let (view, cx) = cx.add_window_view(|w, cx| Shell::new(host, root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.preferences.reduce_motion = true;
            s.library_runtime.loaded = true;
            s.hub.overview = Some(snapshot);
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        let cover = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(cover.center(), Modifiers::default());
        cx.run_until_parked();
        cx.simulate_keystrokes("tab");
        cx.update(|w, cx| {
            let s = view.read(cx);
            assert!(s.details_runtime.controls.borrow()["game-details-close"].is_focused(w));
        });
        // Shift+Tab wraps to the last visible control, never to the background search.
        cx.simulate_keystrokes("shift-tab");
        cx.update(|w, cx| {
            let s = view.read(cx);
            assert!(!s.query.focus_handle(cx).is_focused(w));
            assert!(
                s.details_runtime.controls.borrow()
                    [s.details_runtime.order.borrow().last().unwrap()]
                .is_focused(w)
            );
        });
        for selector in [
            "details-home-addon-optiscaler",
            "game-tab-Home",
            "details-home-addon-anr",
        ] {
            let target = cx.debug_bounds(selector).unwrap();
            cx.simulate_click(target.center(), Modifiers::default());
            cx.run_until_parked();
        }
        view.update_in(cx, |s, w, _| {
            w.focus(&s.details_runtime.controls.borrow()["game-addon-tab-optiscaler"]);
        });
        cx.simulate_keystrokes("right");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let s = view.read(cx);
            assert_eq!(s.tab, GameTab::Addon);
            assert_eq!(s.details_runtime.workspace.addon.as_deref(), Some("anr"));
        });
        for selector in ["game-tab-Home", "details-home-Options"] {
            let target = cx.debug_bounds(selector).unwrap();
            cx.simulate_click(target.center(), Modifiers::default());
            cx.run_until_parked();
        }
        for width in [960., 1600.] {
            cx.simulate_resize(size(px(width), px(900.)));
            cx.run_until_parked();
            let dialog = cx.debug_bounds("game-details-dialog").unwrap();
            assert!(dialog.left() >= px(19.) && dialog.right() <= px(width - 19.));
            let title = cx.debug_bounds("details-title").unwrap();
            assert!(title.right() <= dialog.right());
            let play = cx.debug_bounds("details-play").unwrap();
            assert!(play.right() <= dialog.right());
        }
        cx.simulate_click(point(px(15.), px(80.)), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).route, Route::Library));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui::test]
    fn details_settings_tabs_and_executable_modal_persist_to_desktop_services(
        cx: &mut TestAppContext,
    ) {
        let (root, host) = fixture("settings");
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        let sources = cx.update(|_, cx| view.read(cx).library_sources.clone());
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1280.), px(1500.)));
        cx.run_until_parked();

        let cover = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(cover.center(), Modifiers::default());
        cx.run_until_parked();

        // 2. Options inside Home: launch options popover + steam_client toggle + Game/ExecutableChoiceModal.
        let home_tab = cx.debug_bounds("game-tab-Home").unwrap();
        cx.simulate_click(home_tab.center(), Modifiers::default());
        cx.run_until_parked();
        let options_btn = cx.debug_bounds("details-home-Options").unwrap();
        cx.simulate_click(options_btn.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-save-status-badge").is_none());
        assert!(cx.debug_bounds("opts-launch-input-bar").is_some());
        view.update(cx, |s, cx| {
            if let Some(input) = &s.details_runtime.settings.launch_options_input {
                input.update(cx, |ti, cx| ti.set_content("PROTON_LOG=1".into(), cx));
            }
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-save-status-badge").is_some());
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(3));
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-save-status-badge").is_none());
        // Without UMU_USE_STEAM in the runner script, enabling steam_client is rejected cleanly.
        let steam_sw = cx.debug_bounds("opts-steam-client-switch").unwrap();
        cx.simulate_click(steam_sw.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let err = view.read(cx).details_runtime.settings.error.as_deref();
            assert!(err.is_some_and(|e| e.contains("UMU_USE_STEAM")), "{err:?}");
        });
        // Once the Proton runner advertises UMU_USE_STEAM, toggling persists cleanly.
        std::fs::write(
            root.join("GE-fixture/proton"),
            b"#!/bin/sh\n# UMU_USE_STEAM\nexit 0\n",
        )
        .unwrap();
        let steam_sw = cx.debug_bounds("opts-steam-client-switch").unwrap();
        cx.simulate_click(steam_sw.center(), Modifiers::default());
        cx.run_until_parked();
        let after_opts = host
            .game_advanced_settings(&sources, &host.library().unwrap()[0])
            .unwrap();
        assert_eq!(after_opts.launch_options.as_deref(), Some("PROTON_LOG=1"));
        assert!(after_opts.on("steam_client"));

        let game_cat = cx.debug_bounds("options-category-game").unwrap();
        cx.simulate_click(game_cat.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-save-status-badge").is_none());
        assert!(cx.debug_bounds("opts-save-name").is_none());
        for selector in [
            "opts-name-input-bar",
            "opts-prefix-input-bar",
            "opts-choose-prefix",
            "opts-executable-input-bar",
            "opts-browse-exe",
            "opts-run-prefix-program",
            "opts-toggle-prefix-programs",
        ] {
            assert!(
                cx.debug_bounds(selector).is_some(),
                "missing game config selector {selector}"
            );
        }
        assert!(cx.debug_bounds("opts-prefix-programs-panel").is_none());
        let toggle_programs = cx.debug_bounds("opts-toggle-prefix-programs").unwrap();
        cx.simulate_click(toggle_programs.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("opts-prefix-programs-panel").is_some());
        let toggle_programs = cx.debug_bounds("opts-toggle-prefix-programs").unwrap();
        cx.simulate_click(toggle_programs.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("opts-prefix-programs-panel").is_none());
        view.update(cx, |s, cx| {
            if let Some(input) = &s.details_runtime.settings.name_input {
                input.update(cx, |ti, cx| ti.set_content("Fixture Renamed".into(), cx));
            }
            cx.notify();
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-save-status-badge").is_some());
        assert_eq!(host.library().unwrap()[0].info.name, "Fixture Renamed");
        let choose_exe = cx.debug_bounds("opts-choose-exe").unwrap();
        cx.simulate_click(choose_exe.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("executable-choice-dialog").is_some());
        let confirm_exe = cx.debug_bounds("exe-choice-confirm").unwrap();
        cx.simulate_click(confirm_exe.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let m = &view.read(cx).details_runtime.settings.executable_modal;
            assert!(
                m.is_none(),
                "modal stayed open: busy={:?} error={:?} selected={:?} choices={:?}",
                m.as_ref().map(|x| x.busy),
                m.as_ref().map(|x| &x.error),
                m.as_ref().map(|x| &x.selected),
                m.as_ref().map(|x| x.choices.len()),
            );
        });

        // 3. Advanced category inside Options: category grid -> group selection -> zink option toggle + back button.
        let adv_cat = cx.debug_bounds("options-category-advanced").unwrap();
        cx.simulate_click(adv_cat.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).details_runtime.settings.group.is_none());
        });
        let hw_group = cx.debug_bounds("adv-group-hardware").unwrap();
        cx.simulate_click(hw_group.center(), Modifiers::default());
        cx.run_until_parked();
        let zink_sw = cx.debug_bounds("adv-opt-zink").unwrap();
        cx.simulate_click(zink_sw.center(), Modifiers::default());
        cx.run_until_parked();
        let after_adv = host
            .game_advanced_settings(&sources, &host.library().unwrap()[0])
            .unwrap();
        assert!(after_adv.on("zink"));
        let adv_back = cx.debug_bounds("adv-back-categories").unwrap();
        cx.simulate_click(adv_back.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).details_runtime.settings.group.is_none());
        });
    }

    #[gpui::test]
    fn details_chips_copy_dropdowns_dll_pills_and_pelirun_behave_like_original(
        cx: &mut TestAppContext,
    ) {
        let (root, host) = fixture("parity");
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        let sources = cx.update(|_, cx| view.read(cx).library_sources.clone());
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1280.), px(900.)));
        cx.run_until_parked();

        let cover = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(cover.center(), Modifiers::default());
        cx.run_until_parked();

        // 1. Open Overview from Home; copy feedback transitions tile to copied state.
        let overview = cx.debug_bounds("details-home-Overview").unwrap();
        cx.simulate_click(overview.center(), Modifiers::default());
        cx.run_until_parked();
        let copy_game = cx.debug_bounds("details-copy-game").unwrap();
        cx.simulate_click(copy_game.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).details_runtime.copied_tile.as_deref(),
                Some("game")
            );
        });

        // 3. Options: Proton searchable picker + DLL pills + PeliRun modal + layered Escape.
        view.update(cx, |s, cx| {
            s.tab = GameTab::Options;
            cx.notify();
        });
        cx.run_until_parked();

        // Scroll down to reveal Proton/DLLs/PeliRun controls cleanly in 900px viewport.
        cx.simulate_resize(size(px(1280.), px(1600.)));
        cx.run_until_parked();

        let proton_other = cx.debug_bounds("opts-proton-other").unwrap();
        cx.simulate_click(proton_other.center(), Modifiers::default());
        cx.run_until_parked();
        let proton_bar = cx.debug_bounds("details-proton-segments").unwrap();
        let proton_menu = cx.debug_bounds("details-dropdown-menu").unwrap();
        assert!((f32::from(proton_menu.left() - proton_bar.left())).abs() <= 1.);
        assert!((f32::from(proton_menu.right() - proton_bar.right())).abs() <= 1.);
        assert!(cx.debug_bounds("proton-picker-list").is_some());
        // Escape closes Proton dropdown WITHOUT closing Game Details.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).details_runtime.dropdown.is_none());
            assert!(matches!(view.read(cx).route, Route::Game(_)));
        });

        // WineDllPriorities: inline bar validates, auto-saves valid input, renders pills, removes one pill, resets all.
        assert!(cx.debug_bounds("opts-dll-input-bar").is_some());
        view.update(cx, |s, cx| {
            if let Some(input) = &s.details_runtime.settings.dll_overrides_input {
                input.update(cx, |ti, cx| ti.set_content("bad_syntax".into(), cx));
            }
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).details_runtime.settings.error.is_some());
        });

        view.update(cx, |s, cx| {
            if let Some(input) = &s.details_runtime.settings.dll_overrides_input {
                input.update(cx, |ti, cx| {
                    ti.set_content("dxgi=n,b;dinput8=n,b".into(), cx)
                });
            }
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("opts-dll-pill-0").is_some());
        assert!(cx.debug_bounds("opts-dll-pill-1").is_some());

        let rm_0 = cx.debug_bounds("opts-dll-rm-0").unwrap();
        cx.simulate_click(rm_0.center(), Modifiers::default());
        cx.run_until_parked();
        let after_rm = host
            .game_advanced_settings(&sources, &host.library().unwrap()[0])
            .unwrap();
        assert_eq!(after_rm.dll_overrides, "dinput8=n,b");

        let reset_dll = cx.debug_bounds("opts-dll-reset").unwrap();
        cx.simulate_click(reset_dll.center(), Modifiers::default());
        cx.run_until_parked();
        let after_dll_reset = host
            .game_advanced_settings(&sources, &host.library().unwrap()[0])
            .unwrap();
        assert!(after_dll_reset.dll_overrides.is_empty());

        // PeliRun isolated export modal: target switching + layered Escape dismissal.
        let pelirun_root = root.join("pelirun-isolated");
        std::fs::create_dir_all(root.join("prefix")).unwrap();
        view.update(cx, |s, cx| {
            // MangoHUD binary is not guaranteed on PATH inside isolated CI containers.
            s.details_runtime.settings.draft.mangohud_enabled = Some(false);
            s.details_runtime.settings.draft.mangohud_fps_limit = None;
            s.details_runtime.pelirun = Some(super::pelirun::PeliRunModalState {
                game_name: "Details fixture".into(),
                installation: root.join("prefix").to_string_lossy().into_owned(),
                target: super::pelirun::PeliRunTarget::Steam,
                export: None,
                busy: false,
                error: None,
                copied_key: None,
                help_open: false,
                custom_fixture: Some((pelirun_root.clone(), b"#!/bin/sh\n".to_vec())),
            });
            s.export_pelirun_profile_async(cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("details-pelirun-modal").is_some());
        cx.update(|_, cx| {
            let p = view.read(cx).details_runtime.pelirun.as_ref().unwrap();
            assert!(!p.busy);
            assert!(p.error.is_none(), "unexpected error: {:?}", p.error);
            assert!(p.export.is_some());
        });
        assert!(pelirun_root.join("pelirun").is_file());
        let heroic_btn = cx.debug_bounds("pelirun-target-Heroic").unwrap();
        cx.simulate_click(heroic_btn.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx)
                    .details_runtime
                    .pelirun
                    .as_ref()
                    .map(|p| p.target),
                Some(super::pelirun::PeliRunTarget::Heroic)
            );
        });
        // Escape closes PeliRun modal BEFORE closing Game Details.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert!(view.read(cx).details_runtime.pelirun.is_none());
            assert!(matches!(view.read(cx).route, Route::Game(_)));
        });
        // Second Escape closes Game Details.
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(view.read(cx).route, Route::Library);
            assert!(view.read(cx).details_runtime.selected.is_none());
        });

        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui::test]
    fn animated_close_from_event_context_returns_to_library_without_panicking(
        cx: &mut TestAppContext,
    ) {
        let (root, host) = fixture("animated-close");
        let (view, cx) =
            cx.add_window_view(|w, cx| Shell::new(host.clone(), root.join("home"), w, cx));
        view.update(cx, |s, cx| {
            s.library_runtime.loaded = true;
            s.preferences.reduce_motion = false;
            cx.notify();
        });
        cx.update(|w, _| w.activate_window());
        cx.simulate_resize(size(px(1280.), px(1000.)));
        cx.run_until_parked();

        let cover = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(cover.center(), Modifiers::default());
        cx.run_until_parked();
        assert!(cx.debug_bounds("game-details-dialog").is_some());
        let expected_return_focus =
            view.read_with(cx, |s, _| s.details_runtime.return_focus.clone());

        // Starting the animated exit outside request_layout/prepaint/paint must not panic.
        view.update(cx, |s, cx| s.start_closing_game_details(cx));
        cx.run_until_parked();

        // Advance past the 180ms exit fade so the next frame finishes closing back to the library.
        view.update(cx, |s, cx| {
            s.details_runtime.motion.closing =
                Some(std::time::Instant::now() - std::time::Duration::from_millis(250));
            cx.notify();
        });
        cx.run_until_parked();

        cx.update(|w, cx| {
            let shell = view.read(cx);
            assert_eq!(shell.route, Route::Library);
            assert!(shell.details_runtime.selected.is_none());
            assert!(shell.details_runtime.motion.closing.is_none());
            assert!(!shell.is_cover_away(&shell.games[0]));
            if let Some(focus) = expected_return_focus.as_ref() {
                assert!(focus.is_focused(w));
            }
        });

        // Library cover remains interactive (overlay is gone) after returning from details.
        let cover_again = cx.debug_bounds("library-cover-0").unwrap();
        cx.simulate_click(cover_again.center(), Modifiers::default());
        cx.run_until_parked();
        cx.update(|_, cx| {
            let shell = view.read(cx);
            assert!(matches!(shell.route, Route::Game(0)));
        });

        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(all(test, feature = "ui-tests"))]
#[path = "details/corner_tests.rs"]
mod corner_tests;
#[cfg(all(test, feature = "ui-tests"))]
#[path = "details/geometry_tests.rs"]
mod geometry_tests;
