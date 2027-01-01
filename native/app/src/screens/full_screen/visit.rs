//! The screens of the window opened from the mode, without leaving the full screen.
//!
//! During a visit the shell draws its own screen as always. Only the title bar and the sidebar
//! give their place to a bar of the mode, which always shows the way back.
use super::{Event, FullScreen, input::Command, pad};
use crate::{
    navigation::{NavDestination, Route},
    screens::titlebar,
    state::Shell,
};
use gpui::{prelude::*, *};
use peligames_desktop::{full_screen::Title, navigation_sound::Tone};

impl Shell {
    pub(crate) fn visiting(&self, cx: &App) -> bool {
        self.full_screen.read(cx).visiting
    }

    /// Opens a destination of the menu. The library is the mode itself.
    pub(crate) fn visit_destination(
        &mut self,
        target: NavDestination,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if target == NavDestination::Social {
            self.visit_community(window, cx);
            return;
        }
        let page = match target {
            NavDestination::Page(route) => Some(route),
            NavDestination::Settings(_) | NavDestination::Social => None,
        };
        let already_there = match page {
            Some(Route::Install) => self.launcher_wizard.is_some() || self.is_at(target, cx),
            _ => self.is_at(target, cx),
        };
        match page {
            Some(Route::Library) => {
                self.full_screen.update(cx, |screen, _| screen.show_library());
                if self.visiting(cx) {
                    self.leave_visit(window, cx);
                }
            }
            _ if already_there => self.begin_visit(cx),
            _ if self.visit_blocked(cx) => {}
            Some(Route::Donate | Route::Membership) => {
                self.activate_navigation(target, cx);
                let message = self.i18n.section("full-screen", "link_opened");
                self.push_notice("info", None, message, None, cx);
            }
            _ => {
                self.close_visit_dialogs(cx);
                // It opens over the current page, which must not be another visit.
                if page == Some(Route::Discord) {
                    self.navigate(Route::Library, cx);
                }
                self.begin_visit(cx);
                self.activate_navigation(target, cx);
            }
        }
        cx.notify();
    }

    /// The community is a title of the mode, which comes back when the person had taken it out.
    fn visit_community(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preferences.full_screen.titles().contains(&Title::Community) {
            self.preferences.full_screen.add(Title::Community);
            self.save_preferences(cx);
        }
        if self.visiting(cx) {
            self.leave_visit(window, cx);
        }
        self.full_screen.update(cx, |screen, cx| {
            screen.show_library();
            screen.choose_title(Title::Community);
            cx.notify();
        });
    }

    /// Opens the page of a game with `open`.
    pub(super) fn visit_game(
        &mut self,
        identity: &str,
        cx: &mut Context<Self>,
        open: impl FnOnce(&mut Self, usize, &mut Context<Self>),
    ) {
        let Some(index) = self.game_index(identity) else {
            return;
        };
        if !self.showing_details_of(index) || !self.game_details_busy(cx) {
            if self.visit_blocked(cx) {
                return;
            }
            open(self, index, cx);
            // The cover would fly from where the library of the window had it.
            self.cover_flight = None;
        }
        self.begin_visit(cx);
    }

    fn begin_visit(&self, cx: &mut Context<Self>) {
        self.full_screen.update(cx, |screen, cx| screen.set_visiting(true, cx));
        cx.notify();
    }

    fn end_visit(&mut self, cx: &mut Context<Self>) {
        self.cover_flight = None;
        self.hints.close();
        self.full_screen.update(cx, |screen, cx| {
            screen.sound(Tone::Back, cx);
            screen.set_visiting(false, cx);
        });
        cx.notify();
    }

    /// Says why nothing opens while something else is running.
    fn visit_blocked(&mut self, cx: &mut Context<Self>) -> bool {
        let blocked = self.visit_working(cx);
        if blocked {
            let message = self.i18n.section("full-screen", "window_busy");
            self.push_notice("info", None, message, None, cx);
        }
        blocked
    }

    fn visit_working(&self, cx: &App) -> bool {
        self.navigation_blocked(cx)
            || self.game_details_busy(cx)
            || self.launcher_wizard.as_ref().is_some_and(|wizard| wizard.busy)
    }

    fn close_visit_dialogs(&mut self, cx: &mut Context<Self>) {
        self.discord_panel_open = false;
        self.close_battle_net_choice(cx);
        self.close_launcher_wizard(cx);
    }

