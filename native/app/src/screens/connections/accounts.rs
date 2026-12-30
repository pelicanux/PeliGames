//! The card of an account: who is signed in, how it is going and its main button.
use super::*;
use std::time::Duration;

const PHOTO: f32 = 52.;
const DOT: f32 = 14.;
const GREEN: u32 = 0x4fd08b;
const RED: u32 = 0xe7a1a1;
/// For how long it says that it was just checked.
const JUST_NOW: Duration = Duration::from_secs(120);

impl Shell {
    pub(super) fn connection_account(
        &self,
        service: Service,
        look: Look,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = &self.connections.cards[service.index()];
        let id = service.id();
        let who = match (&c.name, service) {
            (Some(user), Service::Matrix) => self.community.short_name(user),
            (Some(name), _) => name.clone(),
            (None, _) => name(service).into(),
        };
        let state = if c.pending {
            self.connection_text("waiting")
        } else if c.busy {
            self.connection_text("checking")
        } else if !c.connected {
            self.connection_text(match service {
                Service::Discord => "discord_for",
                Service::Matrix => "matrix_for",
            })
        } else {
            let just_now = c.checked.is_some_and(|at| at.elapsed() < JUST_NOW);
            let state = self.connection_text(if just_now { "just_checked" } else { "connected" });
            format!("{} · {state}", name(service))
        };
        let lines = div()
            .flex_1()
            .min_w_0()
            .child(title(look, who).truncate())
            .child(note(look, state).truncate());
        let top = look
            .row(14.)
            .child(self.connection_photo(service, look, cx))
            .child(lines)
            .child(self.connection_menu(service, look, cx));
        card(look, cx)
            .debug_selector(move || format!("connection-card-{id}"))
            .child(top)
            .when(c.pending && service == Service::Discord, |d| {
                d.child(note(look, self.connection_text("waiting_hint")).mt(look.px(12.)))
            })
            .children(
                c.error
                    .clone()
                    .map(|error| note(look, error).mt(look.px(12.)).text_color(rgb(RED))),
            )
            .child(
                look.row(8.)
                    .flex_wrap()
                    .mt(look.px(16.))
                    .children(self.connection_main_button(service, look, cx))
                    .children(self.connection_check_button(service, look, cx)),
            )
    }

    /// The photo, or the mark of the service while nobody is signed in.
    fn connection_photo(&self, service: Service, look: Look, cx: &App) -> Div {
        let c = &self.connections.cards[service.index()];
        let photo = match (&c.name, service) {
            (Some(user), Service::Matrix) => look.avatar(self, user, PHOTO),
            _ => div()
                .size(look.px(PHOTO))
                .rounded_full()
                .keep_corners()
                .flex()
                .items_center()
                .justify_center()
                .bg(palette(cx).card2)
                .child(icon_colored(drawing(service), look.accent).size(look.px(26.))),
        };
        let light = if c.connected { rgb(GREEN).into() } else { look.muted };
        let dot = div()
            .absolute()
            .right_0()
            .bottom_0()
            .size(look.px(DOT))
            .rounded_full()
            .keep_corners()
            .border_2()
            .border_color(rgb(palette(cx).surface))
            .bg(light);
        div().relative().flex_shrink_0().child(photo).child(dot)
    }

    fn connection_main_button(
        &self,
        service: Service,
        look: Look,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let c = &self.connections.cards[service.index()];
        let still = self.preferences.reduce_motion;
        let id = |act: &str| format!("connection-{act}-{}", service.id());
        if c.pending {
            // Only the one of Discord can be given up while the browser is open.
            let cancel =
                button(look, id("cancel"), "close", self.connection_text("cancel"), false, !c.busy);
            return (service == Service::Discord).then(|| {
                cancel.children(look.working(c.pending_since, 10., still)).on_click(cx.listener(
                    move |s, _, _, cx| s.connection_operation(service, Action::Disconnect, cx),
                ))
            });
        }
        if !c.connected {
            let label = self.connection_text(match service {
                Service::Discord => "sign_in_discord",
                Service::Matrix => "sign_in_matrix",
            });
            let control = button(look, id("login"), drawing(service), label, true, !c.busy);
            return Some(control.on_click(cx.listener(move |s, _, _, cx| {
                s.connection_operation(service, Action::Connect, cx)
            })));
        }
        (service == Service::Matrix).then(|| {
            let label = self.connection_text("open_chat");
            button(look, id("open"), drawing(service), label, true, !c.busy)
                .on_click(cx.listener(|s, _, _, cx| s.open_matrix_chat(cx)))
        })
    }

    /// Asks again what the account of Discord unlocks, which may have changed since the last time.
    fn connection_check_button(
        &self,
        service: Service,
        look: Look,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        let c = &self.connections.cards[service.index()];
        let shown = c.connected || c.error.is_some();
        (service == Service::Discord && shown && !c.pending).then(|| {
            let label = self.connection_text("check_again");
            let id = "connection-refresh-discord".to_owned();
            let working = c.since.filter(|_| c.busy && c.asked);
            button(look, id, "connection-repair", label, false, !c.busy)
                .children(look.working(working, 10., self.preferences.reduce_motion))
                .on_click(cx.listener(move |s, _, _, cx| s.check_connection_again(service, cx)))
        })
    }
}
