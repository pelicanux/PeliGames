use super::{
    notice_motion::{self as motion, LeavingRow, Swipe},
    *,
};
use crate::screens::community::direct::TALK;

impl Shell {
    fn notice_title(&self, n: &Notice) -> String {
        let t = |k| self.i18n.section("ui-notification-center", k);
        match n.target.as_str() {
            "matrix" if n.action.as_deref() == Some(TALK) => n.source.clone().unwrap_or_default(),
            "matrix" => t("matrix_you_were_mentioned_in").replace(
                "{{n_source_peligames}}",
                n.source.as_deref().unwrap_or("PeliGames"),
            ),
            "nexus" => t("nexus_mods_action_failed"),
            "info" => n.source.clone().unwrap_or_else(|| "PeliGames".into()),
            "error" => format!(
                "{} — {}",
                n.source.as_deref().unwrap_or("PeliGames"),
                t("error")
            ),
            "launcher" => t("peligames_update_available"),
            "ge-proton" | "cachyos-proton" => t("update_available").replace(
                "{{n_target_ge_proton_proton_ge_latest}}",
                if n.target == "ge-proton" {
                    "Proton-GE Latest"
                } else {
                    "Proton-CachyOS Latest"
                },
            ),
            "rdna4" | "rdna3" => t("rx_backend_update_available").replace(
                "{{n_target_rdna4_9000_7000}}",
                if n.target == "rdna4" { "9000" } else { "7000" },
            ),
            _ => n.source.clone().unwrap_or_else(|| "PeliGames".into()),
        }
    }
    fn notice_message(&self, n: &Notice) -> String {
        n.message.clone().unwrap_or_else(|| {
            format!(
                "{} {}",
                self.i18n.section("ui-notification-center", "version"),
                n.version
            )
        })
    }
    /// The passing notice, for a screen that draws it instead of `notification_layer`. Nothing
    /// there holds it nor animates its way out.
    pub(crate) fn standing_notice(&mut self, cx: &mut Context<Self>) -> Option<StandingNotice> {
        if self.chrome_ui.notices_motion.toast_exit.take().is_some() {
            self.chrome_toast_timer(cx);
        }
        if self.chrome_ui.toast_hover || self.chrome_ui.toast_focus {
            self.chrome_ui.toast_focus = false;
            self.pause_chrome_toast(false, cx);
        }
        self.chrome_ui.toasts.first().map(|notice| StandingNotice {
            title: self.notice_title(notice),
            message: self.notice_message(notice),
            error: notice.target == "error",
        })
    }
    pub(super) fn notification_layer(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = Instant::now();
        let open = self.chrome_ui.popup == Some(Popup::Bell);
        let reduced = self.preferences.reduce_motion;
        let motion = &mut self.chrome_ui.notices_motion;
        if !open || reduced {
            motion.rows.clear();
        }
        if !open {
            motion.swipe = None;
        }
        motion.rows.retain(|row| row.fraction(now) < 1.);
        let (visible, moving) = motion.panel_frame(open, reduced, now);
        if moving || !motion.rows.is_empty() {
            w.request_animation_frame();
        }
        let panel = if visible > 0. || open {
            Some(self.chrome_notifications(w, cx, visible, open, now))
        } else {
            None
        };
        let toast = self.chrome_toast(w, cx);
        div()
            .absolute()
            .top(px(crate::screens::titlebar::height(cx)))
            .bottom_0()
            .left_0()
            .right_0()
            .overflow_hidden()
            .children(panel)
            .children(toast)
            .into_any_element()
    }

