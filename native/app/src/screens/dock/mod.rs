//! Native dock and application launcher.
mod catalog;
mod editor;
pub(super) mod glass;
mod interactions;
mod launcher;
mod launcher_icon;
mod layout;
mod placement;
mod reorder;
mod settings;

use crate::{
    state::Shell,
    widgets::{input::TextInput, palette, scrollbar::ScrollbarState},
};
use gpui::{prelude::*, *};
use peligames_desktop::dock::{App as DockApp, Entry, Group, LauncherIcon, Position, Preferences};

// Leave room for the underline below the largest selected icon in the 64px dock.
pub(super) const BOTTOM_DOCK_ITEM_HEIGHT: f32 = 62.;
pub(super) const SIDE_ICON_INSET: f32 = 9.5;
pub(super) const SIDE_TEXT_GAP: f32 = 14.5;

#[derive(Default)]
pub(crate) struct Runtime {
    launcher: Option<Entity<TextInput>>,
    icon: launcher_icon::State,
    pub(crate) bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    moving: bool,
    pub(super) scrollbar: ScrollbarState,
    reorder: Option<reorder::Reorder>,
    launcher_hover: Option<DockApp>,
    button_hover: bool,
    button_started: Option<std::time::Instant>,
    menu: Option<editor::Menu>,
    menu_anchor: Option<editor::MenuAnchor>,
    launcher_bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    rename: Option<(usize, Entity<TextInput>)>,
}

