//! TitleBar's four optional controls: LauncherUpdateIndicator, CreditsModal,
//! LauncherSettingsMenu and NotificationCenter. Window chrome stays separate.
mod credits;
mod notice_motion;
mod notifications;
mod settings;
mod running;
pub(crate) mod updates;
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    state::Shell,
    widgets::{icons::icon, *},
};
use gpui::{prelude::*, *};
use peligames_desktop::notifications::{Notice, Store};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    time::{Duration, Instant},
};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    Settings,
    Bell,
    Running,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    Credits,
    Update,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Language,
    Effects,
}
/// A passing notice, for screens that draw it by themselves.
pub(crate) struct StandingNotice {
    pub title: String,
    pub message: String,
    pub error: bool,
}
#[derive(Default)]
pub struct State {
    loaded: bool,
    pub popup: Option<Popup>,
    running: running::Running,
    pub modal: Option<Modal>,
    choice: Option<Choice>,
    submenu_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    settings_material: crate::widgets::dialog::Material,
    pub store: Store,
    license: bool,
    pages: Option<Vec<String>>,
    page: usize,
    license_loading: bool,
    focus: RefCell<BTreeMap<String, FocusHandle>>,
    order: RefCell<Vec<String>>,
    return_focus: Option<FocusHandle>,
    last_feedback: Option<String>,
    pub toasts: Vec<Notice>,
    notices_motion: notice_motion::Motion,
    toast_hover: bool,
    toast_focus: bool,
    toast_subscribed: bool,
    toast_remaining: Option<(String, Duration, Option<Instant>, u64)>,
    material: crate::widgets::dialog::Material,
    scroll: ScrollHandle,
    license_scroll: ScrollHandle,
}
impl Shell {
    pub(crate) fn chrome_blocked(&self, cx: &App) -> bool {
        self.chrome_ui.modal.is_some()
            || self.choosing_battle_net(cx)
            || matches!(self.route, Route::Game(_))
            || self.protons.read(cx).confirmation.is_some()
            || self.disks.blocks_navigation()
            || self.maintenance.reset_open
            || self.maintenance.log.open
            || self.welcome.read(cx).is_open()
            || self.appimage.read(cx).has_dialog()
    }
    pub(crate) fn chrome_focus(&self, key: &str, cx: &mut Context<Self>) -> FocusHandle {
        self.chrome_ui
            .focus
            .borrow_mut()
            .entry(key.into())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }
    fn chrome_button(&self, key: &str, label: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let color = palette(cx).card;
        self.chrome_control(key, label, cx)
            .hover(move |d| d.bg(color))
    }
    fn chrome_control(&self, key: &str, label: String, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = key.to_owned();
        let control = self.chrome_focus(key, cx);
        if !self.chrome_ui.order.borrow().contains(&id) {
            self.chrome_ui.order.borrow_mut().push(id.clone());
        }
        button_frame(cx, SharedString::from(id.clone()))
            .children((!label.is_empty()).then_some(label))
            .debug_selector({
                let id = id.clone();
                move || id.clone()
            })
            .track_focus(&control)
            .tab_index(0)
            .on_click(cx.listener({
                let id = id.clone();
                move |s, _, w, cx| s.chrome_action(&id, w, cx)
            }))
            .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                    s.chrome_action(&id, w, cx);
                    cx.stop_propagation();
                }
            }))
    }
    pub(crate) fn activate_chrome(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if id != "notifications" && self.chrome_blocked(cx) {
            return;
        }
        self.chrome_ui.return_focus = w.focused(cx);
        self.chrome_ui.choice = None;
        match id {
            "credits" => {
                self.chrome_ui.modal = Some(Modal::Credits);
                self.chrome_ui.license = false;
                self.chrome_ui.popup = None;
                w.focus(&self.chrome_focus("chrome-close", cx));
            }
            "quick-settings" => {
                self.chrome_ui.popup = if self.chrome_ui.popup == Some(Popup::Settings) {
                    None
                } else {
                    Some(Popup::Settings)
                };
                if self.chrome_ui.popup.is_some() {
                    w.focus(&self.chrome_focus("quick-preferences", cx));
                }
            }
            "notifications" => {
                self.chrome_ui.popup = if self.chrome_ui.popup == Some(Popup::Bell) {
                    None
                } else {
                    Some(Popup::Bell)
                };
                if self.chrome_ui.popup.is_some() {
                    self.chrome_ui.store.mark_read();
                    self.chrome_ui.toasts.clear();
                    self.chrome_ui.notices_motion.toast_exit = None;
                    self.chrome_ui.notices_motion.swipe = None;
                    self.save_notices();
                    w.focus(&self.chrome_focus("notification-clear", cx));
                }
            }
            "update" => {
                self.chrome_ui.popup = None;
                if self.launcher_updates.read(cx).available() {
                    self.open_update_dialog(w, cx);
                } else {
                    self.launcher_updates
                        .update(cx, |updater, cx| updater.check(true, cx));
                }
            }
            _ => {}
        }
        cx.notify();
    }
    fn chrome_action(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        match id {
            "chrome-close" | "credits-dismiss" | "license-back" | "update-dismiss" => {
                if self.chrome_ui.modal == Some(Modal::Update) && !self.leave_update_dialog(cx) {
                    return;
                }
                if self.chrome_ui.license {
                    self.chrome_ui.license = false;
                    w.focus(&self.chrome_focus("credits-licenses", cx));
                } else {
                    self.chrome_ui.modal = None;
                    if let Some(f) = self.chrome_ui.return_focus.take() {
                        w.focus(&f);
                    }
                }
            }
            "quick-preferences" => {
                self.chrome_ui.popup = None;
                self.activate_navigation(NavDestination::Settings(SettingsPage::Tools), cx);
            }
            "quick-language" => {
                self.chrome_ui.choice = if self.chrome_ui.choice == Some(Choice::Language) {
                    None
                } else {
                    Some(Choice::Language)
                }
            }
            "quick-effects" => {
                self.chrome_ui.choice = if self.chrome_ui.choice == Some(Choice::Effects) {
                    None
                } else {
                    Some(Choice::Effects)
                }
            }
            "language-auto" | "language-pt-BR" | "language-en" => {
                self.select_language(id.trim_start_matches("language-"), cx);
                self.chrome_ui.popup = None;
                self.chrome_ui.choice = None;
                w.focus(&self.chrome_focus("quick-settings", cx));
            }
            "effects-elegant" | "effects-performance" => {
                self.preferences.reduce_motion = id == "effects-performance";
                self.save_preferences(cx);
                self.chrome_ui.choice = None;
                w.focus(&self.chrome_focus("quick-effects", cx));
            }
            "quick-scale-minus" | "quick-scale-plus" => {
                self.preferences.scale = ((self.preferences.scale
                    + if id.ends_with("minus") { -0.1 } else { 0.1 })
                    * 10.)
                    .round()
                    .clamp(6., 15.)
                    / 10.;
                self.save_preferences(cx);
            }
            "notification-clear" if self.chrome_ui.popup == Some(Popup::Bell) => {
                self.clear_chrome_notices(cx);
            }
            "credits-licenses" => {
                self.chrome_ui.license = true;
                self.chrome_ui.page = 0;
                self.chrome_ui
                    .license_scroll
                    .set_offset(point(px(0.), px(0.)));
                self.load_chrome_licenses(cx);
                w.focus(&self.chrome_focus("chrome-close", cx));
            }
            "license-first" => self.chrome_ui.page = 0,
            "license-prev" => self.chrome_ui.page = self.chrome_ui.page.saturating_sub(1),
            "license-next" => {
                self.chrome_ui.page = (self.chrome_ui.page + 1).min(
                    self.chrome_ui
                        .pages
                        .as_ref()
                        .map_or(0, |p| p.len().saturating_sub(1)),
                )
            }
            "license-last" => {
                self.chrome_ui.page = self
                    .chrome_ui
                    .pages
                    .as_ref()
                    .map_or(0, |p| p.len().saturating_sub(1))
            }
            _ if id.starts_with("update-") && id != "update-releases" => {
                self.update_action(id, w, cx);
            }
            _ if id.starts_with("notice:") => {
                self.open_notice(id.trim_start_matches("notice:"), w, cx);
            }
            _ => {
                let url = match id {
                    "credits-support" => "https://livepix.gg/thepelicano",
                    "credits-youtube" => "https://www.youtube.com/@Pelicanux/",
                    "credits-discord" => "https://discord.gg/78XSB9bHst",
                    "credits-source" => "https://github.com/pelicanux/PeliGames/tree/main/licenses",
                    "update-releases" => "https://github.com/pelicanux/PeliGames/releases",
                    "credits-project" => "https://github.com/pelicanux/PeliGames",
                    _ => return,
                };
                self.open_chrome_url(url, cx);
            }
        }
        if ["quick-language", "quick-effects"].contains(&id) {
            let target = match self.chrome_ui.choice {
                Some(Choice::Effects) => {
                    if self.preferences.reduce_motion {
                        "effects-performance"
                    } else {
                        "effects-elegant"
                    }
                }
                Some(Choice::Language) => match self
                    .preferences
                    .language_selection
                    .as_deref()
                    .unwrap_or(&self.preferences.language)
                {
                    "auto" => "language-auto",
                    "pt-BR" => "language-pt-BR",
                    _ => "language-en",
                },
                None => id,
            };
            w.focus(&self.chrome_focus(target, cx));
        }
        if id.starts_with("license-") {
            self.chrome_ui
                .license_scroll
                .set_offset(point(px(0.), px(0.)));
        }
        cx.notify();
    }
    /// `selected` is a language of the launcher, or `auto` for the one of the system.
    pub(crate) fn select_language(&mut self, selected: &str, cx: &mut Context<Self>) {
        self.preferences.language = if selected == "auto" {
            peligames_desktop::preferences::system_language()
        } else {
            selected.into()
        };
        self.preferences.language_selection = Some(selected.into());
        self.save_preferences(cx);
    }
    fn open_chrome_url(&mut self, url: &str, cx: &mut Context<Self>) {
        let host = self.services.clone();
        let url = url.to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { host.open_project_url(&url) })
                .await;
            if let Err(error) = result {
                let _ = this.update(cx, |s, cx| {
                    s.message = Some(error);
                    cx.notify();
                });
            }
        })
        .detach();
    }
    pub(crate) fn sync_chrome_feedback(&mut self, cx: &mut Context<Self>) {
        if !self.chrome_ui.loaded {
            self.chrome_ui.loaded = true;
            self.chrome_ui.store = Store::read(self.services.root()).unwrap_or_default();
            self.launcher_updates
                .update(cx, |updater, cx| updater.start(cx));
        }
        if self.message != self.chrome_ui.last_feedback {
            self.chrome_ui.last_feedback = self.message.clone();
            if let Some(message) = self.message.clone().filter(|s| !s.trim().is_empty()) {
                self.push_notice("info", Some("PeliGames"), message, None, cx);
            }
        }
        self.chrome_toast_timer(cx);
    }
    pub(crate) fn push_notice(
        &mut self,
        target: &str,
        source: Option<&str>,
        message: String,
        action: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        let notice = Self::new_notice(target, source, message, action);
        self.show_feedback_notice(notice, false, cx);
    }

    pub(crate) fn push_execution_notice(
        &mut self,
        source: Option<&str>,
        message: String,
        cx: &mut Context<Self>,
    ) {
        let notice = Self::new_notice("error", source, message, None);
        self.show_feedback_notice(notice, true, cx);
    }

    fn show_feedback_notice(&mut self, notice: Notice, immediate: bool, cx: &mut Context<Self>) {
        self.chrome_ui.store.feedback(notice.clone());
        if self.chrome_ui.popup == Some(Popup::Bell) {
            self.chrome_ui.popup = None;
        }
        self.chrome_ui
            .toasts
            .retain(|n| n.source != notice.source || n.message != notice.message);
        if immediate {
            self.chrome_ui.notices_motion.toast_exit = None;
            self.chrome_ui.toasts.insert(0, notice);
        } else {
            self.chrome_ui.toasts.push(notice);
        }
        self.save_notices();
        self.chrome_toast_timer(cx);
        cx.notify();
    }

    pub(crate) fn record_notice(
        &mut self,
        target: &str,
        source: Option<&str>,
        message: String,
        cx: &mut Context<Self>,
    ) {
        let notice = Self::new_notice(target, source, message, None);
        self.chrome_ui.store.feedback(notice);
        self.save_notices();
        cx.notify();
    }

    fn new_notice(target: &str, source: Option<&str>, message: String, action: Option<&str>) -> Notice {
        let id = format!(
            "{target}:{}:{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        );
        Notice {
            id,
            target: target.into(),
            source: source.map(str::to_owned),
            message: Some(message),
            version: String::new(),
            room_id: None,
            event_id: None,
            action: action.map(str::to_owned),
            unread: true,
        }
    }
    pub(super) fn save_notices(&self) {
        let _ = self.chrome_ui.store.save(self.services.root());
    }
    pub(crate) fn notify_component_update(
        &mut self,
        target: &str,
        version: Option<&str>,
        cx: &mut Context<Self>,
    ) {
        if version.is_none() {
            self.chrome_ui.toasts.retain(|n| n.target != target);
        }
        if let Some(notice) = self.chrome_ui.store.reconcile(
            target,
            version,
            self.chrome_ui.popup == Some(Popup::Bell),
        ) {
            self.chrome_ui.toasts.push(notice);
        }
        self.save_notices();
        cx.notify();
    }
    pub(crate) fn chrome_layer(&mut self, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.chrome_ui.order.borrow_mut().clear();
        if self.chrome_ui.modal.is_some() {
            self.chrome_ui
                .order
                .borrow_mut()
                .push("chrome-close".into());
        }
        let modal = match self.chrome_ui.modal {
            Some(Modal::Credits) => Some(self.chrome_credits(w, cx)),
            Some(Modal::Update) => Some(self.chrome_update(w, cx)),
            None => None,
        };
        let settings = (self.chrome_ui.popup == Some(Popup::Settings))
            .then(|| self.chrome_settings(w, cx));
        let running = self.running_popup(w, cx);
        let notifications = self.notification_layer(w, cx);
        div()
            .absolute()
            .inset_0()
            .children(modal)
            .children(settings)
            .children(running)
            .child(notifications)
            .into_any_element()
    }
    fn chrome_modal(
        &self,
        title: String,
        width: f32,
        body: AnyElement,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = palette(cx);
        let is_credits = self.chrome_ui.modal == Some(Modal::Credits);
        let accent = Hsla::from(rgb(colors.accent));
        let close = if is_credits {
            self.chrome_control("chrome-close", String::new(), cx)
                .p_0()
                .hover(|d| d.bg(rgba(0xf8717126)).border_color(rgba(0xf8717166)))
                .child(icon(cx, "close").size(px(14.)))
        } else {
            self.chrome_button("chrome-close", "×".into(), cx)
        }
        .size(px(27.))
        .rounded_full()
        .flex_shrink_0()
        .when(
            !is_credits && self.launcher_updates.read(cx).holds_dialog(),
            |d| d.opacity(0.45),
        );
        let header = div()
            .flex_shrink_0()
            .px(px(20.))
            .flex()
            .items_center()
            .gap(px(12.))
            .when(!is_credits, |d| {
                d.h(px(48.))
                    .mt(px(12.))
                    .mx(px(18.))
                    .rounded(px(22.))
                    .border_1()
                    .border_color(accent.opacity(0.3))
                    .bg(if colors.light {
                        rgba(0xdce4ee90)
                    } else {
                        rgba(0x0c101890)
                    })
                    .child(div().flex_1().child(crate::widgets::dialog::title(title.clone(), 1., colors.accent)))
            })
            .when(is_credits, |d| {
                d.min_h(px(52.))
                    .border_b_1()
                    .border_color(colors.line)
                    .child(
                        div()
                            .size(px(30.))
                            .flex_shrink_0()
                            .rounded(px(9.))
                            .bg(accent.opacity(0.12))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(cx, "hub-info").size(px(17.)).text_color(accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(16. * self.preferences.scale))
                            .child(title),
                    )
            })
            .child(close);
        div()
            .id("chrome-modal-overlay")
            .absolute()
            .top(px(crate::screens::titlebar::height(cx) + 6.))
            .bottom_0()
            .left_0()
            .right_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgba(0x000000b3)).backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, w, cx| {
                    s.chrome_action("chrome-close", w, cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .id("chrome-modal")
                    .debug_selector(|| "chrome-modal".into())
                    .occlude()
                    .relative()
                    .w(px(width.min(f32::from(w.viewport_size().width) - 32.)))
                    .max_h(px(f32::from(w.viewport_size().height) - crate::screens::titlebar::height(cx) - 38.))
                    .rounded(px(22.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(Hsla::from(rgb(colors.accent)).opacity(0.4))
                    .child(self.chrome_ui.material.layer(colors))
                    .font_family(crate::widgets::typography::BODY)
                    .text_color(rgb(colors.text))
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                        if e.keystroke.key == "escape" {
                            if s.chrome_ui.popup.is_some() {
                                s.chrome_ui.popup = None;
                            } else if !s.leave_update_confirmation(cx) {
                                s.chrome_action("chrome-close", w, cx);
                            }
                            cx.stop_propagation();
                        }
                        if e.keystroke.key == "tab" {
                            let order = s.chrome_ui.order.borrow();
                            let handles = s.chrome_ui.focus.borrow();
                            if !order.is_empty() {
                                let current =
                                    order.iter().position(|key| handles[key].is_focused(w));
                                let i = match current {
                                    Some(i) if e.keystroke.modifiers.shift => {
                                        (i + order.len() - 1) % order.len()
                                    }
                                    Some(i) => (i + 1) % order.len(),
                                    None => 0,
                                };
                                w.focus(&handles[&order[i]]);
                            }
                            cx.stop_propagation();
                        }
                    }))
                    .child(header)
                    .child(body),
            )
            .into_any_element()
    }
    fn close_chrome_popup(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let key = match self.chrome_ui.popup {
            Some(Popup::Bell) => "notifications",
            Some(Popup::Running) => "titlebar-running",
            _ => "quick-settings",
        };
        self.chrome_ui.popup = None;
        self.chrome_ui.choice = None;
        w.focus(&self.chrome_focus(key, cx));
        cx.notify();
    }
}
