//! The cartridges that the time as a member gives, in the profile: the ones of the person, the ones
//! that are still to come and how long the next one takes.
use crate::{screens::social::Look, state::Shell, widgets::member_card::cartridge};
use gpui::{prelude::*, *};
use peligames_desktop::{connections::Service, matrix::chat::Cartridge};

impl Shell {
    pub(super) fn cartridges(&self, own: Option<Cartridge>, look: Look) -> Div {
        let tiles = Cartridge::ALL.into_iter().map(|cartridge| {
            let (key, current) = (cartridge.key(), own == Some(cartridge));
            let earned = own.is_some_and(|own| own >= cartridge);
            let selector = format!("own-cartridge-{key}");
            div()
                .when(current, |d| d.debug_selector(move || selector))
                .w(look.px(92.))
                .py(look.px(9.))
                .flex()
                .flex_col()
                .items_center()
                .rounded(look.px(10.))
                .border_1()
                .border_color(if current { look.accent } else { look.border })
                .bg(if current { look.accent.opacity(0.18) } else { look.surface })
                .child(
                    cartridge::picture(cartridge, 2. * look.scale)
                        .when(!earned, |picture| picture.opacity(0.35)),
                )
                .child(
                    div()
                        .mt(look.px(5.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(look.text(self, &format!("after_{key}"))),
                )
                .child(look.note(look.text(self, &format!("cartridge_{key}"))))
        });
        div()
            .flex()
            .flex_col()
            .gap(look.px(8.))
            .child(div().flex().flex_wrap().gap(look.px(7.)).children(tiles))
            .child(look.note(self.next_cartridge(own, look)))
    }

    fn next_cartridge(&self, own: Option<Cartridge>, look: Look) -> String {
        if !self.discord_entitled() {
            return look.text(self, "cartridge_members");
        }
        if own == Cartridge::ALL.last().copied() {
            return look.text(self, "cartridge_last");
        }
        let days = self.connections.cards[Service::Discord.index()].member_days;
        let next = days.and_then(|days| {
            Cartridge::ALL
                .into_iter()
                .map(Cartridge::days)
                .find(|least| *least > days)
                .zip(Some(days))
        });
        match next.map(|(least, days)| least - days) {
            Some(1) => look.text(self, "cartridge_tomorrow"),
            Some(left) => look.text(self, "cartridge_next").replace("{days}", &left.to_string()),
            None => look.text(self, "cartridge_waiting"),
        }
    }
}