    /// Goes back to the mode. What is still running goes on in the page, which stays as it is.
    pub(crate) fn leave_visit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.visit_working(cx) {
            self.end_visit(cx);
            return;
        }
        self.close_visit_dialogs(cx);
        match self.route {
            Route::Library => {}
            Route::Game(_) => self.close_game_details(window, cx),
            // An unfinished installation asks before it is thrown away.
            _ => self.navigate(Route::Library, cx),
        }
        self.settle_visit(cx);
    }

    /// A visit ends with what it opened, whichever button closed it.
    pub(super) fn settle_visit(&mut self, cx: &mut Context<Self>) {
        let open = self.route != Route::Library
            || self.launcher_wizard.is_some()
            || self.discord_panel_open;
        if self.visiting(cx) && !open {
            self.end_visit(cx);
        }
    }

    /// Escape goes up one level: inside the page first and then back to the mode.
    pub(crate) fn step_back_in_visit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.hub_back(cx) {
            self.full_screen.update(cx, |screen, cx| screen.sound(Tone::Back, cx));
        } else {
            self.leave_visit(window, cx);
        }
    }

    /// The keys that a screen of the window left alone. Returns whether this one goes back when
    /// nothing over the page takes it.
    pub(crate) fn visit_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.visiting(cx) || event.keystroke.modifiers.modified() {
            return false;
        }
        match event.keystroke.key.as_str() {
            "escape" => {
                return !event.is_held
                    && self.interface_runtime.menu.is_none()
                    && !self.installation_proton_open;
            }
            "up" | "left" => self.step_in_visit(true, window, cx),
            "down" | "right" => self.step_in_visit(false, window, cx),
            _ if Command::from_key(&event.keystroke) == Some(Command::Menu) => {
                self.full_screen.update(cx, |screen, cx| screen.on_key_down(event, cx));
            }
            _ => return false,
        }
        cx.stop_propagation();
        false
    }

    /// Each screen of the window already has an order for Tab; the directions follow it.
    fn step_in_visit(&self, backwards: bool, window: &Window, cx: &mut Context<Self>) {
        let before = window.focused(cx);
        let screen = self.full_screen.clone();
        let tab = Keystroke {
            modifiers: Modifiers { shift: backwards, ..Default::default() },
            key: "tab".into(),
            key_char: None,
        };
        pad::send(&self.full_screen, window, cx, move |window, cx| {
            window.dispatch_keystroke(tab, cx);
            screen.update(cx, |screen, cx| {
                screen.stepped_from = Some(before);
                cx.notify();
            });
        });
    }

    /// A control that disappears takes the focus with it, and then no key reaches the page. The
    /// page takes the focus back and the key is sent again.
    pub(super) fn keep_visit_focus(
        &self,
        stroke: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let page = &self.full_screen.read(cx).page_focus;
        if !self.visiting(cx) || page.contains_focused(window, cx) {
            return;
        }
        window.focus(page);
        cx.stop_propagation();
        let stroke = stroke.clone();
        pad::send(&self.full_screen, window, cx, move |window, cx| {
            window.dispatch_keystroke(stroke, cx);
        });
    }

    /// How much bigger what is at the top of the details of a game is seen: it is as far away as
    /// everything else of this mode, and the window has sizes of its own.
    pub(crate) fn details_head_scale(&self, window: &Window, cx: &App) -> f32 {
        if !self.visiting(cx) {
            return 1.;
        }
        super::Metrics::new(window.viewport_size()).visit_scale().max(1.2)
    }

    /// The title bar, or the bar that takes its place in a visit.
    pub(crate) fn top_bar_height(&self, visiting: bool, window: &Window) -> f32 {
        if !visiting {
            return titlebar::HEIGHT;
        }
        titlebar::HEIGHT * super::Metrics::new(window.viewport_size()).visit_scale().max(1.)
    }

    /// What goes around the page during a visit: where the keys arrive when no control has the
    /// focus, and the place of the bar at the top.
    pub(crate) fn frame_visit(&self, root: Stateful<Div>, cx: &App) -> Stateful<Div> {
        root.track_focus(&self.full_screen.read(cx).page_focus).pt(px(titlebar::height(cx)))
    }
}

impl FullScreen {
    fn set_visiting(&mut self, visiting: bool, cx: &mut Context<Self>) {
        self.visiting = visiting;
        self.mouse_only = false;
        self.stepped_from = None;
        self.search.leave_page();
        self.menu = None;
        self.options = None;
        self.behind = None;
        self.pad.pointer.hide();
        // What did not let the game start may have been solved there.
        if let Some(card) = self.card().filter(|_| !visiting) {
            cx.emit(Event::ReadMetadata(card.identity.clone()));
        }
        cx.notify();
    }

    /// In a visit the keys belong to the page, except while the menu is over it.
    pub(super) fn settle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Only now: a dialog of the page takes the focus back when it is drawn.
        if let Some(before) = self.stepped_from.take() {
            self.mouse_only = window.focused(cx) == before;
            if !self.mouse_only {
                self.sound(Tone::Move, cx);
            } else if self.pad.in_use {
                self.show_pointer(window, cx);
            }
        }
        if self.visiting {
            self.settle_page_field(window, cx);
        }
        if self.search.typing && !self.visiting && self.menu.is_none() {
            let field = self.search.focus(cx);
            if !field.is_focused(window) {
                window.focus(&field);
            }
            return;
        }
        let here = self.focus.is_focused(window);
        if !self.visiting || self.menu.is_some() {
            if !here {
                self.behind = window.focused(cx);
                window.focus(&self.focus);
            }
        } else if here {
            window.focus(&self.behind.take().unwrap_or_else(|| self.page_focus.clone()));
        }
    }

    /// The bar at the top and the menu, over the page.
    pub(super) fn visit_layer(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let metrics = super::Metrics::new(window.viewport_size());
        let menu = self
            .menu_layer(px(titlebar::height(cx)), px(0.), &metrics, window, cx)
            .map(|menu| self.receives_keys(div().id("full-screen-menu-keys"), cx).child(menu));
        div()
            .absolute()
            .inset_0()
            .children(self.letters_layer(&metrics, cx))
            .children(menu.map(|menu| menu.absolute().inset_0()))
            .child(self.visit_bar(&metrics, cx))
            .child(self.mouse_watch(cx))
            .children(self.pointer_layer(&metrics, cx))
            .into_any_element()
    }
}
