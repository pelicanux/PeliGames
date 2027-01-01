//! Launcher preferences, diagnostics and preference reset.
use crate::{state::Shell, widgets::*};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};
mod appimage;
mod launcher_log;
#[derive(Default)]
pub struct State {
    pub channel: Option<bool>,
    pub(crate) reset_open: bool,
    pub(super) log: launcher_log::State,
    reset_material: dialog::Material,
    scroll: ScrollHandle,
    pub developer: bool,
    pub frames: std::collections::VecDeque<Instant>,
    pub last_meter: Option<Instant>,
    pub last_activity: Option<Instant>,
    pub meter: String,
}
impl State {
    /// Every visit starts at the top.
    pub(crate) fn enter(&mut self, experimental_updates: bool) {
        self.channel = Some(experimental_updates);
        self.scroll.set_offset(Point::default());
    }
    /// The AppImage options are the last ones of the page.
    pub(crate) fn show_appimage(&self) {
        self.scroll.scroll_to_bottom();
    }
}
// preferences.css + modernPreferences.css: 14px section spacing, 20px padding,
// 18px radius, flat modern-card background. Not the generic widgets::panel.
fn preference_section(cx: &App) -> Div {
    div()
        .mt(px(14.))
        .p(px(20.))
        .rounded(px(18.))
        .border_1()
        .border_color(palette(cx).line)
        .bg(palette(cx).card)
        .backdrop_blur(px(palette(cx).page_blur))
}
fn section(cx: &App, title: String, description: String) -> Div {
    preference_section(cx)
        .child(
            div()
                .mb(px(9.))
                .text_size(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .mb(px(10.))
                .text_size(px(13.))
                .line_height(px(20.15))
                .text_color(rgb(palette(cx).muted))
                .child(description),
        )
}
fn outline(cx: &App, id: &'static str, label: String, drawing: &str) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .focusable()
        .px(px(13.))
        .py(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .rounded(px(11.))
        .border_1()
        .border_color(palette(cx).line)
        .bg(palette(cx).card2)
        .text_size(px(12.))
        .text_color(rgb(palette(cx).text))
        .cursor_pointer()
        .hover(|d| {
            d.border_color(Hsla::from(rgb(palette(cx).accent)).opacity(0.6))
                .bg(Hsla::from(rgb(palette(cx).accent)).opacity(0.12))
        })
        .child(icons::icon(cx, drawing).size(px(16.)))
        .child(label)
}
impl Shell {
    fn mt(&self, key: &str) -> String {
        self.i18n.section("native-maintenance", key)
    }
    pub fn maintenance_screen(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = |key: &str| self.i18n.section("preferences", key);
        let tour = section(
            cx,
            self.i18n
                .section("ui-preference-pages", "welcome_to_peligames"),
            self.i18n.section(
                "ui-preference-pages",
                "revisit_the_launcher_s_features_and_shortcuts_whenever_you_like",
            ),
        )
        .child(
            div().flex().child(
                outline(
                    cx,
                    "maintenance-tour",
                    self.i18n.section("ui-preference-pages", "view_the_tour"),
                    "installation-info",
                )
                .on_click(cx.listener(|s, _, _, cx| s.open_welcome(cx))),
            ),
        );
        let diagnostics = section(cx, self.mt("diagnostics"), p("logsHint"))
            .child(
                div().flex().child(
                    outline(cx, "maintenance-logs", p("openLogs"), "logs")
                        .on_click(cx.listener(|s, _, _, cx| s.open_launcher_log(cx))),
                ),
            )
            .child(
                div()
                    .id("maintenance-developer")
                    .focusable()
                    .mt(px(14.))
                    .py(px(11.))
                    .border_t_1()
                    .border_color(palette(cx).line)
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(rgb(palette(cx).muted))
                    .cursor_pointer()
                    .child(if self.maintenance.developer {
                        "▾"
                    } else {
                        "▸"
                    })
                    .child(p("developerMode"))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.maintenance.developer = !s.maintenance.developer;
                        cx.notify();
                    })),
            )
            .when(self.maintenance.developer, |d| {
                d.child(
                    div()
                        .mb(px(10.))
                        .text_size(px(13.))
                        .line_height(px(20.15))
                        .text_color(rgb(palette(cx).muted))
                        .child(p("developerModeHint")),
                )
                .child(
                    toggle::row(
                        cx,
                        "maintenance-meter",
                        p("frameRateMeter"),
                        p("frameRateMeterHint"),
                        self.preferences.frame_rate_meter,
                    )
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.preferences.frame_rate_meter = !s.preferences.frame_rate_meter;
                        s.maintenance.frames.clear();
                        s.save_preferences(cx);
                    })),
                )
            });
        let updates = preference_section(cx)
            .child(
                div()
                    .mb(px(9.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(p("launcherUpdates")),
            )
            .child(
                toggle::row(
                    cx,
                    "maintenance-channel",
                    p("experimentalUpdates"),
                    p("experimentalUpdatesHint"),
                    self.maintenance.channel.unwrap_or(false),
                )
                .on_click(cx.listener(|s, _, _, cx| {
                    let next = !s.maintenance.channel.unwrap_or(false);
                    match s.services.set_experimental_updates(next) {
                        Ok(()) => {
                            s.maintenance.channel = Some(next);
                            s.launcher_updates
                                .update(cx, |updater, cx| updater.check(true, cx));
                        }
                        Err(e) => s.message = Some(e),
                    }
                    cx.notify();
                })),
            );
        let reset = section(
            cx,
            self.mt("launcher_reset"),
            self.mt("launcher_reset_hint"),
        )
        .child(div().flex().child(
            outline(cx, "maintenance-reset", self.mt("launcher_reset"), "repair").on_click(
                cx.listener(|s, _, _, cx| {
                    s.maintenance.reset_open = true;
                    cx.notify();
                }),
            ),
        ));
        div()
            .id("maintenance-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.maintenance.scroll)
            .px(px(24.))
            .pt(px(18.))
            .pb(px(32.))
            .font_family(crate::widgets::typography::BODY)
            .child(
                div()
                    .w_full()
                    .max_w(px(1040.))
                    .mx_auto()
                    .px(px(8.))
                    .pt(px(10.))
                    .pb(px(24.))
                    .child(
                        div()
                            .mb(px(20.))
                            .child(
                                div()
                                    .text_size(px(28.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(self.i18n.modern("settings")),
                            )
                            .child(
                                div()
                                    .mt(px(6.))
                                    .text_size(px(15.))
                                    .text_color(rgb(palette(cx).muted))
                                    .child(p("toolsHint")),
                            ),
                    )
                    .child(updates)
                    .child(diagnostics)
                    .child(reset)
                    .children(self.appimage_section(cx))
                    .child(tour),
            )
            .into_any_element()
    }
    pub fn maintenance_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.maintenance.log.open {
            return Some(self.launcher_log_layer(cx));
        }
        if !self.maintenance.reset_open {
            return None;
        }
        let p = palette(cx);
        let forms = |key| self.i18n.section("ui-maintenance-preferences", key);
        Some(
            div()
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x00000090))
                .backdrop_blur(dialog::backdrop_blur(cx))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|s, _, _, cx| {
                        s.maintenance.reset_open = false;
                        cx.notify();
                        cx.stop_propagation();
                    }),
                )
                .child(
                    div()
                        .id("maintenance-confirmation")
                        .debug_selector(|| "maintenance-confirmation".into())
                        .relative()
                        .w(px(610.))
                        .max_w(relative(0.94))
                        .rounded(px(22.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(p.line)
                        .flex()
                        .flex_col()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(self.maintenance.reset_material.layer(p))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.))
                                .px(px(20.))
                                .py(px(14.))
                                .border_b_1()
                                .border_color(p.line)
                                .child(dialog::title(
                                    self.mt("launcher_reset"),
                                    self.preferences.scale,
                                    p.accent,
                                ))
                                .child(
                                    dialog::form::close_button(cx, "reset-dismiss", false)
                                        .on_click(cx.listener(|s, _, _, cx| {
                                            s.maintenance.reset_open = false;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .p(px(20.))
                                .child(self.mt("launcher_reset_hint"))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .text_color(rgb(p.muted))
                                        .child(self.mt("launcher_reset_preserved")),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(8.))
                                .px(px(20.))
                                .py(px(12.))
                                .border_t_1()
                                .border_color(p.line)
                                .child(
                                    dialog::form::action(
                                        cx,
                                        "reset-cancel",
                                        "",
                                        forms("cancel"),
                                        false,
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        |s, _, _, cx| {
                                            s.maintenance.reset_open = false;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    dialog::form::action(
                                        cx,
                                        "reset-confirm",
                                        "repair",
                                        self.mt("launcher_reset_confirm"),
                                        true,
                                        false,
                                    )
                                    .on_click(
                                        cx.listener(|s, _, _, cx| {
                                            s.restore_launcher_preferences(cx)
                                        }),
                                    ),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    fn restore_launcher_preferences(&mut self, cx: &mut Context<Self>) {
        let current = &self.preferences;
        let next = peligames_desktop::preferences::Preferences {
            details_workspaces: current.details_workspaces.clone(),
            custom_folders: current.custom_folders.clone(),
            connections: current.connections.clone(),
            matrix: current.matrix.clone(),
            ..Default::default()
        };
        // Uses the regular atomic preferences write. This never stages the profile
        // directory or modifies package data, game records, credentials or caches.
        if let Err(error) = self.services.save_preferences(&next) {
            self.record_notice("error", None, error, cx);
            return;
        }
        self.preferences = next;
        self.maintenance.reset_open = false;
        self.refresh_preferences_ui(cx);
    }

    pub fn frame_meter(&mut self, window: &mut Window, cx: &App) -> Option<AnyElement> {
        if !self.preferences.frame_rate_meter {
            return None;
        }
        let now = Instant::now();
        let active_anim = self.sidebar_frame.moving
            || self
                .nav_motion
                .borrow()
                .moving(self.animation_epoch.elapsed().as_secs_f64())
            || self.scene.in_flight
            || self.scene.timer_scheduled
            || self.scene.pending.is_some()
            || (self.scene.active.is_some()
                && !self.scene.current_pose.is_near(self.scene.target_pose));
        let state = &mut self.maintenance;
        if active_anim {
            state.last_activity = Some(now);
        }
        if state
            .frames
            .back()
            .is_some_and(|prev| now.duration_since(*prev) > Duration::from_millis(85))
        {
            state.frames.clear();
        }
        state.frames.push_back(now);
        while state
            .frames
            .front()
            .is_some_and(|at| now.duration_since(*at) > Duration::from_millis(600))
        {
            state.frames.pop_front();
        }
        if state
            .last_meter
            .is_none_or(|at| now.duration_since(at) >= Duration::from_millis(200))
        {
            let elapsed = state
                .frames
                .front()
                .map(|at| now.duration_since(*at).as_secs_f64())
                .unwrap_or(0.);
            let worst = state
                .frames
                .iter()
                .zip(state.frames.iter().skip(1))
                .map(|(a, b)| b.duration_since(*a).as_secs_f64() * 1000.)
                .fold(0., f64::max);
            if elapsed > 0.01 && state.frames.len() >= 2 {
                state.meter = format!(
                    "{:.0} FPS · {:.0} ms",
                    (state.frames.len() - 1) as f64 / elapsed,
                    worst
                );
            } else if state.meter.is_empty() {
                state.meter = "60 FPS · 16 ms".into();
            }
            state.last_meter = Some(now);
        }
        if state
            .last_activity
            .is_none_or(|at| now.duration_since(at) < Duration::from_millis(1500))
        {
            if state.last_activity.is_none() {
                state.last_activity = Some(now);
            }
            window.request_animation_frame();
        }
        Some(
            div()
                .absolute()
                .top(px(8.))
                .right(px(8.))
                .px(px(6.))
                .py(px(4.))
                .rounded(px(4.))
                .bg(rgba(0x000000dd))
                .text_color(rgb(palette(cx).accent))
                .font_family("monospace")
                .text_size(px(12.))
                .child(state.meter.clone())
                .into_any_element(),
        )
    }
}
