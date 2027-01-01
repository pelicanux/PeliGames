pub(crate) mod addon_panel;
pub(crate) mod appimage;
pub(crate) mod battle_net;
pub(crate) mod game_suggestions;
pub(crate) mod chrome;
pub mod community;
pub(crate) mod connections;
pub(crate) mod covers;
pub(crate) mod details;
pub(crate) mod disks;
pub(crate) mod dock;
pub(crate) mod full_screen;
pub(crate) mod social;
pub(crate) mod hub;
pub(crate) mod installation;
pub(crate) mod installation_artwork;
mod installation_backend;
pub(crate) mod installation_folder;
pub(crate) mod installation_guard;
pub(crate) mod interface;
pub(crate) mod launcher_wizard;
pub(crate) mod library;
pub(crate) mod library_toolbar;
pub(crate) mod maintenance;
pub(crate) mod protons;
mod report_dialog;
mod settings;
mod sidebar;
pub(crate) mod titlebar;
pub(crate) mod trophies;
pub(crate) mod welcome;
pub(crate) mod window_frame;
use crate::{navigation::*, state::Shell, widgets::*};
use gpui::{prelude::*, *};
/// Corners of the window.
const CORNERS: f32 = 16.;
impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.advance_cover_flight(window);
        self.advance_launch_effects(window);
        self.sync_chrome_feedback(cx);
        let reaction = self.neon_wave_reaction();
        let playing = self.library_execution.is_any_running();
        self.theme_effects
            .update(cx, |effects, cx| effects.sync(reaction, playing, window, cx));
        self.refresh_discord_benefits_on_focus(window.is_window_active(), cx);
        self.release_pictures(window, cx);
        if let Some(full_screen) = self.full_screen_root(window, cx) {
            return full_screen;
        }
        // The full-screen mode shows this screen without the title bar and the sidebar.
        let visiting = self.visiting(cx);
        titlebar::set_height(self.top_bar_height(visiting, window), cx);
        if !window.is_window_active() {
            self.cover_hold = None;
            self.suppress_hold_click = None;
            self.hints.close();
            self.sidebar_hover = false;
            self.keyboard_navigation = false;
            self.nav_hover = None;
            if !window.is_window_hovered() {
                self.chrome_hover = None;
            }
            self.toggle_hover = false;
        }
        if cx.has_active_drag() {
            self.tick_dock_reorder(window);
        } else {
            self.cancel_dock_reorder(cx);
        }
        use peligames_desktop::dock::Position;
        let dock_position = self.dock_position();
        let mode = peligames_desktop::sidebar::Mode::for_width(
            f32::from(window.bounds().size.width),
            self.preferences.sidebar_collapsed,
        );
        let dock_peek = if self.dock_edit_open()
            || self.dock_reorder_active()
            || self.dock.scrollbar.is_dragging()
        {
            self.sidebar_frame.peek
        } else {
            self.sidebar_hover
                || (self.keyboard_navigation && self.sidebar_focus.contains_focused(window, cx))
        };
        self.sidebar_frame = self.sidebar_motion.update(
            self.animation_epoch.elapsed().as_secs_f64(),
            mode,
            self.dock_hover_enabled() && dock_peek,
            self.preferences.reduce_motion,
        );
        if self.sidebar_frame.moving {
            window.request_animation_frame();
        }
        let sidebar = (!visiting).then(|| self.sidebar(mode, cx));
        let (side_dock, bottom_dock) = if visiting || dock_position == Position::Bottom {
            self.sidebar_frame.slot = 0.;
            (None, sidebar)
        } else {
            (sidebar, None)
        };
        let dock_layer = self.dock_layer(cx);
        if self
            .nav_motion
            .borrow()
            .moving(self.animation_epoch.elapsed().as_secs_f64())
        {
            window.request_animation_frame();
        }
        self.focus_installation_form(window, cx);
        self.focus_battle_net_choice(window, cx);
        if self.discord_panel_open && !self.discord_panel_focus.contains_focused(window, cx) {
            self.discord_panel_focus.focus(window);
        }
        let handles = window_frame::resize_handles(window);
        let effects = self.theme_effects.read(cx);
        // The community terminal has scanlines of its own; two patterns would interfere.
        let screen = effects.screen(self.route != Route::Community);
        let reveal = effects.reveal_layer(window, cx);
        let meter = self.frame_meter(window, cx);
        let corners = if visiting { 0. } else { CORNERS };
        let backdrop = self.backdrop(corners, cx);
        let background = match self.route {
            Route::Game(_) => self
                .details_runtime
                .background_route
                .unwrap_or(Route::Library),
            route => route,
        };
        div()
            .id("native-shell")
            .font_family(crate::widgets::typography::BODY)
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                let leaves_visit = s.visit_key(event, window, cx);
                s.trophies_key(&event.keystroke.key, cx);
                if s.route == Route::Library
                    && event.keystroke.key == "k"
                    && (event.keystroke.modifiers.control || event.keystroke.modifiers.platform)
                {
                    s.focus_library_search(window, cx);
                    cx.stop_propagation();
                }
                if event.keystroke.key == "escape" {
                    if s.maintenance.reset_open || s.maintenance.log.open {
                        s.maintenance.reset_open = false;
                        s.close_launcher_log(cx);
                        cx.stop_propagation();
                        return;
                    }
                    if s.cancel_dock_reorder(cx) {
                        cx.stop_active_drag(window);
                        cx.stop_propagation();
                        return;
                    }
                    if s.dock_edit_open() {
                        s.close_dock_layer();
                        cx.notify();
                        cx.stop_propagation();
                        return;
                    }
                    if s.community.sharing.call_fullscreen {
                        s.community.sharing.call_fullscreen = false;
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    if s.route == Route::Community {
                        if s.community.settings.settings_modal.is_some() {
                            s.close_matrix_settings(cx);
                            cx.stop_propagation();
                            return;
                        }
                        if s.community.channels.channel_settings_modal.is_some() {
                            s.community.channels.channel_settings_modal = None;
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                        if s.community.close_active_popover_on_escape() {
                            cx.stop_propagation();
                            cx.notify();
                            return;
                        }
                    }
                    if s.cancel_launch_teleport(cx) {
                        cx.stop_propagation();
                        return;
                    }
                    if s.social.update(cx, |social, cx| social.step_back(cx)) {
                        cx.stop_propagation();
                        return;
                    }
                    if s.close_discord_panel_on_escape(cx) {
                        cx.stop_propagation();
                        return;
                    }
                    if s.close_game_details_popup_on_escape(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    if s.close_game_uninstall_on_escape(window, cx) {
                        cx.stop_propagation();
                        return;
                    }
                    s.close_library_context(window, cx);
                    if !s.library_mutation_busy() {
                        s.close_library_remove(cx);
                    }
                    let leaves_form = s.route == Route::Install
                        && !leaves_visit
                        && !s.choosing_battle_net(cx)
                        && !s.installation_proton_open
                        && s.launcher_wizard.is_none()
                        && s.drop_import.is_none()
                        && s.library_popup.is_none()
                        && s.interface_runtime.menu.is_none();
                    s.interface_runtime.menu = None;
                    s.close_battle_net_choice(cx);
                    s.drop_import = None;
                    s.close_launcher_wizard(cx);
                    s.installation_proton_open = false;
                    s.library_popup = None;
                    if s.route == Route::Library && s.query.focus_handle(cx).is_focused(window) {
                        s.query.update(cx, |input, cx| input.clear(cx));
                    }
                    s.hints.dismiss();
                    if leaves_visit {
                        s.step_back_in_visit(window, cx);
                    } else if leaves_form {
                        s.navigate(Route::Library, cx);
                    }
                    cx.notify();
                }
                if event.keystroke.key == "tab" {
                    s.hints.close();
                    s.keyboard_navigation = true;
                    if event.keystroke.modifiers.shift {
                        window.focus_prev();
                    } else {
                        window.focus_next();
                    }
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, window, cx| {
                if s.preferences.frame_rate_meter {
                    s.maintenance.last_activity = Some(std::time::Instant::now());
                }
                if let Some(drag) = s.community.sharing.dock_drag.clone() {
                    let vp = window.viewport_size();
                    let dx = f32::from(e.position.x) - drag.start_mouse_x;
                    let dy = f32::from(e.position.y) - drag.start_mouse_y;
                    let max_r = (f32::from(vp.width) - 332.0).max(12.0);
                    let max_b = (f32::from(vp.height) - 240.0).max(12.0);
                    s.preferences.matrix.dock_right = (drag.start_right - dx).clamp(12.0, max_r);
                    s.preferences.matrix.dock_bottom = (drag.start_bottom - dy).clamp(12.0, max_b);
                    cx.notify();
                }
                if s.library_runtime.scrollbar.is_dragging() {
                    s.drag_library_scrollbar(f32::from(e.position.y), cx);
                }
                if s.dock.scrollbar.is_dragging() {
                    s.dock.scrollbar.drag_to(f32::from(e.position.y));
                    cx.notify();
                }
                s.drag_winetricks_scrollbar(f32::from(e.position.y), cx);
                if s.details_runtime.active_scrollbar {
                    s.details_runtime.scrollbar.drag_to(f32::from(e.position.y));
                    cx.notify();
                }
                if s.disks.editor_active_scrollbar {
                    s.disks.editor_scrollbar.drag_to(f32::from(e.position.y));
                    cx.notify();
                }
                s.drag_interface(e.position, cx);
                s.maybe_cancel_hold_on_move(e.position, cx);
            }))
            .capture_any_mouse_down(cx.listener(|s, e: &MouseDownEvent, _, _| {
                if e.button == MouseButton::Left {
                    s.suppress_hold_click = None;
                }
            }))
            .capture_any_mouse_up(cx.listener(|s, e: &MouseUpEvent, _, cx| {
                if e.button == MouseButton::Left {
                    if s.dock.scrollbar.end_thumb_drag() {
                        cx.notify();
                    }
                    s.release_winetricks_scrollbar(cx);
                    s.cancel_cover_hold(cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    s.cancel_cover_hold(cx);
                    s.suppress_hold_click = None;
                    s.library_runtime.scrollbar.end_thumb_drag();
                    if s.details_runtime.active_scrollbar {
                        s.details_runtime.active_scrollbar = false;
                        s.details_runtime.scrollbar.end_thumb_drag();
                        cx.notify();
                    }
                    if s.disks.editor_active_scrollbar {
                        s.disks.editor_active_scrollbar = false;
                        s.disks.editor_scrollbar.end_thumb_drag();
                        cx.notify();
                    }
                    if s.community.sharing.dock_drag.take().is_some() {
                        let _ = s.services.save_preferences(&s.preferences);
                        cx.notify();
                    }
                    s.finish_interface_drag(cx)
                }),
            )
            .on_scroll_wheel(cx.listener(|s, _, _, cx| {
                s.cancel_cover_hold(cx);
                if s.preferences.frame_rate_meter {
                    s.maintenance.last_activity = Some(std::time::Instant::now());
                }
                s.hints.close();
                s.details_runtime.dismiss_dropdown();
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, _, _, cx| {
                    if s.preferences.frame_rate_meter {
                        s.maintenance.last_activity = Some(std::time::Instant::now());
                    }
                    s.hints.dismiss();
                    s.keyboard_navigation = false;
                    cx.notify();
                }),
            )
            .on_drop::<ExternalPaths>(cx.listener(|s, paths: &ExternalPaths, window, cx| {
                s.handle_external_drop(paths, window, cx);
            }))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(palette(cx).background))
            .rounded(px(corners))
            .clip_corners()
            .when(!visiting, |d| {
                d.border_1().border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.25))
            })
            .when(visiting, |d| self.frame_visit(d, cx))
            .child(backdrop)
            .text_color(rgb(palette(cx).text))
            .font_family(crate::widgets::typography::BODY)
            .font_weight(FontWeight::NORMAL)
            .text_size(px(13.))
            .children((!visiting).then(|| self.titlebar(window, cx)))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .when(dock_position == Position::Left, |d| {
                        d.child(div().w(px(self.sidebar_frame.slot)).flex_shrink_0())
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(match background {
                                Route::Library => self.library_screen(window, cx),
                                Route::Install => self.library_screen(window, cx),
                                Route::AddonHub => self.hub_screen(window, cx),
                                Route::Community => self.community_screen(window, cx),
                                Route::Settings => self.settings_screen(window, cx),
                                Route::Trophies => self.trophies_screen(window, cx),
                                Route::Game(_) => self.library_screen(window, cx),
                                Route::Discord | Route::Donate | Route::Membership => {
                                    unreachable!("sidebar actions do not change page")
                                }
                            }),
                    )
                    .when(dock_position == Position::Right, |d| {
                        d.child(div().w(px(self.sidebar_frame.slot)).flex_shrink_0())
                    })
                    .children(side_dock.map(|dock| {
                        div()
                            .absolute()
                            .top_0()
                            .h_full()
                            .when(dock_position == Position::Left, |d| d.left_0())
                            .when(dock_position == Position::Right, |d| d.right_0())
                            .child(dock)
                    })),
            )
            .children(bottom_dock)
            .children(dock_layer)
            .children(self.dock_placement_zones(cx))
            .children(self.library_toolbar_popup(window, cx))
            .children(self.game_details_layer(window, cx))
            .children(self.cover_flight_layer(window, cx))
            .children(self.game_details_popup_layer(window, cx))
            .children(self.executable_choice_layer(window, cx))
            .children(self.winetricks_layer(cx))
            .children(self.feature_report_layer(window, cx))
            .children(self.hub_report_layer(cx))
            .children(self.hub_guide_layer(window, cx))
            .children(self.library_context_layer(window, cx))
            .children(self.library_remove_layer(window, cx))
            .children(self.library_uninstall_layer(window, cx))
            .children(self.game_copy_layer(window, cx))
            .children(self.library_recovery_layer(cx))
            .children(self.launch_report_layer(cx))
            .children(handles)
            .children(self.hint_layer())
            .children(self.maintenance_layer(cx))
            .children(meter)
            .children(self.battle_net_layer(cx))
            .children(self.launcher_wizard_layer(window, cx))
            .children(self.drop_import_layer(window, cx))
            .children(self.proton_confirmation_layer(window, cx))
            .children(self.installation_discard_layer(window, cx))
            .children(self.installation_executable_choice_layer(window, cx))
            .children(self.disks_editor_layer(window, cx))
            .children(self.disks_confirm_layer(window, cx))
            .children(self.disks_result_layer(window, cx))
            .children((!visiting).then(|| self.social.clone()))
            .children(self.discord_panel_layer(window, cx))
            .children(self.matrix_stream_dock_layer(cx))
            .children(self.launch_teleport_layer(library::launch_message::Stage::window(self.preferences.scale), window, cx))
            .children(self.appimage_layer(window, cx))
            .children(self.welcome_layer(window, cx))
            .children(visiting.then(|| self.full_screen.clone()))
            .child(self.chrome_layer(window, cx))
            .children(self.trophy_notice(self.trophy_stage(visiting), window, cx))
            .children(screen)
            .children(reveal)
            .into_any_element()
    }
}
impl Shell {
    /// What is behind every screen: the background of the theme or the picture of the person.
    fn backdrop(&self, radius: f32, cx: &App) -> AnyElement {
        if let Some(picture) = self.window_picture(radius, cx) {
            return picture;
        }
        match self.theme_effects.read(cx).background(radius, cx) {
            Some(animated) => animated.into_any_element(),
            None => background::rounded_layer(self.workspace_background.clone(), radius)
                .into_any_element(),
        }
    }
}
