use super::*;
impl Shell {
    pub fn proton_confirmation_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let confirmation = self.protons.confirmation.clone()?;
        let busy = self.protons.removing;
        if !self
            .protons
            .focus
            .iter()
            .any(|h| h.contains_focused(window, cx))
        {
            self.protons.focus[0].focus(window);
        }
        let (title, message, cancel, confirm) = match &confirmation {
            Confirmation::Steam => (
                self.i18n.section("preferences", "steamConfirmTitle"),
                self.i18n.section("preferences", "steamConfirmMessage"),
                self.i18n.section("preferences", "steamConfirmCancel"),
                self.i18n.section("preferences", "steamConfirmEnable"),
            ),
            Confirmation::Remove { family, version } => (
                self.i18n.section("runners", "uninstall"),
                self.i18n
                    .section("runners", "uninstallConfirm")
                    .replace("{name}", proton_display_name(*family))
                    .replace("{version}", version),
                self.i18n.section("confirm", "cancel"),
                self.i18n.section("runners", "uninstall"),
            ),
        };
        let scale = self.preferences.scale;
        let danger = matches!(confirmation, Confirmation::Remove { .. });
        let accent = if danger { 0xef4444 } else { palette(cx).accent };
        let cancel_button = button(cx, "proton-confirm-cancel", cancel)
            .track_focus(&self.protons.focus[0])
            .focusable()
            .h(px(38.))
            .px(px(14.))
            .rounded(px(12.))
            .on_click(cx.listener(|s, _, window, cx| s.cancel_proton_confirmation(window, cx)))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, window, cx| {
                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    s.cancel_proton_confirmation(window, cx);
                    cx.stop_propagation();
                }
            }));
        let confirm_button = button(cx, "proton-confirm-accept", confirm)
            .debug_selector(|| "proton-confirm-accept".into())
            .track_focus(&self.protons.focus[1])
            .focusable()
            .h(px(38.))
            .px(px(14.))
            .rounded(px(12.))
            .bg(Hsla::from(rgb(accent)).opacity(0.18))
            .border_color(Hsla::from(rgb(accent)).opacity(0.4))
            .when(busy, |s| s.opacity(0.5))
            .on_click(cx.listener(|s, _, _, cx| s.accept_proton_confirmation(cx)))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    s.accept_proton_confirmation(cx);
                    cx.stop_propagation();
                }
            }));
        let header = div()
            .relative()
            .debug_selector(|| "proton-confirmation-header".into())
            .min_h(px(68.))
            .pt(px(20.))
            .pb(px(16.))
            .pl(px(24.))
            .pr(px(68.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                icon(cx, "runner-warning")
                    .size(px(21.))
                    .flex_shrink_0()
                    .text_color(rgb(accent)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(18. * scale))
                    .line_height(px(24. * scale))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .id("proton-confirm-close")
                    .absolute()
                    .top(px(18.))
                    .right(px(18.))
                    .size(px(28.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(palette(cx).card2))
                    .child(icon(cx, "close").size(px(15.)))
                    .on_click(
                        cx.listener(|s, _, window, cx| s.cancel_proton_confirmation(window, cx)),
                    ),
            );
        let body = div()
            .relative()
            .px(px(24.))
            .pb(px(22.))
            .debug_selector(|| "proton-confirmation-body".into())
            .text_size(px(14. * scale))
            .line_height(px(21. * scale))
            .text_color(rgb(palette(cx).muted))
            .child(message);
        let footer = div()
            .relative()
            .px(px(24.))
            .py(px(14.))
            .border_t_1()
            .border_color(palette(cx).line)
            .bg(rgba(0x0000000f))
            .rounded_b(px(22.))
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(8.))
            .child(cancel_button)
            .child(confirm_button);
        Some(
            div()
                .id("proton-confirmation-overlay")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(0x000000b3))
                .backdrop_blur(crate::widgets::dialog::backdrop_blur(cx))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("proton-confirmation")
                        .debug_selector(|| "proton-confirmation".into())
                        .relative()
                        .w(px(450.))
                        .max_w(relative(0.95))
                        .rounded(px(22.))
                        .font_family(crate::widgets::typography::BODY)
                        .text_color(rgb(palette(cx).text))
                        .child(self.protons.material.layer(palette(cx)))
                        .on_key_down(cx.listener(|s, event: &KeyDownEvent, window, cx| {
                            match event.keystroke.key.as_str() {
                                "escape" => {
                                    s.cancel_proton_confirmation(window, cx);
                                    cx.stop_propagation();
                                }
                                "tab" => {
                                    let next = if s.protons.focus[0].is_focused(window) {
                                        1
                                    } else {
                                        0
                                    };
                                    s.protons.focus[next].focus(window);
                                    cx.stop_propagation();
                                }
                                _ => {}
                            }
                        }))
                        .child(header)
                        .child(body)
                        .child(footer),
                )
                .into_any_element(),
        )
    }
    fn cancel_proton_confirmation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.protons.removing {
            self.protons.confirmation = None;
            self.protons.steam_focus.focus(window);
            cx.notify();
        }
    }
    fn accept_proton_confirmation(&mut self, cx: &mut Context<Self>) {
        if self.protons.busy() {
            return;
        }
        match self.protons.confirmation.clone() {
            Some(Confirmation::Steam) => {
                self.set_steam_runner_scan(true, cx);
                self.protons.confirmation = None;
            }
            Some(Confirmation::Remove { family, version }) => {
                self.remove_proton(family, version, cx)
            }
            None => {}
        }
        cx.notify();
    }
}