impl Runtime {
    pub(crate) fn new() -> Self {
        Self {
            scrollbar: ScrollbarState::always_visible(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Context,
    Settings,
    Launcher,
}

impl Shell {
    pub(crate) fn dock_position(&self) -> Position {
        if self.can_customize_dock() {
            self.preferences.dock.position
        } else {
            Position::Left
        }
    }

    pub(crate) fn dock_hover_enabled(&self) -> bool {
        self.dock_position() != Position::Bottom
            && (!self.can_customize_dock() || self.preferences.dock.hover_expand)
    }

    pub(crate) fn dock_icon_scale(&self) -> f32 {
        if self.can_customize_dock() {
            f32::from(self.preferences.dock.icon_size) / 36.
        } else {
            1.
        }
    }

    pub(crate) fn dock_entries(&self) -> Vec<Entry> {
        if self.can_customize_dock() {
            self.preferences.dock.entries.clone()
        } else {
            Preferences::default().entries
        }
    }

    pub(crate) fn dock_text(&self, pt: &str, en: &str) -> String {
        if self.preferences.language == "en" {
            en.into()
        } else {
            pt.into()
        }
    }

    pub(crate) fn dock_group_name(&self, entry: &Entry) -> String {
        match entry {
            Entry::Group(Group::Play) => self.i18n.modern("play"),
            Entry::Group(Group::Community) => self.i18n.modern("community"),
            Entry::Group(Group::PeliGames) => self.i18n.modern("peligamesGroup"),
            Entry::Separator(name) => name.clone(),
            Entry::App(_) => String::new(),
        }
    }

    pub(crate) fn close_dock_layer(&mut self) {
        self.dock.launcher = None;
        self.dock.launcher_hover = None;
        self.close_dock_menu();
    }

    fn close_dock_menu(&mut self) {
        self.dock.menu = None;
        self.dock.menu_anchor = None;
        self.dock.rename = None;
    }

    pub(crate) fn dock_launcher_selected(&self) -> bool {
        self.dock.launcher.is_some() || self.dock.menu == Some(editor::Menu::Settings)
    }

    pub(crate) fn dock_edit_open(&self) -> bool {
        self.dock.launcher.is_some() || (self.dock.menu.is_some() && self.can_customize_dock())
    }

    pub(crate) fn dock_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.dock.menu.filter(|_| self.can_customize_dock());
        if let Some(menu) = menu {
            let popup = self.dock_menu(menu, cx);
            if self
                .dock
                .menu_anchor
                .is_some_and(|anchor| anchor.from_launcher)
                && let Some(query) = self.dock.launcher.as_ref()
            {
                return Some(
                    div()
                        .absolute()
                        .inset_0()
                        .child(self.dock_launcher(query, cx))
                        .child(popup)
                        .into_any_element(),
                );
            }
            return Some(popup);
        }
        self.dock
            .launcher
            .as_ref()
            .map(|query| self.dock_launcher(query, cx))
    }

    fn dock_panel(
        &self,
        title: String,
        body: Div,
        panel: Panel,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let position = self.dock_position();
        let gap = self.sidebar_frame.width + 10.;
        let anchor = self
            .hints
            .anchors
            .borrow()
            .get("dock-launcher")
            .map(|anchor| anchor.bounds.get())
            .unwrap_or_default();
        let (id, width) = match panel {
            Panel::Context => ("dock-context-panel", editor::CONTEXT_WIDTH),
            Panel::Settings => ("dock-settings-panel", 412.),
            Panel::Launcher => ("dock-launcher-panel", 388.),
        };
        let accent = Hsla::from(rgb(p.accent));
        let context_anchor = (panel == Panel::Context)
            .then_some(self.dock.menu_anchor)
            .flatten();
        let frame = glass::panel(
            div().id(id).relative().border_1(),
            p,
            self.preferences.interface.windows,
        )
        .occlude()
        .when(panel == Panel::Launcher, |d| {
            d.child(crate::widgets::hint::anchor(
                self.dock.launcher_bounds.clone(),
            ))
        })
        .on_mouse_down_out(cx.listener(move |s, event: &MouseDownEvent, _, cx| {
            if panel == Panel::Launcher && s.dock.menu.is_some() {
                return;
            }
            if panel == Panel::Context
                && s.dock
                    .menu_anchor
                    .is_some_and(|anchor| anchor.from_launcher)
                && s.dock.launcher_bounds.get().contains(&event.position)
            {
                s.close_dock_menu();
                cx.notify();
            } else if s.dock.menu.is_some() || !s.dock.bounds.get().contains(&event.position) {
                s.close_dock_layer();
                cx.notify();
            }
        }))
        .w(px(width))
        .p(px(match panel {
            Panel::Settings => 14.,
            Panel::Launcher => 16.,
            Panel::Context => 11.,
        }))
        .flex()
        .flex_col()
        .gap(px(if panel == Panel::Context { 8. } else { 10. }))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_shrink_0()
                .gap(px(9.))
                .when(panel == Panel::Settings, |header| {
                    header
                        .gap(px(9.))
                        .pb(px(9.))
                        .border_b_1()
                        .border_color(p.line)
                        .child(
                            div()
                                .size(px(34.))
                                .flex_shrink_0()
                                .rounded(px(10.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(glass::accent_fill(p, 0.21))
                                .border_1()
                                .border_color(glass::tile_border(p))
                                .child(
                                    crate::widgets::icons::icon(cx, "hub-settings")
                                        .size(px(23.))
                                        .text_color(accent),
                                ),
                        )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(match panel {
                            Panel::Settings => 19.,
                            Panel::Launcher => 20.,
                            Panel::Context => 16.,
                        }))
                        .child(title),
                )
                .child(
                    crate::widgets::dialog::form::close_button(cx, "dock-panel-close", false)
                        .focusable()
                        .tab_index(0)
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.close_dock_panel(panel, cx);
                        }))
                        .on_key_down(cx.listener(move |s, event: &KeyDownEvent, _, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                s.close_dock_panel(panel, cx);
                                cx.stop_propagation();
                            }
                        })),
                ),
        )
        .child(
            div()
                .id("dock-panel-body")
                .flex()
                .flex_col()
                .min_h_0()
                .when(panel == Panel::Settings, |d| {
                    d.px(px(2.)).pb(px(2.)).overflow_y_scroll()
                })
                .child(body),
        );
        let frame = if let Some(context) = context_anchor {
            anchored()
                .position(context.position)
                .anchor(context.corner)
                .snap_to_window_with_margin(px(8.))
                .child(frame)
                .into_any_element()
        } else {
            frame
                .absolute()
                .max_w(relative(0.72))
                .max_h(relative(0.77))
                .when(position == Position::Left, |d| {
                    d.left(px(gap)).top(anchor.top())
                })
                .when(position == Position::Right, |d| {
                    d.right(px(gap)).top(anchor.top())
                })
                .when(position == Position::Bottom, |d| {
                    d.left(anchor.left()).bottom(px(72.))
                })
                .into_any_element()
        };
        div().absolute().inset_0().child(frame).into_any_element()
    }

    fn close_dock_panel(&mut self, panel: Panel, cx: &mut Context<Self>) {
        if panel == Panel::Context {
            self.close_dock_menu();
        } else {
            self.close_dock_layer();
        }
        cx.notify();
    }

    pub(super) fn dock_shortcut_icon(
        &self,
        drawing: &str,
        selected: bool,
        horizontal: bool,
        hover_scale: f32,
        hover: f32,
        cx: &App,
    ) -> Div {
        let scale = self.dock_icon_scale() * hover_scale * if horizontal { 1. } else { 1.10 };
        let icon = if drawing == "dock-brand" {
            crate::widgets::icons::dock_brand_icon(
                cx,
                selected,
                scale * 1.20,
                hover,
                self.custom_dock_icon(),
            )
        } else {
            crate::widgets::icons::nav_icon(cx, drawing, selected, scale, hover, 0.)
        };
        icon.when(!horizontal, |icon| icon.top(px(-1.5)))
    }

    pub(crate) fn dock_menu_button(
        &self,
        horizontal: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = self.dock_launcher_selected();
        let hover = self.nav_motion.borrow_mut().sample_color(
            "dock-brand-icon",
            self.dock.button_hover,
            self.animation_epoch.elapsed().as_secs_f64(),
            self.preferences.reduce_motion,
            0.18,
        );
        let label = self.dock_text("Atalhos", "Shortcuts");
        let description = self.dock_text("Abrir atalhos fora da dock", "Open unpinned shortcuts");
        let anchor = self
            .hints
            .register("dock-launcher".into(), format!("{label}\n{description}"));
        let shell = cx.entity().downgrade();
        let (ink, underline) =
            self.dock_highlight("launcher", self.dock.button_hover, selected, cx);
        div()
            .id("dock-launcher")
            .when(self.can_drag_dock(), |button| {
                button.on_drag(placement::MoveDock, move |drag, _, _, cx| {
                    let _ = shell.update(cx, |s, cx| {
                        if s.can_drag_dock() {
                            s.dock.moving = true;
                            s.hints.close();
                            cx.notify();
                        }
                    });
                    cx.new(|_| *drag)
                })
            })
            .tab_index(0)
            .cursor_pointer()
            .relative()
            .flex()
            .items_center()
            .flex_shrink_0()
            .rounded(px(12.))
            .text_color(ink)
            .child(underline)
            .when(horizontal, |d| {
                d.w(px(46.)).h(px(BOTTOM_DOCK_ITEM_HEIGHT)).justify_center()
            })
            .when(!horizontal, |d| {
                d.w_full()
                    .gap(px(SIDE_TEXT_GAP))
                    .pl(px(SIDE_ICON_INSET))
                    .pr(px(12.))
                    .py(px(9.))
            })
            .child(crate::widgets::hint::anchor(anchor))
            .child(self.dock_shortcut_icon("dock-brand", selected, horizontal, 1., hover, cx))
            .when(!horizontal, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .opacity(self.sidebar_frame.labels)
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(19.))
                                .h(px(19.))
                                .font_weight(FontWeight::MEDIUM)
                                .truncate()
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .mt(px(1.))
                                .text_color(rgb(palette(cx).muted))
                                .child(crate::widgets::nav_subtitle::subtitle(
                                    description,
                                    self.dock.button_hover,
                                    false,
                                    self.sidebar_focus.clone(),
                                    self.dock.button_started.unwrap_or(self.animation_epoch),
                                    self.preferences.reduce_motion,
                                )),
                        ),
                )
            })
            .on_hover(cx.listener(|s, over, _, cx| {
                if *over {
                    if !s.dock.button_hover {
                        s.dock.button_started = Some(std::time::Instant::now());
                    }
                    s.dock.button_hover = true;
                    s.begin_hint("dock-launcher", false, cx);
                } else {
                    s.dock.button_hover = false;
                    s.hints.leave("dock-launcher");
                }
                cx.notify();
            }))
            .on_click(cx.listener(|s, _, window, cx| s.open_dock_launcher(window, cx)))
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    s.open_dock_launcher(window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|s, _, _, cx| {
                    s.open_dock_settings(cx);
                    cx.stop_propagation();
                }),
            )
    }
}
