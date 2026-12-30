//! What being a member unlocks, whether it is unlocked and until when.
use super::*;
use crate::{navigation::Route, widgets::member_card::cartridge};
use peligames_desktop::{connections::verification_date, matrix::chat::Cartridge};

/// The height of the plastic of the cartridge.
const CARTRIDGE: f32 = 50.;

impl Shell {
    pub(super) fn connection_benefits(&self, look: Look, cx: &mut Context<Self>) -> Div {
        let c = &self.connections.cards[Service::Discord.index()];
        let entitled = self.discord_entitled();
        let own = self.own_card(Default::default()).and_then(|card| card.cartridge);
        let cartridge = cartridge::badge(
            own.unwrap_or(Cartridge::after(0)),
            "connections-cartridge".into(),
            (CARTRIDGE * look.scale).round(),
            self.connection_text(if entitled { "unlocked" } else { "benefits" }),
        );
        let kind = c.benefit.as_deref().filter(|_| entitled).and_then(|kind| match kind {
            "owner" | "youtube" | "booster" => Some(self.connection_text(kind)),
            _ => None,
        });
        let until = c.expires.filter(|_| entitled).map(|until| {
            let date = verification_date(until, &self.preferences.language);
            self.connection_text("until").replace("{date}", &date)
        });
        let about = if entitled {
            [kind, until].into_iter().flatten().collect::<Vec<_>>().join(" · ")
        } else if !c.connected {
            self.connection_text("benefits_for")
        } else if !c.in_server {
            self.connection_text("not_in_server")
        } else {
            self.connection_text("no_benefit")
        };
        let lines = div()
            .flex_1()
            .min_w(look.px(220.))
            .child(title(
                look,
                self.connection_text(if entitled { "unlocked" } else { "benefits" }),
            ))
            .child(note(look, about))
            .when(entitled && c.offline && !c.busy, |d| {
                d.child(note(look, self.connection_text("offline")))
            });
        let server = (c.connected && !c.in_server && !entitled).then(|| {
            let label = self.connection_text("join_server");
            button(look, "connections-server".into(), "connection-discord", label, false, true)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.activate_navigation(Route::Discord.into(), cx);
                }))
        });
        let join = (!entitled).then(|| {
            reached(look, self.member_join("connections", look, cx))
                .h(look.px(36.))
                .text_size(look.px(13.5))
        });
        let actions = look.row(8.).flex_wrap().children(server).children(join);
        card(look, cx)
            .debug_selector(move || {
                format!("connections-benefits-{}", if entitled { "on" } else { "off" })
            })
            .child(
                look.row(18.)
                    .flex_wrap()
                    .child(cartridge.ml(look.px(4.)).when(!entitled, |d| d.opacity(0.5)))
                    .child(lines)
                    .child(actions),
            )
            .child(self.connection_unlocked(entitled, look, cx))
    }

    fn connection_unlocked(&self, entitled: bool, look: Look, cx: &App) -> Div {
        let things = [
            ("themes", entitled),
            ("effects", entitled),
            ("member_card", entitled),
            ("members_room", entitled),
            ("dock", self.can_customize_dock()),
        ];
        div().flex().flex_wrap().gap(look.px(8.)).mt(look.px(16.)).children(things.map(
            |(key, on)| {
                let ink = if on { look.accent } else { look.muted };
                look.row(6.)
                    .px(look.px(10.))
                    .py(look.px(5.))
                    .rounded(look.px(9.))
                    .border_1()
                    .border_color(palette(cx).line)
                    .text_size(look.px(12.5))
                    .when(!on, |d| d.text_color(look.muted))
                    .child(
                        icon_colored(if on { "connection-check" } else { "interface-lock" }, ink)
                            .size(look.px(13.)),
                    )
                    .child(self.connection_text(key))
            },
        ))
    }
}