    fn chrome_notifications(
        &self,
        w: &Window,
        cx: &mut Context<Self>,
        visible: f32,
        open: bool,
        now: Instant,
    ) -> AnyElement {
        let colors = palette(cx);
        let t = |k| self.i18n.section("ui-notification-center", k);
        let width = 370_f32.min(f32::from(w.viewport_size().width) - 24.);
        let list_height = (f32::from(w.viewport_size().height) - 200.).clamp(100., 360.);
        let leaving = &self.chrome_ui.notices_motion.rows;
        let empty = self.chrome_ui.store.items.is_empty() && leaving.is_empty();
        let mut list = div()
            .id("notification-list")
            .max_h(px(list_height))
            .overflow_y_scroll()
            .overflow_x_hidden()
            .flex()
            .flex_col()
            .gap(px(9.));
        if empty {
            list = list.child(
                div()
                    .py(px(8.))
                    .text_size(px(13.6 * self.preferences.scale))
                    .text_color(rgb(colors.muted))
                    .child(t("no_notifications")),
            );
        }
        let cards = &self.chrome_ui.store.items;
        let mut rows: Vec<_> = cards
            .iter()
            .enumerate()
            .map(|(index, notice)| (index, notice, None))
            .collect();
        rows.extend(
            leaving
                .iter()
                .map(|row| (row.index, &row.notice, Some(row))),
        );
        rows.sort_by_key(|(index, _, leaving)| (*index, leaving.is_none()));
        for (_, notice, leaving) in rows {
            list = list.child(self.notice_row(notice, leaving, width, open, now, cx));
        }
        div()
            .id("notification-panel")
            .debug_selector(|| "notification-panel".into())
            .absolute()
            .top(px(58.
                - crate::screens::titlebar::HEIGHT
                - (1. - visible) * (list_height + 150.)))
            .right(px(12.))
            .w(px(width))
            .max_h(px(
                f32::from(w.viewport_size().height) - crate::screens::titlebar::height(cx) - 36.
            ))
            .when(open && visible > 0.98, |d| d.occlude())
            .opacity(visible)
            .p(px(16.))
            .rounded(px(16.))
            .shadow(vec![BoxShadow {
                color: rgba(0x00000044).into(),
                offset: point(px(0.), px(12.)),
                blur_radius: px(32.),
                spread_radius: px(0.),
            }])
            .border_1()
            .border_color(rgba(0x96a0b433))
            .bg(rgb(if colors.light { 0xf8f9fc } else { 0x171a22 }))
            .font_family(crate::widgets::typography::BODY)
            .text_color(rgb(colors.text))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(9.))
                    .text_size(px(16. * self.preferences.scale))
                    .font_weight(FontWeight::BOLD)
                    .child(icon(cx, "bell").size(px(17.)))
                    .child(t("notifications")),
            )
            .child(list)
            .child(
                div()
                    .pt(px(12.))
                    .mt(px(8.))
                    .border_t_1()
                    .border_color(Hsla::from(rgb(colors.accent)).opacity(0.15))
                    .flex()
                    .justify_end()
                    .child(
                        self.chrome_button("notification-clear", t("clear_notifications"), cx)
                            .text_size(px(12.48 * self.preferences.scale))
                            .h(px(32.))
                            .child(icon(cx, "library-trash").size(px(15.)))
                            .when(self.chrome_ui.store.items.is_empty() || !open, |d| {
                                d.opacity(0.45)
                            }),
                    ),
            )
            .on_mouse_down_out(cx.listener(|s, e: &MouseDownEvent, w, cx| {
                if s.chrome_ui.popup == Some(Popup::Bell)
                    && s.chrome_ui.notices_motion.swipe.is_none()
                    && !super::settings::anchor_contains(s, "notifications", e.position)
                {
                    s.close_chrome_popup(w, cx);
                }
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape" {
                    s.close_chrome_popup(w, cx);
                    cx.stop_propagation();
                }
            }))
            .into_any_element()
    }
    fn notice_row(
        &self,
        n: &Notice,
        leaving: Option<&LeavingRow>,
        width: f32,
        open: bool,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = palette(cx);
        let t = |k| self.i18n.section("ui-notification-center", k);
        let id = n.id.clone();
        let gesture = leaving.is_none() && open;
        let swipe_offset = self
            .chrome_ui
            .notices_motion
            .swipe
            .as_ref()
            .filter(|swipe| swipe.id == id)
            .map_or(0., |swipe| swipe.offset);
        let (offset, opacity) = leaving.map_or(
            (swipe_offset, 1. - (swipe_offset.abs() / width).min(0.6)),
            |row| {
                let t = row.fraction(now).powi(2);
                (
                    row.initial_x + (row.direction * width - row.initial_x) * t,
                    1. - t,
                )
            },
        );
        let mut row = if leaving.is_some() || !open {
            div()
                .id(SharedString::from(format!("leaving-notice:{id}")))
                .flex()
                .border_1()
        } else {
            self.chrome_button(&format!("notice:{id}"), String::new(), cx)
        };
        if gesture {
            row = row
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener({
                        let id = id.clone();
                        move |s, e: &MouseDownEvent, _, _| {
                            s.chrome_ui.notices_motion.swipe = Some(Swipe {
                                id: id.clone(),
                                start: f32::from(e.position.x),
                                offset: 0.,
                            });
                        }
                    }),
                )
                .on_mouse_move(cx.listener({
                    let id = id.clone();
                    move |s, e: &MouseMoveEvent, _, cx| {
                        if e.dragging()
                            && let Some(swipe) = s
                                .chrome_ui
                                .notices_motion
                                .swipe
                                .as_mut()
                                .filter(|swipe| swipe.id == id)
                        {
                            let distance = f32::from(e.position.x) - swipe.start;
                            swipe.offset = if distance.abs() > 12. { distance } else { 0. };
                            cx.notify();
                        }
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener({
                        let id = id.clone();
                        move |s, e: &MouseUpEvent, _, cx| {
                            s.release_notice_swipe(&id, f32::from(e.position.x), cx)
                        }
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(move |s, e: &MouseUpEvent, _, cx| {
                        s.release_notice_swipe(&id, f32::from(e.position.x), cx);
                    }),
                );
        }
        row.relative()
            .left(px(offset))
            .opacity(opacity)
            .w_full()
            .h_auto()
            .p(px(12.))
            .rounded(px(9.))
            .border_color(Hsla::from(rgb(colors.accent)).opacity(0.2))
            .bg(Hsla::from(rgb(colors.accent)).opacity(0.06))
            .items_start()
            .justify_start()
            .gap(px(10.))
            .child(
                icon(
                    cx,
                    if ["error", "info", "nexus"].contains(&n.target.as_str()) {
                        "info-title"
                    } else if n.target == "matrix" {
                        "matrix"
                    } else {
                        "update"
                    },
                )
                .size(px(20.))
                .text_color(rgb(colors.accent)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(13.6 * self.preferences.scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.notice_title(n)),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .text_size(px(12. * self.preferences.scale))
                            .text_color(rgb(colors.muted))
                            .child(self.notice_message(n)),
                    )
                    .when(
                        !["error", "info", "nexus"].contains(&n.target.as_str()),
                        |d| {
                            d.child(
                                div()
                                    .mt(px(6.))
                                    .text_size(px(12. * self.preferences.scale))
                                    .text_color(rgb(colors.accent))
                                    .child(format!(
                                        "{} →",
                                        t(if n.target == "matrix" {
                                            "open_chat"
                                        } else {
                                            "open_updater"
                                        })
                                    )),
                            )
                        },
                    ),
            )
            .into_any_element()
    }

    fn release_notice_swipe(&mut self, id: &str, x: f32, cx: &mut Context<Self>) {
        let motion = &mut self.chrome_ui.notices_motion;
        if motion.swipe.as_ref().is_none_or(|swipe| swipe.id != id) {
            return;
        }
        let Some(swipe) = motion.swipe.take() else {
            return;
        };
        let displacement = x - swipe.start;
        if displacement.abs() >= 74.
            && let Some(index) = self
                .chrome_ui
                .store
                .items
                .iter()
                .position(|notice| notice.id == id)
        {
            let notice = self.chrome_ui.store.items.remove(index);
            self.chrome_ui.toasts.retain(|toast| toast.id != id);
            if !self.preferences.reduce_motion {
                motion.rows.push(LeavingRow {
                    notice,
                    index,
                    start: Instant::now(),
                    initial_x: displacement,
                    direction: displacement.signum(),
                });
            }
            self.save_notices();
        }
        if displacement.abs() > 12. {
            cx.stop_propagation();
        }
        cx.notify();
    }

    pub(super) fn clear_chrome_notices(&mut self, cx: &mut Context<Self>) {
        let items = std::mem::take(&mut self.chrome_ui.store.items);
        if items.is_empty() {
            return;
        }
        if !self.preferences.reduce_motion {
            let now = Instant::now();
            self.chrome_ui
                .notices_motion
                .rows
                .extend(
                    items
                        .into_iter()
                        .enumerate()
                        .map(|(index, notice)| LeavingRow {
                            notice,
                            index,
                            start: now + Duration::from_millis(index.min(4) as u64 * 40),
                            initial_x: 0.,
                            direction: 1.,
                        }),
                );
        }
        self.chrome_ui.toasts.clear();
        self.chrome_ui.notices_motion.toast_exit = None;
        self.chrome_ui.toast_remaining = None;
        self.save_notices();
        cx.notify();
    }

    pub(super) fn open_notice(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.protons.read(cx).busy() || self.installation_busy {
            return;
        }
        let Some(n) = self.chrome_ui.store.items.iter_mut().find(|n| n.id == id) else {
            return;
        };
        n.unread = false;
        let n = n.clone();
        self.chrome_ui.popup = None;
        self.chrome_ui.toasts.retain(|t| t.id != n.id);
        self.save_notices();
        match n.action.as_deref() {
            Some("mangohud-install") => self.open_notice_addon("mangohud", cx),
            Some("frame-mako") => self.open_notice_addon("mako", cx),
            Some("frame-afmf") => self.open_notice_addon("afmf", cx),
            Some(TALK) => self.open_talk_of(&n.room_id.unwrap_or_default(), cx),
            Some("nexus-account") => self.open_notice_addon("nexus", cx),
            _ => match n.target.as_str() {
                "launcher" => self.open_update_dialog(w, cx),
                "ge-proton" | "cachyos-proton" => {
                    self.settings_page = SettingsPage::Protons;
                    self.navigate(Route::Settings, cx);
                }
                "rdna4" | "rdna3" => self.open_notice_addon("anr", cx),
                "matrix" => {
                    if let Some(room_id) = n.room_id.as_deref() {
                        self.community.select_room(room_id);
                    }
                    self.open_matrix_chat(cx);
                }
                _ => {}
            },
        }
        cx.notify();
    }
    fn open_notice_addon(&mut self, id: &str, cx: &mut Context<Self>) {
        self.navigate(Route::AddonHub, cx);
        if self.route == Route::AddonHub {
            self.hub.details.selected = Some(id.into());
            if self.hub.overview.as_ref().is_some_and(|overview| {
                overview.contributions.iter().any(|entry| {
                    entry.id == id
                        && entry.contribution.target
                            == peligames_addon_kit::manifest::Target::Settings
                        && entry.contribution.route == "preferences"
                })
            }) {
                self.hub.configure = Some(id.into());
            }
            cx.notify();
        }
    }

    pub(crate) fn mark_notice_room_read(&mut self, room: &str) {
        let matches_room =
            |notice: &Notice| notice.target == "matrix" && notice.room_id.as_deref() == Some(room);
        if self
            .chrome_ui
            .store
            .items
            .iter()
            .any(|notice| notice.unread && matches_room(notice))
        {
            self.chrome_ui.store.matrix_read(room, &[], true);
            self.save_notices();
        }
        self.chrome_ui.toasts.retain(|notice| !matches_room(notice));
    }

    pub(crate) fn chrome_toast_timer(&mut self, cx: &mut Context<Self>) {
        if self.chrome_ui.notices_motion.toast_exit.is_some() {
            return;
        }
        let Some(notice) = self.chrome_ui.toasts.first() else {
            self.chrome_ui.toast_remaining = None;
            return;
        };
        let id = notice.id.clone();
        if self
            .chrome_ui
            .toast_remaining
            .as_ref()
            .is_none_or(|t| t.0 != id)
        {
            self.chrome_ui.toast_remaining = Some((id.clone(), Duration::from_secs(3), None, 0));
        }
        if self.chrome_ui.toast_hover || self.chrome_ui.toast_focus {
            return;
        }
        let (_, remaining, started, generation) = self.chrome_ui.toast_remaining.as_mut().unwrap();
        if started.is_some() {
            return;
        }
        *started = Some(Instant::now());
        let remaining = *remaining;
        let token = *generation;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(remaining).await;
            let _ = this.update(cx, |s, cx| {
                if s.chrome_ui
                    .toast_remaining
                    .as_ref()
                    .is_some_and(|t| t.0 == id && t.3 == token && t.2.is_some())
                    && !s.chrome_ui.toast_hover
                    && !s.chrome_ui.toast_focus
                {
                    let queue = &mut s.chrome_ui.toasts;
                    if queue.first().is_some_and(|notice| notice.id == id) {
                        let notice = queue.remove(0);
                        if !s.preferences.reduce_motion {
                            s.chrome_ui.notices_motion.toast_exit = Some((notice, Instant::now()));
                        }
                    }
                    s.chrome_ui.toast_remaining = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn pause_chrome_toast(&mut self, paused: bool, cx: &mut Context<Self>) {
        self.chrome_ui.toast_hover = paused;
        self.refresh_toast_pause(cx);
    }
    fn refresh_toast_pause(&mut self, cx: &mut Context<Self>) {
        if self.chrome_ui.toast_hover || self.chrome_ui.toast_focus {
            if let Some((_, remaining, started, generation)) = &mut self.chrome_ui.toast_remaining {
                if let Some(at) = started.take() {
                    *remaining = remaining.saturating_sub(at.elapsed());
                }
                *generation += 1;
            }
        }
        cx.notify();
    }
    pub(super) fn chrome_toast(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let now = Instant::now();
        let reduced = self.preferences.reduce_motion;
        let mut exit = false;
        let mut visual = None;
        if let Some((notice, start)) = self.chrome_ui.notices_motion.toast_exit.as_ref() {
            let t = motion::progress(*start, now, motion::TOAST_TIME);
            if reduced || t >= 1. {
                self.chrome_ui.notices_motion.toast_exit = None;
                self.chrome_toast_timer(cx);
            } else {
                visual = Some((notice.clone(), 1. - t * t));
                exit = true;
                w.request_animation_frame();
            }
        }
        let (notice, visible) = if let Some(visual) = visual {
            visual
        } else {
            let Some(notice) = self.chrome_ui.toasts.first().cloned() else {
                self.chrome_ui.notices_motion.toast_enter = None;
                return None;
            };
            let entry = &mut self.chrome_ui.notices_motion.toast_enter;
            if entry.as_ref().is_none_or(|(id, _)| id != &notice.id) {
                *entry = Some((notice.id.clone(), now));
            }
            let t = entry.as_ref().map_or(1., |(_, start)| {
                motion::progress(*start, now, motion::TOAST_TIME)
            });
            if !reduced && t < 1. {
                w.request_animation_frame();
            }
            (notice, if reduced { 1. } else { motion::ease_out(t) })
        };
        let handle = self.chrome_focus("notification-toast", cx);
        if !self.chrome_ui.toast_subscribed {
            self.chrome_ui.toast_subscribed = true;
            self._subscriptions
                .push(cx.on_focus(&handle, w, |s, _, cx| {
                    s.chrome_ui.toast_focus = true;
                    s.refresh_toast_pause(cx);
                }));
            self._subscriptions.push(cx.on_blur(&handle, w, |s, _, cx| {
                s.chrome_ui.toast_focus = false;
                s.refresh_toast_pause(cx);
            }));
        }
        let colors = palette(cx);
        let width = 420_f32.min(f32::from(w.viewport_size().width) - 24.);
        let mouse_id = notice.id.clone();
        let key_id = notice.id.clone();
        Some(
            div()
                .id("notification-toast")
                .debug_selector(|| "notification-toast".into())
                .absolute()
                .top(px(58. - crate::screens::titlebar::HEIGHT))
                .right(px(12. - (1. - visible) * (width + 20.)))
                .w(px(width))
                .opacity(visible)
                .when(!exit, |d| d.occlude())
                .p(px(16.))
                .rounded(px(12.))
                .shadow(vec![BoxShadow {
                    color: rgba(0x00000044).into(),
                    offset: point(px(0.), px(8.)),
                    blur_radius: px(24.),
                    spread_radius: px(0.),
                }])
                .border_1()
                .border_color(Hsla::from(rgb(colors.accent)).opacity(0.5))
                .bg(rgb(colors.surface))
                .flex()
                .items_center()
                .gap(px(12.))
                .font_family(crate::widgets::typography::BODY)
                .text_color(rgb(colors.text))
                .when(!exit, |d| {
                    d.cursor_pointer().track_focus(&handle).tab_index(0)
                })
                .child(
                    icon(cx, "bell")
                        .size(px(20.))
                        .text_color(rgb(colors.accent)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(15. * self.preferences.scale))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.notice_title(&notice)),
                        )
                        .child(
                            div()
                                .mt(px(7.))
                                .text_size(px(14. * self.preferences.scale))
                                .child(self.notice_message(&notice)),
                        ),
                )
                .when(!exit, |d| {
                    d.on_hover(cx.listener(|s, over, _, cx| s.pause_chrome_toast(*over, cx)))
                        .on_click(cx.listener(move |s, _, w, cx| s.open_notice(&mouse_id, w, cx)))
                        .on_key_down(cx.listener(move |s, e: &KeyDownEvent, w, cx| {
                            if ["enter", "space"].contains(&e.keystroke.key.as_str()) {
                                s.open_notice(&key_id, w, cx);
                                cx.stop_propagation();
                            }
                        }))
                })
                .into_any_element(),
        )
    }
}
