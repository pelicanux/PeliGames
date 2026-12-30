//! Where a member chooses how to appear, in the profile. Who is not one can try everything, only
//! here.
use super::{cards::Shown, crt};
use crate::{
    navigation::{NavDestination, Route, SettingsPage},
    screens::social::{Look, Member, member_row},
    state::Shell,
    widgets::{
        member_card::{self, cartridge},
        palette, typography,
    },
};
use gpui::{prelude::*, *};
use peligames_desktop::matrix::chat::{
    Backdrop, CardStyle, Cartridge, Frame, MatrixPresence, MemberCard, MemberKind, NameStyle,
};

impl Shell {
    /// What is chosen now: the saved look of a member or what the others are trying.
    fn tried_card(&self) -> CardStyle {
        let kept = self.discord_entitled().then_some(self.preferences.matrix.card).flatten();
        kept.or(self.community.cards.trial).unwrap_or_default()
    }

    fn try_card(&mut self, style: CardStyle, cx: &mut Context<Self>) {
        self.community.cards.trial = Some(style);
        self.choose_card(style, cx);
        cx.notify();
    }

    /// Something to choose, drawn as it will be seen.
    fn card_option(
        &self,
        id: String,
        chosen: bool,
        style: CardStyle,
        look: Look,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let (selector, accent) = (id.clone(), look.accent);
        div()
            .id(SharedString::from(id))
            .debug_selector(move || selector)
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.px(10.))
            .border_1()
            .border_color(if chosen { accent } else { look.border })
            .bg(if chosen { accent.opacity(0.18) } else { look.surface })
            .cursor_pointer()
            .hover(move |d| d.border_color(accent))
            .on_click(cx.listener(move |s, _, _, cx| s.try_card(style, cx)))
    }

    pub(super) fn card_editor(&self, cx: &Context<Self>) -> Div {
        let (s, look) = (self, Look::over_chat(self.preferences.scale, cx));
        let me = s.community.session.user_id.clone().unwrap_or_default();
        let style = self.tried_card();
        let member = s.discord_entitled();
        let card = s.own_card(style).unwrap_or(MemberCard {
            style,
            kind: MemberKind::Member,
            cartridge: None,
            until_ms: u64::MAX,
        });
        let still = s.preferences.reduce_motion;
        let title = |key: &str| look.note(look.text(s, key)).font_weight(FontWeight::SEMIBOLD);
        let options = || div().flex().flex_wrap().gap(look.px(7.));
        let names = NameStyle::ALL.into_iter().map(|name| {
            let key = name.key();
            let label = look.text(s, &format!("name_{key}"));
            let next = CardStyle { name, ..style };
            self.card_option(format!("card-name-{key}"), style.name == name, next, look, cx)
                .h(look.px(34.))
                .px(look.px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(member_card::name(label, name, look.px(14.), still, cx))
        });
        let frames = Frame::ALL.into_iter().map(|frame| {
            let key = frame.key();
            let next = CardStyle { frame, ..style };
            self.card_option(format!("card-frame-{key}"), style.frame == frame, next, look, cx)
                .size(look.px(56.))
                .child(look.picture(s, &me, 32., frame))
        });
        let corners = Corners::all(look.px(9.));
        let backdrops = Backdrop::ALL.into_iter().map(|backdrop| {
            let key = backdrop.key();
            let next = CardStyle { backdrop, ..style };
            let ink = member_card::ink(backdrop).map_or(look.muted, |[ink, _]| ink);
            let chosen = style.backdrop == backdrop;
            self.card_option(format!("card-backdrop-{key}"), chosen, next, look, cx)
                .w(look.px(122.))
                .h(look.px(50.))
                .children(member_card::backdrop(backdrop, corners))
                .child(
                    div()
                        .relative()
                        .text_color(ink)
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(look.text(s, &format!("backdrop_{key}"))),
                )
        });
        let next = CardStyle { seal: !style.seal, ..style };
        let own = Some(card.cartridge.unwrap_or(Cartridge::after(0)));
        let seal = self
            .card_option("card-seal".into(), style.seal, next, look, cx)
            .h(look.px(40.))
            .px(look.px(12.))
            .gap(look.px(9.))
            .children(own.map(|own| cartridge::picture(own, look.scale)))
            .child(look.text(s, if style.seal { "seal_on" } else { "seal_off" }));
        let preview = Member {
            name: s.community.short_name(&me),
            user: me.clone(),
            presence: MatrixPresence::Online,
            game: Some(look.text(s, "card_game")),
        };
        div()
            .flex()
            .flex_col()
            .gap(look.px(10.))
            .when(palette(cx).light, |d| d.text_color(rgb(crt::CRT_TEXT)))
            // As the others see it, and not with the letters of the chat.
            .font_family(typography::BODY)
            .text_size(look.px(14.5))
            .line_height(look.px(19.))
            .child(member_row(s, preview, Some(card), look, cx))
            .child(self.card_state(member, look, cx).mb(look.px(6.)))
            .child(title("card_name"))
            .child(options().children(names))
            .child(title("card_frame"))
            .child(options().children(frames))
            .child(title("card_backdrop"))
            .child(options().children(backdrops))
            .child(title("card_cartridge"))
            .child(options().child(seal))
            .child(self.cartridges(card, look))
    }

    /// Whether the others see the card, with what to do when they do not.
    fn card_state(&self, member: bool, look: Look, cx: &Context<Self>) -> Div {
        let s = self;
        if !member {
            let join = look
                .button("card-join", "youtube", look.text(s, "card_join"), true)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.activate_navigation(Route::Membership.into(), cx);
                }));
            let connect = look
                .button("card-discord", "discord", look.text(s, "card_connect"), false)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.close_matrix_settings(cx);
                    s.activate_navigation(NavDestination::Settings(SettingsPage::Connections), cx);
                }));
            return div()
                .flex()
                .flex_col()
                .gap(look.px(9.))
                .child(look.note(look.text(s, "card_exclusive")))
                .child(look.row(8.).child(join).child(connect));
        }
        let line = |text: String| look.row(8.).relative().child(look.note(text).min_w_0());
        match &s.community.cards.shown {
            Shown::Sending(since) => line(look.text(s, "card_sending"))
                .px(look.px(10.))
                .py(look.px(5.))
                .children(look.working(Some(*since), 8., s.preferences.reduce_motion)),
            Shown::ToAll => line(look.text(s, "card_to_all")),
            Shown::OnlyHere => line(look.text(s, "card_only_here")),
            Shown::Unknown => line(look.text(s, "card_choose")),
            Shown::Failed(error) => line(error.clone()).child(
                look.button("card-again", "update", look.text(s, "card_again"), false)
                    .on_click(cx.listener(|s, _, _, cx| s.send_card(cx))),
            ),
        }
    }
}
