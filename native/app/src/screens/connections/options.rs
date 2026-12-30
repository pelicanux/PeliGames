use super::*;
impl Shell {
    pub(super) fn connection_details(
        &self,
        service: Service,
        width: f32,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        match service {
            Service::Discord => {
                let c = &self.connections.cards[Service::Discord.index()];
                let entitled = self.discord_entitled();
                card(cx).w(px(width))
    .child(div().text_size(px(15.*scale)).font_weight(FontWeight::SEMIBOLD).child(self.connection_text("ui-discord-connection","benefit_verification")))
    .child(copy(cx,self.connection_text("ui-discord-connection","a_youtube_membership_role_or_a_server_boost_may_unlock_launcher_benefits"),13.*scale))
    .child(self.connection_info("connection-heart",self.connection_text("ui-discord-connection",if entitled{"eligibility_confirmed"}else if c.connected{"no_confirmed_benefit"}else{"connect_to_check"}),self.connection_text("ui-discord-connection",match c.benefit.as_deref(){_ if c.connected && !c.in_server=>"join_the_community_server_to_check_your_benefits",Some("owner") if entitled=>"community_owner",Some("youtube") if entitled=>"youtube_member",Some("booster") if entitled=>"server_booster",_=>if c.connected{"if_your_roles_have_changed_use_check_again_after_synchronization"}else{"sign_in_with_the_account_holding_your_server_roles"}}),cx))
    .when(!entitled, |d| {
        let look = crate::screens::social::Look::of(scale, cx);
        d.child(div().flex().mt(px(10.)).child(self.member_join("connections", look, cx)))
    })
    .when(entitled, |d| d.child(crate::widgets::supporter_badge::supporter_badge(cx, self.i18n.section("ui-matrix-supporter-badge", "supporter_channel_member_or_discord_server_booster"), scale)))
    .when(c.expires.is_some(),|d|d.child(self.connection_info("connection-calendar",self.connection_text("ui-discord-connection","verification_valid_until"),peligames_desktop::connections::verification_date(c.expires.unwrap(),&self.preferences.language),cx)))
    .when(c.offline,|s|s.child(copy(cx,self.connection_text("ui-discord-connection","online_validation_unavailable_showing_the_last_saved_verification"),13.*scale)))
            }
            Service::Matrix => {
                let p = &self.preferences.connections;
                card(cx)
                    .w(px(width))
                    .child(
                        div()
                            .text_size(px(15. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.connection_text(
                                "ui-connections-preferences",
                                "activity_and_notifications",
                            )),
                    )
                    .child(copy(
                        cx,
                        self.connection_text(
                            "ui-connections-preferences",
                            "choose_what_contacts_see_and_how_you_receive_alerts",
                        ),
                        13. * scale,
                    ))
                    .child(
                        self.connection_switch(
                            "matrix-sharing",
                            self.connection_text(
                                "ui-connections-preferences",
                                "share_game_activity",
                            ),
                            self.connection_text(
                                "ui-connections-preferences",
                                "shows_your_running_game_when_the_server_supports_presence",
                            ),
                            p.matrix_sharing,
                            cx,
                        )
                        .on_click(
                            cx.listener(|s, _, _, cx| s.set_connection_preference("sharing", cx)),
                        ),
                    )
                    .child(
                        self.connection_switch(
                            "matrix-covers",
                            self.connection_text(
                                "ui-connections-preferences",
                                "show_covers_in_activities",
                            ),
                            self.connection_text(
                                "ui-connections-preferences",
                                "displays_a_small_cover_in_peligames_chat",
                            ),
                            p.matrix_covers,
                            cx,
                        )
                        .on_click(
                            cx.listener(|s, _, _, cx| s.set_connection_preference("covers", cx)),
                        ),
                    )
                    .child(
                        self.connection_switch(
                            "matrix-sound",
                            self.connection_text(
                                "ui-matrix-notification-sound-preferences",
                                "sound_for_mentions_and_replies",
                            ),
                            self.connection_text(
                                "ui-matrix-notification-sound-preferences",
                                "a_short_retro_beep_accompanies_matrix_alerts",
                            ),
                            p.sound_enabled,
                            cx,
                        )
                        .on_click(
                            cx.listener(|s, _, _, cx| s.set_connection_preference("sound", cx)),
                        ),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(copy(cx, format!("Volume · {}%", p.sound_volume), 12.))
                            .child(
                                div()
                                    .id("matrix-volume")
                                    .focusable()
                                    .flex_1()
                                    .min_w(px(50.))
                                    .h(px(24.))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .child(
                                        div()
                                            .h(px(5.))
                                            .w_full()
                                            .rounded_full()
                                            .bg(palette(cx).line)
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(relative(p.sound_volume as f32 / 100.))
                                                    .rounded_full()
                                                    .bg(rgb(palette(cx).accent)),
                                            ),
                                    )
                                    .relative()
                                    .child(
                                        div()
                                            .absolute()
                                            .left(relative(p.sound_volume as f32 / 100.))
                                            .top(px(5.))
                                            .ml(px(-7.))
                                            .size(px(14.))
                                            .rounded_full()
                                            .bg(rgb(palette(cx).text)),
                                    )
                                    .child(crate::widgets::hint::anchor(
                                        self.connections.volume_bounds.clone(),
                                    ))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|s, e: &MouseDownEvent, _, cx| {
                                            s.connections.volume_dragging =
                                                s.preferences.connections.sound_enabled;
                                            let b = s.connections.volume_bounds.get();
                                            let w = f32::from(b.size.width);
                                            if w > 0. && s.preferences.connections.sound_enabled {
                                                s.set_sound_volume(
                                                    ((f32::from(e.position.x - b.origin.x) / w)
                                                        .clamp(0., 1.)
                                                        * 100.)
                                                        .round()
                                                        as u8,
                                                    cx,
                                                );
                                            }
                                        }),
                                    )
                                    .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                                        if s.connections.volume_dragging
                                            && e.pressed_button == Some(MouseButton::Left)
                                        {
                                            let bounds = s.connections.volume_bounds.get();
                                            let width = f32::from(bounds.size.width);
                                            if width > 0. {
                                                s.set_sound_volume(
                                                    ((f32::from(e.position.x - bounds.origin.x)
                                                        / width)
                                                        .clamp(0., 1.)
                                                        * 100.)
                                                        .round()
                                                        as u8,
                                                    cx,
                                                );
                                            }
                                        } else {
                                            s.connections.volume_dragging = false;
                                        }
                                    }))
                                    .on_mouse_up(
                                        MouseButton::Left,
                                        cx.listener(|s, _, _, cx| {
                                            s.connections.volume_dragging = false;
                                            cx.notify();
                                        }),
                                    )
                                    .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                                        let v = s.preferences.connections.sound_volume;
                                        let next = match e.keystroke.key.as_str() {
                                            "left" | "down" => Some(v.saturating_sub(1)),
                                            "right" | "up" => Some(v.saturating_add(1)),
                                            "home" => Some(0),
                                            "end" => Some(100),
                                            _ => None,
                                        };
                                        if let Some(v) = next {
                                            s.set_sound_volume(v, cx);
                                            cx.stop_propagation();
                                        }
                                    })),
                            )
                            .child(
                                action(
                                    cx,
                                    "matrix-sound-test".into(),
                                    self.connection_text(
                                        "ui-matrix-notification-sound-preferences",
                                        "test_sound",
                                    ),
                                    "connection-sound",
                                    false,
                                    p.sound_enabled && p.sound_volume > 0,
                                )
                                .on_click(cx.listener(
                                    |s, _, _, cx| {
                                        if s.preferences.connections.sound_enabled
                                            && s.preferences.connections.sound_volume > 0
                                        {
                                            s.test_notification_sound(cx);
                                        }
                                    },
                                )),
                            ),
                    )
            }
        }
    }
    fn connection_info(&self, drawing: &str, title: String, hint: String, cx: &App) -> Div {
        div()
            .py(px(14.))
            .border_b_1()
            .border_color(palette(cx).line)
            .flex()
            .items_start()
            .gap(px(10.))
            .child(
                icon(cx, drawing)
                    .size(px(17.))
                    .text_color(rgb(palette(cx).muted)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(13. * self.preferences.scale))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .mt(px(5.))
                            .child(copy(cx, hint, 13. * self.preferences.scale)),
                    ),
            )
    }
    fn connection_switch(
        &self,
        id: &'static str,
        title: String,
        hint: String,
        enabled: bool,
        cx: &App,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .debug_selector(move || id.into())
            .py(px(13.))
            .border_b_1()
            .border_color(palette(cx).line)
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(13. * self.preferences.scale))
                            .child(title),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .child(copy(cx, hint, 12. * self.preferences.scale)),
                    ),
            )
            .child(
                div()
                    .w(px(40.))
                    .h(px(23.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(if enabled {
                        rgb(palette(cx).accent)
                    } else {
                        rgba(0xffffff1f)
                    })
                    .child(
                        div()
                            .size(px(17.))
                            .m(px(3.))
                            .ml(px(if enabled { 20. } else { 3. }))
                            .rounded_full()
                            .bg(rgb(0xffffff)),
                    ),
            )
    }
    pub(super) fn discord_presence_card(&self, cx: &mut Context<Self>) -> Div {
        let p = self.connections.presence.as_ref().map(|p| p.status());
        let enabled = p.as_ref().is_some_and(|p| p.preferences.enabled);
        card(cx).mt(px(16.)).child(div().text_size(px(15.*self.preferences.scale)).font_weight(FontWeight::SEMIBOLD).child("Discord Rich Presence"))
   .child(copy(cx,self.connection_text("ui-discord-presence-preferences","shows_a_peligames_activity_only_while_recording_the_screen_or_running_instant_replay_doe"),13.*self.preferences.scale))
   .child(self.connection_switch("discord-presence",self.connection_text("ui-discord-presence-preferences","show_recording_and_replay_on_discord"),self.connection_text("ui-discord-presence-preferences","the_activity_disappears_when_capture_ends_video_audio_and_file_paths_are_not_sent"),enabled,cx)
    .on_click(cx.listener(|s,_,_,cx|s.toggle_discord_presence(cx))))
   .child(div().mt(px(14.)).child(copy(cx,self.connection_text("ui-discord-presence-preferences",if enabled{"waiting_for_recording_or_replay_no_activity_published"}else{"activity_sharing_is_off"}),13.*self.preferences.scale)))
    }
}
