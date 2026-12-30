//! What is seldom done with an account, behind its button with three dots.
use super::*;

const WIDTH: f32 = 268.;
const RED: u32 = 0xff6b7d;

impl Shell {
    fn close_connection_menu(&mut self, cx: &mut Context<Self>) {
        self.connections.menu = None;
        cx.notify();
    }

    pub(super) fn connection_menu(
        &self,
        service: Service,
        look: Look,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = &self.connections.cards[service.index()];
        let open = self.connections.menu == Some(service);
        let still = self.preferences.reduce_motion;
        let working = c.since.filter(|_| c.busy && !c.pending && !c.asked);
        let more = look
            .icon_button(
                format!("connection-more-{}", service.id()),
                "community-menu",
                self.connection_text("more").replace("{service}", name(service)),
            )
            .relative()
            .size(look.px(34.))
            .rounded_full()
            .border_1()
            .border_color(look.border)
            .when(open, |d| d.bg(look.accent.opacity(0.4)))
            .children(look.working(working, 17., still))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.connections.menu = Some(service);
                cx.notify();
            }))
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" && s.connections.menu.is_some() {
                    s.close_connection_menu(cx);
                    cx.stop_propagation();
                }
            }));
        div()
            .relative()
            .flex_shrink_0()
            .child(reached(look, more))
            .when(open, |d| d.child(self.connection_menu_panel(service, look, cx)))
    }

    fn connection_menu_panel(&self, service: Service, look: Look, cx: &mut Context<Self>) -> Div {
        let c = &self.connections.cards[service.index()];
        let id = service.id();
        let line = || div().h(px(1.)).mx(look.px(8.)).my(look.px(6.)).bg(palette(cx).line);
        let locked = c.busy || c.connected || c.pending || c.in_use;
        let storage = [false, true].map(|temporary| {
            let chosen = c.temporary == temporary;
            let text = self.connection_text(if temporary { "temporary" } else { "keyring" });
            let hint =
                self.connection_text(if temporary { "temporary_hint" } else { "keyring_hint" });
            let ink = if chosen { look.accent } else { rgb(palette(cx).text).into() };
            let mark = if chosen { "connection-check" } else { "" };
            self.connection_choice(format!("connection-storage-{id}-{temporary}"), look, ink)
                .child(
                    div()
                        .size(look.px(16.))
                        .when(chosen, |d| d.child(icon_colored(mark, ink).size(look.px(16.)))),
                )
                .child(text)
                .tooltip(look.hint(hint))
                .when(locked, |d| d.opacity(if chosen { 0.8 } else { 0.45 }).cursor_default())
                .when(!locked, |d| {
                    d.on_click(cx.listener(move |s, _, _, cx| {
                        s.close_connection_menu(cx);
                        s.connection_operation(service, Action::Storage(temporary), cx);
                    }))
                })
        });
        let leave = c.connected.then(|| {
            let red = Hsla::from(rgb(RED));
            self.connection_choice(format!("connection-disconnect-{id}"), look, red)
                .child(icon_colored("connection-chainBroken", red).size(look.px(16.)))
                .child(self.connection_text("disconnect"))
                .tooltip(look.hint(self.connection_text("disconnect_hint")))
                .on_click(cx.listener(move |s, _, _, cx| {
                    s.close_connection_menu(cx);
                    s.connection_operation(service, Action::Disconnect, cx);
                }))
        });
        // The address in Matrix is what someone else needs to find the person.
        let address = c.detail.clone().filter(|_| service == Service::Matrix);
        let small = |text: String| note(look, text).px(look.px(11.)).py(look.px(4.));
        let panel = div()
            .id("connection-menu")
            .debug_selector(|| "connection-menu".into())
            .occlude()
            .w(look.px(WIDTH))
            .p(look.px(6.))
            .rounded(look.px(12.))
            .border_1()
            .border_color(look.border)
            .bg(rgb(palette(cx).surface))
            .text_size(look.px(13.5))
            .shadow(vec![BoxShadow {
                color: black().opacity(0.5),
                offset: point(px(0.), px(8.)),
                blur_radius: px(24.),
                spread_radius: px(0.),
            }])
            .on_mouse_down_out(cx.listener(|s, _, _, cx| s.close_connection_menu(cx)))
            .when_some(address, |d, address| d.child(small(address).truncate()).child(line()))
            .child(small(self.connection_text("storage")))
            .children(storage)
            .when(locked && !c.busy, |d| d.child(small(self.connection_text("storage_locked"))))
            .when_some(leave, |d, leave| d.child(line()).child(leave));
        // It is over everything, also out of what is being scrolled.
        let floating = anchored().anchor(Corner::TopRight).snap_to_window_with_margin(px(8.));
        div()
            .absolute()
            .right_0()
            .top(relative(1.))
            .mt(look.px(6.))
            .child(deferred(floating.child(panel)).with_priority(1))
    }

    fn connection_choice(&self, id: String, look: Look, ink: Hsla) -> Stateful<Div> {
        let selector = id.clone();
        look.row(10.)
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .min_h(look.px(36.))
            .px(look.px(11.))
            .rounded(look.px(8.))
            .cursor_pointer()
            .text_color(ink)
            .font_weight(FontWeight::MEDIUM)
            .hover(move |d| d.bg(ink.opacity(0.14)))
    }
}
