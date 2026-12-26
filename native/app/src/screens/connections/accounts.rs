use super::*;
impl Shell {
    pub(super) fn connection_account(
        &self,
        service: Service,
        width: f32,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = &self.connections.cards[service.index()];
        let section = match service {
            Service::Discord => "ui-discord-connection",
            Service::Matrix => "ui-connections-preferences",
        };
        let name = match service {
            Service::Discord => "Discord",
            Service::Matrix => "Matrix",
        };
        let hint = match service {
            Service::Discord => "link_your_account_to_the_community",
            Service::Matrix => "chat_with_the_community_in_the_launcher",
        };
        let status = if c.connected {
            "connected"
        } else if c.pending {
            "waiting_for_sign_in"
        } else {
            "not_connected"
        };
        let heading = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .pb(px(16.))
            .border_b_1()
            .border_color(palette(cx).line)
            .child(
                div()
                    .size(px(36.))
                    .rounded(px(10.))
                    .bg(palette(cx).card2)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        icon(
                            cx,
                            if service == Service::Discord {
                                "connection-discord"
                            } else {
                                "connection-matrix"
                            },
                        )
                        .size(px(22.)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.))
                    .child(
                        div()
                            .mb(px(5.))
                            .text_size(px(15. * scale))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(copy(cx, self.connection_text(section, hint), 12. * scale)),
            )
            .child(
                div()
                    .px(px(7.))
                    .py(px(3.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(palette(cx).line)
                    .text_color(rgb(if c.connected {
                        0x84c8ac
                    } else {
                        palette(cx).muted
                    }))
                    .text_size(px(12. * scale))
                    .child(self.connection_text(section, status)),
            );
        let mut content = card(cx)
            .w(px(width))
            .debug_selector(move || format!("connection-card-{}", service.id()))
            .child(heading)
            .child(self.connection_storage(service, cx));
        let title = c.name.clone().unwrap_or_else(|| {
            self.connection_text(
                section,
                match service {
                    Service::Discord => "authorize_in_your_browser",
                    Service::Matrix => "sign_in_to_your_account",
                },
            )
        });
        {
            let detail = if service == Service::Discord {
                self.connection_text(section, "peligames_checks_the_roles_linked_to_your_account")
            } else {
                c.detail.clone().unwrap_or_else(|| {
                    self.connection_text(
                        section,
                        "open_the_chat_to_authorize_the_connection_in_your_browser",
                    )
                })
            };
            content = content.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .py(px(18.))
                    .child(
                        icon(
                            cx,
                            if c.connected {
                                "connection-check"
                            } else {
                                "connection-chainLinked"
                            },
                        )
                        .size(px(17.)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(15. * scale))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(div().mt(px(4.)).child(copy(cx, detail, 13. * scale))),
                    ),
            );
        }
        let mut actions = div().flex().flex_wrap().gap(px(8.)).mt(px(10.)).mb(px(14.));
        if !c.connected && !c.pending {
            let label = match service {
                Service::Discord => self.connection_text(section, "sign_in_with_discord"),
                Service::Matrix => self.connection_text(section, "connect_matrix"),
            };
            actions = actions.child(
                action(
                    cx,
                    format!("connection-login-{}", service.id()),
                    label,
                    match service {
                        Service::Discord => "connection-discord",
                        Service::Matrix => "connection-matrix",
                    },
                    true,
                    !c.busy && !c.pending,
                )
                .debug_selector(move || format!("connection-login-{}", service.id()))
                .on_click(cx.listener(move |s, _, _, cx| {
                    if !s.connections.cards[service.index()].busy
                        && !s.connections.cards[service.index()].pending
                    {
                        s.connection_operation(service, Action::Connect, cx);
                    }
                })),
            );
        }
        if c.connected && service != Service::Matrix
            || c.error.is_some() && service == Service::Discord
        {
            actions = actions.child(
                action(
                    cx,
                    format!("connection-refresh-{}", service.id()),
                    self.connection_text(
                        "ui-discord-connection",
                        if c.error.is_some() {
                            "retry"
                        } else {
                            "check_again"
                        },
                    ),
                    "connection-repair",
                    false,
                    !c.busy,
                )
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.connection_operation(service, Action::Refresh, cx)
                })),
            );
        }
        if c.connected && service == Service::Matrix {
            actions=actions.child(action(cx,"connection-open-matrix".into(),self.connection_text(section,"open_matrix_chat"),"connection-matrix",true,!c.busy).on_click(cx.listener(|s,_,_,cx|s.open_matrix_chat(cx))));
        }
        content = content.child(actions);
        if c.pending && service != Service::Matrix {
            content = content.child(copy(
                cx,
                self.connection_text(
                    "ui-discord-connection",
                    "waiting_for_browser_authorization_you_can_close_the_page_after_authorizing",
                ),
                13. * scale,
            ));
        }
        if c.connected || c.pending && service == Service::Discord {
            let enabled = !c.busy && !c.pending || service == Service::Discord && !c.busy;
            content=content.child(div().mt(px(18.)).pt(px(15.)).border_t_1().border_color(palette(cx).line).flex().flex_wrap().items_center().gap(px(12.))
    .child(div().flex_1().min_w(px(180.)).child(div().text_size(px(13.*scale)).font_weight(FontWeight::SEMIBOLD).child(self.connection_text(section,if service==Service::Discord && c.pending {"cancel_authorization"} else {"remove_connection"})))
     .child(copy(cx,self.connection_text(section,match service{Service::Discord=>"removes_the_connection_from_this_device_without_deleting_your_discord_account",Service::Matrix=>"deletes_credentials_from_this_device_your_account_is_preserved"}),12.*scale)))
    .child(action(cx,format!("connection-disconnect-{}",service.id()),self.connection_text(section,if service==Service::Discord && c.pending {"cancel"}else{"disconnect"}),"connection-chainBroken",false,enabled).text_color(rgb(0xe7a1a1))
     .on_click(cx.listener(move|s,_,_,cx|{if enabled{s.connection_operation(service,Action::Disconnect,cx);}}))));
        }
        if let Some(error) = &c.error {
            content = content.child(
                div()
                    .mt(px(12.))
                    .text_color(rgb(0xe7a1a1))
                    .text_size(px(13. * scale))
                    .child(error.clone()),
            );
        }
        content
    }
    fn connection_storage(&self, service: Service, cx: &mut Context<Self>) -> Div {
        let c = &self.connections.cards[service.index()];
        let enabled = !c.busy && !c.connected && !c.pending && !c.in_use;
        div().py(px(12.)).mb(px(12.)).border_b_1().border_color(palette(cx).line)
   .child(div().flex().flex_wrap().items_center().gap(px(6.))
    .child(copy(cx,self.connection_text("ui-connection-storage-choice","session"),12.))
    .children([false,true].map(|temporary|{
     action(cx,format!("connection-storage-{}-{}",service.id(),temporary),self.connection_text("ui-connection-storage-choice",if temporary{"temporary"}else{"save_in_keyring"}),"",false,enabled)
      .debug_selector(move||format!("connection-storage-{}-{}",service.id(),temporary))
      .bg(Hsla::from(rgb(palette(cx).accent)).opacity(if temporary==c.temporary{0.13}else{0.}))
      .border_color(Hsla::from(rgb(palette(cx).accent)).opacity(if temporary==c.temporary{0.5}else{0.15}))
      .on_click(cx.listener(move|s,_,_,cx|{if enabled{s.connection_operation(service,Action::Storage(temporary),cx);}}))
    })))
   .child(div().mt(px(8.)).child(copy(cx,self.connection_text("ui-connection-storage-choice",if c.temporary{"for_systems_without_an_active_keyring_keys_and_tokens_stay_only_in_this_process_s_memory"}else{"keeps_you_signed_in_between_launches_requires_an_available_unlocked_compatible_keyring_o"}),12.)))
   .when(c.in_use,|s|s.child(copy(cx,self.connection_text("ui-connection-storage-choice","disconnect_before_changing_modes_existing_keyring_credentials_are_not_migrated_into_temp"),12.)))
    }
}
