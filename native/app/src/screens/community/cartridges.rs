//! The cartridges of the members: the one before a name and, in the profile, the ones of the
//! person, the ones that are still to come and how long the next one takes.
use crate::{screens::social::Look, state::Shell, widgets::member_card::cartridge};
use gpui::{prelude::*, *};
use peligames_desktop::{
    connections::Service,
    matrix::chat::{Cartridge, MemberCard, MemberKind},
};

impl Shell {
    /// What tells a member from the others, with a plastic of the height `tall`. `place` is where
    /// it is, which is only of this one.
    pub fn member_badge(
        &self,
        card: Option<MemberCard>,
        place: &str,
        tall: f32,
    ) -> Option<Stateful<Div>> {
        let card = card.filter(|card| card.style.seal)?;
        let text = |key: &str| self.i18n.section("social", key);
        let hint = match card.cartridge {
            _ if card.kind == MemberKind::Creator => text("badge_creator"),
            None => text("badge_member"),
            Some(first) if first.days() == Some(0) => text("badge_new"),
            Some(cartridge) if cartridge.level().is_some() => {
                text(&format!("badge_{}", cartridge.key()))
            }
            Some(cartridge) => {
                let time = text(&format!("after_{}", cartridge.key()));
                text("badge_time").replace("{time}", &time)
            }
        };
        let id = SharedString::from(format!("{place}-cartridge"));
        // Of who the service still says nothing about.
        let cartridge = card.cartridge.unwrap_or(Cartridge::after(0));
        Some(cartridge::badge(cartridge, id, tall, hint))
    }

    pub(super) fn cartridges(&self, card: MemberCard, look: Look) -> Div {
        let own = card.cartridge;
        let tile = |cartridge: Cartridge| {
            let (key, current) = (cartridge.key(), own == Some(cartridge));
            let earned =
                card.kind == MemberKind::Creator || own.is_some_and(|own| own.includes(cartridge));
            let selector = format!("own-cartridge-{key}");
            div()
                .when(current, |d| d.debug_selector(move || selector))
                .w(look.px(88.))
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
        };
        let tiles = || div().flex().flex_wrap().gap(look.px(7.));
        div()
            .flex()
            .flex_col()
            .gap(look.px(8.))
            .child(look.note(self.next_cartridge(own, look)))
            .child(look.note(look.text(self, "cartridges_channel")))
            .child(tiles().children(Cartridge::levels().map(tile)))
            .child(look.note(look.text(self, "cartridges_time")))
            .child(tiles().children(Cartridge::times().map(tile)))
    }

    fn next_cartridge(&self, own: Option<Cartridge>, look: Look) -> String {
        if !self.discord_entitled() {
            return look.text(self, "cartridge_members");
        }
        if own == Some(Cartridge::OLDEST) {
            return look.text(self, "cartridge_last");
        }
        if own.is_some_and(|own| own.level().is_some()) {
            return look.text(self, "cartridge_level");
        }
        let days = self.connections.cards[Service::Discord.index()].member_days;
        let next = days.and_then(|days| {
            Cartridge::times()
                .filter_map(Cartridge::days)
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
