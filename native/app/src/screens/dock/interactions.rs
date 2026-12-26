//! Dock pinning and drag-and-drop input.
use super::*;
use crate::navigation::NavDestination;

impl Shell {
    pub(super) fn can_drag_dock(&self) -> bool {
        self.can_customize_dock() && !self.preferences.dock.locked
    }

    pub(super) fn toggle_dock_lock(&mut self, cx: &mut Context<Self>) {
        if !self.can_customize_dock() {
            return;
        }
        self.preferences.dock.locked = !self.preferences.dock.locked;
        self.dock.moving = false;
        self.dock.reorder = None;
        self.hints.close();
        self.save_preferences(cx);
    }

    pub(crate) fn activate_dock_app(&mut self, target: NavDestination, cx: &mut Context<Self>) {
        self.close_dock_layer();
        self.activate_navigation(target, cx);
        cx.notify();
    }

    pub(crate) fn dock_app_actions(
        &self,
        item: Stateful<Div>,
        app: DockApp,
        icon: &'static str,
        from_launcher: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if !self.can_customize_dock() {
            return item;
        }
        let source = std::rc::Rc::new(std::cell::Cell::new(Bounds::default()));
        item.child(crate::widgets::hint::anchor(source.clone()))
            .when(from_launcher && self.can_drag_dock(), |d| {
                self.dock_reorder_handle(
                    d,
                    reorder::Handle::Launcher(app, icon),
                    self.dock_position() == Position::Bottom,
                    cx,
                )
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, _, window, cx| {
                    if s.can_customize_dock() {
                        s.dock.menu = Some(editor::Menu::App(app));
                        s.dock.menu_anchor =
                            Some(s.dock_context_anchor(source.get(), from_launcher, window));
                        s.hints.close();
                        cx.notify();
                    }
                    cx.stop_propagation();
                }),
            )
    }

    pub(super) fn update_dock(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Preferences),
    ) {
        if !self.can_customize_dock() {
            return;
        }
        change(&mut self.preferences.dock);
        self.preferences.dock.normalize();
        self.hints.close();
        self.save_preferences(cx);
    }
}
